use std::{collections::BTreeSet, fs, io::Read, path::{Path, PathBuf}};
use crate::{context::TaskContext, types::LocalRunner};

pub struct Locations
{
  pub steam: Vec<PathBuf>,
  pub wine: Vec<PathBuf>,
  pub components: Option<PathBuf>,
  pub programs: Vec<PathBuf>,
}

pub fn locations(runners: &str, components: &str) -> Result<Locations, String>
{
  let home = std::env::var_os("HOME").map(PathBuf::from).ok_or_else(|| crate::tr!("Cannot determine HOME"))?;
  let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".local/share"));
  let mut steam: Vec<PathBuf> = [".steam/root", ".steam/steam", ".steam/debian-installation", ".steam", ".local/share/Steam", ".local/share/steam",
    ".var/app/com.valvesoftware.Steam/.local/share/Steam", ".var/app/com.valvesoftware.Steam/.local/share/steam",
    ".var/app/com.valvesoftware.Steam/data/Steam", ".var/app/com.valvesoftware.Steam/data/steam", "snap/steam/common/.local/share/Steam"]
    .into_iter().map(|p| home.join(p)).chain([data.join("Steam"), data.join("steam"), PathBuf::from("/usr/share/steam"), PathBuf::from("/usr/local/share/steam")]).collect();
  if let Some(host) = std::env::var_os("HOST_XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
  { steam.insert(0, host.join("Steam")); }
  let mut wine = vec![data.join("lutris/runners/wine"), home.join(".var/app/net.lutris.Lutris/data/lutris/runners/wine")];
  if !runners.is_empty() { wine.insert(0, crate::util::expand_home(runners)?.join("wine")); }
  let programs = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|p| p.is_absolute()).collect();
  let components = if components.is_empty() { None } else { Some(crate::util::expand_home(components)?) };
  Ok(Locations { steam, wine, components: components.filter(|p| p.is_absolute()), programs })
}

/// Parse bounded Valve KeyValues, preserving hierarchy and ignoring comments.
pub fn library_paths(text: &str) -> Result<Vec<PathBuf>, String>
{
  let mut tokens = vec![];
  let mut chars = text.chars().peekable();
  while let Some(c) = chars.next()
  {
    match c
    {
      c if c.is_whitespace() => {},
      '/' if chars.peek() == Some(&'/') => { for c in chars.by_ref() { if c == '\n' { break; } } },
      '{' | '}' => tokens.push(c.to_string()),
      '"' => {
        let mut token = String::new(); let mut closed = false;
        while let Some(c) = chars.next()
        {
          if c == '"' { closed = true; break; }
          if c == '\\'
          {
            let next = chars.next().ok_or_else(|| crate::tr!("Incomplete VDF escape sequence"))?;
            if !matches!(next, '\\' | '"') { token.push('\\'); } token.push(next);
          }
          else { token.push(c); }
        }
        if !closed { return Err(crate::tr!("Unterminated VDF quote")); }
        tokens.push(token);
      }
      _ => {
        let mut token = c.to_string();
        while chars.peek().is_some_and(|c| !c.is_whitespace() && !matches!(c, '{' | '}')) { token.push(chars.next().expect("peeked")); }
        tokens.push(token);
      }
    }
    if tokens.len() > 100_000 { return Err(crate::tr!("Too many VDF entries")); }
  }
  fn entries(tokens: &[String], position: &mut usize, depth: usize, in_libraries: bool, out: &mut Vec<PathBuf>) -> Result<(), String>
  {
    if depth > 32 { return Err(crate::tr!("VDF nesting exceeds the depth limit")); }
    while *position < tokens.len()
    {
      let key = &tokens[*position]; *position += 1;
      if key == "}" { return if depth > 0 { Ok(()) } else { Err(crate::tr!("Unexpected closing brace in VDF")) }; }
      if key == "{" { return Err(crate::tr!("Missing VDF key")); }
      let value = tokens.get(*position).ok_or_else(|| crate::tr!("Missing VDF value"))?; *position += 1;
      if value == "{"
      { entries(tokens, position, depth + 1, in_libraries || key.eq_ignore_ascii_case("libraryfolders"), out)?; }
      else if value == "}" { return Err(crate::tr!("Missing VDF value")); }
      else if in_libraries && (key.eq_ignore_ascii_case("path") || key.parse::<u32>().is_ok())
      {
        let path = PathBuf::from(value); if path.is_absolute() { out.push(path); }
      }
    }
    if depth > 0 { return Err(crate::tr!("Missing closing brace in VDF")); } Ok(())
  }
  let mut out = vec![]; entries(&tokens, &mut 0, 0, false, &mut out)?; Ok(out)
}

