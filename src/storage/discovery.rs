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
  let home = std::env::var_os("HOME").map(PathBuf::from).ok_or("无法取得 HOME")?;
  let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".local/share"));
  let steam = [".steam/root", ".steam/steam", ".steam/debian-installation", ".steam", ".local/share/Steam", ".local/share/steam",
    ".var/app/com.valvesoftware.Steam/.local/share/Steam", ".var/app/com.valvesoftware.Steam/.local/share/steam",
    ".var/app/com.valvesoftware.Steam/data/Steam", ".var/app/com.valvesoftware.Steam/data/steam", "snap/steam/common/.local/share/Steam"]
    .into_iter().map(|p| home.join(p)).chain([data.join("Steam"), data.join("steam"), PathBuf::from("/usr/share/steam"), PathBuf::from("/usr/local/share/steam")]).collect();
  let mut wine = vec![data.join("lutris/runners/wine"), home.join(".var/app/net.lutris.Lutris/data/lutris/runners/wine")];
  if !runners.is_empty() { wine.push(crate::util::expand_home(runners)?.join("wine")); }
  let programs = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|p| p.is_absolute()).collect();
  Ok(Locations { steam, wine, components: if components.is_empty() { None } else { Some(crate::util::expand_home(components)?) }, programs })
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
            let next = chars.next().ok_or("VDF 转义不完整")?;
            if !matches!(next, '\\' | '"') { token.push('\\'); } token.push(next);
          }
          else { token.push(c); }
        }
        if !closed { return Err("VDF 引号不完整".into()); }
        tokens.push(token);
      }
      _ => {
        let mut token = c.to_string();
        while chars.peek().is_some_and(|c| !c.is_whitespace() && !matches!(c, '{' | '}')) { token.push(chars.next().expect("peeked")); }
        tokens.push(token);
      }
    }
    if tokens.len() > 100_000 { return Err("VDF 条目过多".into()); }
  }
  fn entries(tokens: &[String], position: &mut usize, depth: usize, in_libraries: bool, out: &mut Vec<PathBuf>) -> Result<(), String>
  {
    if depth > 32 { return Err("VDF 嵌套过深".into()); }
    while *position < tokens.len()
    {
      let key = &tokens[*position]; *position += 1;
      if key == "}" { return if depth > 0 { Ok(()) } else { Err("VDF 多余的闭括号".into()) }; }
      if key == "{" { return Err("VDF 缺少键".into()); }
      let value = tokens.get(*position).ok_or("VDF 缺少值")?; *position += 1;
      if value == "{"
      { entries(tokens, position, depth + 1, in_libraries || key.eq_ignore_ascii_case("libraryfolders"), out)?; }
      else if value == "}" { return Err("VDF 缺少值".into()); }
      else if in_libraries && (key.eq_ignore_ascii_case("path") || key.parse::<u32>().is_ok())
      {
        let path = PathBuf::from(value); if path.is_absolute() { out.push(path); }
      }
    }
    if depth > 0 { return Err("VDF 缺少闭括号".into()); } Ok(())
  }
  let mut out = vec![]; entries(&tokens, &mut 0, 0, false, &mut out)?; Ok(out)
}

pub fn scan(locations: Locations, context: &TaskContext) -> Result<Vec<LocalRunner>, String>
{
  let mut roots = locations.steam;
  let mut known = BTreeSet::new();
  roots.retain(|path| path.canonicalize().is_ok_and(|p| known.insert(p)));
  let mut libraries = roots.clone();
  for root in &roots
  {
    context.check()?;
    for file in [root.join("steamapps/libraryfolders.vdf"), root.join("config/libraryfolders.vdf")]
    {
      match fs::File::open(&file)
      {
        Ok(file) => {
          let mut text = String::new();
          if let Err(error) = file.take(2 * 1024 * 1024 + 1).read_to_string(&mut text) { context.log(format!("Steam 库目录读取失败：{error}\n")); continue; }
          if text.len() > 2 * 1024 * 1024 { context.log("Steam 库配置超过 2 MiB，跳过\n".into()); continue; }
          match library_paths(&text) { Ok(paths) => libraries.extend(paths), Err(error) => context.log(format!("Steam 库配置跳过：{error}\n")) }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
        Err(error) => context.log(format!("Steam 库目录读取失败：{error}\n")),
      }
    }
  }
  if libraries.len() > 512 { return Err("Steam 库数量超过 512".into()); }
  let mut found = vec![];
  let mut visited = BTreeSet::new();
  let mut seen = BTreeSet::new();
  fn add(path: PathBuf, kind: &str, source: &str, found: &mut Vec<LocalRunner>, seen: &mut BTreeSet<(String, PathBuf)>)
  {
    let valid = if kind == "proton" { path.join("proton").is_file() } else {
      use std::os::unix::fs::PermissionsExt;
      path.is_file() && path.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    };
    if !valid { return; }
    let Ok(canonical) = path.canonicalize() else { return; };
    if seen.insert((kind.into(), canonical.clone()))
    {
      let name = if source == "PATH" { format!("系统 {}", path.file_name().unwrap_or_default().to_string_lossy()) } else if kind == "wine" { path.parent().filter(|p| p.file_name().is_some_and(|n| n == "bin")).and_then(Path::parent).and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "系统 Wine".into()) }
        else { path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() };
      found.push(LocalRunner { name, kind: kind.into(), path: canonical, source: source.into() });
    }
  }
  let mut directories: Vec<(PathBuf, &str)> = vec![];
  for root in roots { directories.push((root.join("compatibilitytools.d"), "Steam 自定义工具")); }
  for library in libraries { directories.push((library.join("steamapps/common"), "Steam 游戏库")); directories.push((library.join("steamapps"), "Steam 游戏库")); }
  for root in locations.wine { directories.push((root, "Lutris runners")); }
  if let Some(root) = locations.components
  {
    directories.push((root.join("proton/proton"), "Rubbris 组件"));
    directories.push((root.join("wine/wine"), "Rubbris 组件"));
    directories.push((root.join("umu/umu"), "Rubbris 组件"));
  }
  for (directory, source) in directories
  {
    context.check()?;
    let Ok(canonical) = directory.canonicalize() else { continue; };
    if !visited.insert(canonical) { continue; }
    let entries = match fs::read_dir(&directory) { Ok(entries) => entries, Err(error) => { context.log(format!("跳过 {}：{error}\n", directory.display())); continue; } };
    for (index, entry) in entries.enumerate()
    {
      context.check()?;
      if index >= 10_000 { return Err("扫描目录条目超过 10000".into()); }
      let Ok(entry) = entry else { continue; };
      let path = entry.path();
      add(path.clone(), "proton", source, &mut found, &mut seen);
      add(path.join("bin/wine"), "wine", source, &mut found, &mut seen);
      add(path.join("umu-run"), "umu", source, &mut found, &mut seen);
    }
  }
  for directory in locations.programs
  {
    context.check()?;
    for (file, kind) in [("wine", "wine"), ("wine64", "wine"), ("umu-run", "umu")]
    { add(directory.join(file), kind, "PATH", &mut found, &mut seen); }
  }
  found.sort_by(|a,b| (&a.kind, a.name.to_lowercase(), &a.path).cmp(&(&b.kind, b.name.to_lowercase(), &b.path)));
  Ok(found)
}