/// One directory search per import. Exact names win across all roots before
/// considering the architecture suffix used by recent GE-Proton releases.
pub struct RunnerDirectories
{
  pub wine: Vec<PathBuf>,
  proton: Vec<(PathBuf, String)>,
  pub umu: Option<PathBuf>,
  pub runtime: Option<PathBuf>,
}

fn executable(path: &Path) -> bool
{
  use std::os::unix::fs::PermissionsExt;
  path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

pub fn proton_root(path: &Path) -> Option<PathBuf>
{
  fn root(path: &Path) -> Option<PathBuf>
  {
    let candidate = if path.is_dir() { path }
      else if path.file_name()? == "proton" { path.parent()? }
      else {
        let bin = path.parent()?;
        let files = bin.parent()?;
        if bin.file_name()? != "bin" || !matches!(files.file_name()?.to_str()?, "files" | "dist") { return None; }
        files.parent()?
      };
    candidate.join("proton").is_file().then(|| candidate.to_owned())
  }
  root(path).or_else(|| root(&path.canonicalize().ok()?))
}

pub fn system_wine(version: &str) -> Option<PathBuf>
{
  match version
  {
    "system" | "System" | "System wine" => Some("wine".into()),
    "System wine64" => Some("wine64".into()),
    "winehq-devel" => Some("/opt/wine-devel/bin/wine".into()),
    "winehq-staging" => Some("/opt/wine-staging/bin/wine".into()),
    "wine-development" => Some("/usr/lib/wine-development/wine".into()),
    _ => {
      let name = version.strip_prefix("System ")?;
      (name.starts_with("wine-") && !name.contains('/')).then(|| Path::new("/usr/lib").join(name).join("bin/wine"))
    }
  }
}

#[derive(Default)]
struct LutrisPaths
{
  umu: Option<PathBuf>,
  runtime: Option<PathBuf>,
  runners: Option<PathBuf>,
}

fn lutris_paths(config: &Path) -> LutrisPaths
{
  let mut result = LutrisPaths::default();
  let Ok(file) = fs::File::open(config.join("lutris.conf")) else { return result; };
  let mut text = String::new();
  if file.take(1024 * 1024).read_to_string(&mut text).is_err() { return result; }
  let mut section = false;
  for line in text.lines().map(str::trim)
  {
    if line.starts_with('[') { section = line == "[lutris]"; continue; }
    if !section { continue; }
    let Some((key, value)) = line.split_once(['=', ':']) else { continue; };
    let Ok(path) = crate::util::expand_home(value.trim()) else { continue; };
    if !path.is_absolute() { continue; }
    match key.trim() {
      "umu_path" => result.umu = Some(path),
      "runtime_dir" => result.runtime = Some(path),
      "runner_dir" => result.runners = Some(path),
      _ => {},
    }
  }
  result
}

fn umu_programs(locations: &Locations, config: &LutrisPaths) -> Vec<PathBuf>
{
  let launchers = |path: &Path| [path.join("umu-run"), path.join("umu_run.py")];
  let mut paths = Vec::new();
  if let Some(path) = &config.umu { paths.extend(launchers(path)); }
  paths.extend(locations.programs.iter().map(|p| p.join("umu-run")));
  for root in ["/app/share/umu", "/usr/local/share/umu", "/usr/share/umu", "/opt/umu"]
  { paths.extend(launchers(Path::new(root))); }
  if let Some(runtime) = &config.runtime { paths.extend(launchers(&runtime.join("umu"))); }
  for root in locations.wine.iter().filter_map(|p| p.parent()?.parent())
  { paths.extend(launchers(&root.join("runtime/umu"))); }
  paths
}

pub fn find_umu(components: &str) -> Option<PathBuf>
{
  let Ok(locations) = locations("", components) else { return crate::util::executable("umu-run").ok(); };
  umu_programs(&locations, &LutrisPaths::default()).into_iter().find(|path| executable(path))
    .or_else(|| component_umu(locations.components.as_deref()?).into_iter().next())
}

fn proton_directories(locations: &Locations, context: Option<&TaskContext>) -> Result<Vec<(PathBuf, String)>, String>
{
  let log = |message| { if let Some(context) = context { context.log(message); } };
  let mut roots = locations.steam.clone();
  let mut known = BTreeSet::new();
  roots.retain(|path| path.canonicalize().is_ok_and(|p| known.insert(p)));
  let mut libraries = roots.clone();
  for root in &roots
  {
    if let Some(context) = context { context.check()?; }
    for file in [root.join("steamapps/libraryfolders.vdf"), root.join("config/libraryfolders.vdf")]
    {
      match fs::File::open(&file)
      {
        Ok(file) => {
          let mut text = String::new();
          if let Err(error) = file.take(2 * 1024 * 1024 + 1).read_to_string(&mut text) { log(crate::tr!("Failed to read Steam library directories: {error}\n", error = error)); continue; }
          if text.len() > 2 * 1024 * 1024 { log(crate::tr!("Steam library configuration exceeds 2 MiB; skipping\n")); continue; }
          match library_paths(&text) { Ok(paths) => libraries.extend(paths), Err(error) => log(crate::tr!("Skipping Steam library configuration: {error}\n", error = error)) }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
        Err(error) => log(crate::tr!("Failed to read Steam library directories: {error}\n", error = error)),
      }
    }
  }
  if libraries.len() > 512 { return Err(crate::tr!("Steam library count exceeds 512")); }
  let mut directories = Vec::new();
  for root in roots { directories.push((root.join("compatibilitytools.d"), crate::tr!("Steam custom tools"))); }
  for library in libraries
  {
    directories.push((library.join("steamapps/common"), crate::tr!("Steam library")));
    directories.push((library.join("steamapps"), crate::tr!("Steam library")));
  }
  if let Some(root) = &locations.components
  { directories.push((root.join("proton/proton"), crate::tr!("Rubbris components"))); }
  Ok(directories)
}

impl RunnerDirectories
{
  pub fn new(mut locations: Locations, config: Option<&Path>, context: Option<&TaskContext>) -> Result<Self, String>
  {
    let paths = config.map(lutris_paths).unwrap_or_default();
    if let Some(runners) = &paths.runners { locations.wine.insert(0, runners.join("wine")); }
    let mut umu = umu_programs(&locations, &paths).into_iter().find(|path| executable(path));
    let proton = proton_directories(&locations, context)?;
    if let Some(root) = locations.components
    {
      locations.wine.push(root.join("wine/wine"));
      if umu.is_none() { umu = component_umu(&root).into_iter().next(); }
    }
    let runtime = paths.runtime.or_else(|| locations.wine.iter().filter_map(|p| Some(p.parent()?.parent()?.join("runtime"))).find(|p| p.is_dir()));
    Ok(Self { wine: locations.wine, proton, umu, runtime })
  }

  pub fn wine(&self, version: &str) -> Option<PathBuf>
  {
    if version.is_empty() || version.contains('/') || matches!(version, "." | "..") { return None; }
    let arch = std::env::consts::ARCH;
    let mut names = vec![version.to_owned()];
    if !version.ends_with(&format!("-{arch}")) { names.push(format!("{version}-{arch}")); }
    // Lutris's Wine-GE alias and the upstream archive have different names.
    let bare = version.strip_suffix(&format!("-{arch}")).unwrap_or(version);
    if let Some(tag) = bare.strip_prefix("wine-ge-")
    { names.push(format!("wine-lutris-GE-Proton{tag}-{arch}")); }
    if let Some(tag) = bare.strip_prefix("wine-lutris-GE-Proton")
    { names.push(format!("wine-ge-{tag}-{arch}")); }
    names.iter().find_map(|name| self.wine.iter().map(|root| root.join(name).join("bin/wine")).find(|p| p.is_file()))
  }

  pub fn proton(&self, version: &str) -> Option<PathBuf>
  {
    if version.is_empty() || version.contains('/') || matches!(version, "." | "..") { return None; }
    let arch = std::env::consts::ARCH;
    let mut names = vec![version.to_string(), format!("{version}-{arch}")];
    if let Some(tag) = version.strip_suffix(&format!("-{arch}")) && tag.starts_with("GE-Proton")
    { names.push(tag.to_string()); }
    for name in names
    {
      for root in self.wine.iter().chain(self.proton.iter().map(|(p,_)| p))
      {
        let candidate = root.join(&name);
        if candidate.join("proton").is_file() { return Some(candidate); }
      }
    }
    None
  }
}

pub fn find_proton(version: &str, components: &str) -> Option<PathBuf>
{
  RunnerDirectories::new(locations("", components).ok()?, None, None).ok()?.proton(version)
}

fn component_umu(root: &Path) -> Vec<PathBuf>
{
  let Ok(entries) = fs::read_dir(root.join("umu/umu")) else { return Vec::new(); };
  let mut paths: Vec<_> = entries.flatten().take(10_000).map(|entry| entry.path().join("umu-run"))
    .filter(|path| executable(path)).collect();
  paths.sort_by_cached_key(|path| std::cmp::Reverse(path.parent().and_then(Path::file_name)
    .and_then(|v| v.to_str()).and_then(|v| semver::Version::parse(v.trim_start_matches('v')).ok())));
  paths
}

pub fn scan(locations: Locations, context: &TaskContext) -> Result<Vec<LocalRunner>, String>
{
  let mut found = vec![];
  let mut visited = BTreeSet::new();
  let mut seen = BTreeSet::new();
  fn add(path: PathBuf, kind: &str, source: &str, found: &mut Vec<LocalRunner>, seen: &mut BTreeSet<(String, PathBuf)>)
  {
    let valid = if kind == "proton" { path.join("proton").is_file() } else { executable(&path) };
    if !valid { return; }
    let Ok(canonical) = path.canonicalize() else { return; };
    if seen.insert((kind.into(), canonical.clone()))
    {
      let name = if source == "PATH" { crate::tr!("System {program}", program = path.file_name().unwrap_or_default().to_string_lossy()) } else if kind == "wine" { path.parent().filter(|p| p.file_name().is_some_and(|n| n == "bin")).and_then(Path::parent).and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| crate::tr!("System Wine")) }
        else { path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() };
      found.push(LocalRunner { name, kind: kind.into(), path: canonical, source: source.into() });
    }
  }
  let mut directories = proton_directories(&locations, Some(context))?;
  for root in &locations.wine { directories.push((root.clone(), crate::tr!("Lutris runners"))); }
  for path in umu_programs(&locations, &LutrisPaths::default())
  { add(path, "umu", "UMU", &mut found, &mut seen); }
  if let Some(root) = locations.components
  {
    directories.push((root.join("wine/wine"), crate::tr!("Rubbris components")));
    for path in component_umu(&root) { add(path, "umu", &crate::tr!("Rubbris components"), &mut found, &mut seen); }
  }
  let mut system = vec!["winehq-devel".to_string(), "winehq-staging".into(), "wine-development".into()];
  if let Ok(entries) = fs::read_dir("/usr/lib")
  {
    system.extend(entries.flatten().filter(|e| e.file_name().as_encoded_bytes().starts_with(b"wine-"))
      .map(|e| format!("System {}", e.file_name().to_string_lossy())));
  }
  for version in system
  {
    if let Some(path) = system_wine(&version) { add(path, "wine", &version, &mut found, &mut seen); }
  }
  for (directory, source) in directories
  {
    context.check()?;
    let Ok(canonical) = directory.canonicalize() else { continue; };
    if !visited.insert(canonical) { continue; }
    let entries = match fs::read_dir(&directory) { Ok(entries) => entries, Err(error) => { context.log(crate::tr!("Skipping {path}: {error}\n", path = directory.display(), error = error)); continue; } };
    for (index, entry) in entries.enumerate()
    {
      context.check()?;
      if index >= 10_000 { return Err(crate::tr!("Scanned directory exceeds 10000 entries")); }
      let Ok(entry) = entry else { continue; };
      let path = entry.path();
      if path.join("proton").is_file() { add(path, "proton", &source, &mut found, &mut seen); }
      else { add(path.join("bin/wine"), "wine", &source, &mut found, &mut seen); }
    }
  }
  for directory in locations.programs
  {
    context.check()?;
    for file in ["wine", "wine64"] { add(directory.join(file), "wine", "PATH", &mut found, &mut seen); }
  }
  // Preserve UMU lookup priority for the configuration form's default selection.
  found.sort_by_cached_key(|r| if r.kind == "umu" { String::new() } else { format!("{} {}", r.kind, r.name.to_lowercase()) });
  Ok(found)
}
