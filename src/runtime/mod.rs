use std::path::{Path, PathBuf};
use crate::{context::TaskContext, net, storage::{self, discovery}, task::{self, TaskHandle}, types::{ComponentRelease, GameSettings, TaskEvent}};

pub fn resolve_wine(settings: &mut GameSettings, runners: &Path, context: &TaskContext) -> Result<(), String>
{
  let locations = discovery::locations(&runners.to_string_lossy(), &settings.wine_options.component_root)?;
  let installed = discovery::RunnerDirectories::new(locations, None, Some(context))?;
  resolve_installed(settings, &installed)
}

pub fn resolve_installed(settings: &mut GameSettings, installed: &discovery::RunnerDirectories) -> Result<(), String>
{
  let version = settings.wine.as_str();
  let options = &mut settings.wine_options;
  if let Some(runtime) = &installed.runtime
  { options.components.insert("lutris-runtime".into(), runtime.to_string_lossy().into_owned()); }
  let mut proton = None;
  let mut wine = None;
  if let Some(path) = discovery::system_wine(version) { wine = Some(path); }
  else if matches!(version, "" | "ge-proton" | "GE-Proton" | "GE-Proton (Latest)" | "umu-run" | "umu_run.py")
  { proton = Some("GE-Proton".to_string()); }
  else if version == "custom" || Path::new(version).is_absolute()
  {
    let path = if version == "custom" { &settings.custom_wine } else { version };
    if path.is_empty() { return Err(crate::tr!("Missing custom_wine_path")); }
    let path = crate::util::expand_home(path)?;
    if let Some(root) = discovery::proton_root(&path) { proton = Some(root.to_string_lossy().into_owned()); }
    else if path.file_name().is_some_and(|name| name == "umu-run" || name == "umu_run.py")
    {
      options.umu_program = path.to_string_lossy().into_owned();
      proton = Some("GE-Proton".into());
    }
    else { wine = Some(path); }
  }
  else if version.contains('/') || matches!(version, "." | "..")
  { settings.wine.clear(); return Err(crate::tr!("Invalid Wine version name")); }
  else if let Some(path) = installed.proton(version) { proton = Some(path.to_string_lossy().into_owned()); }
  else
  {
    // Wine-GE archives can be named wine-lutris-GE-Proton... despite containing ordinary Wine.
    let path = |root: &PathBuf| root.join(version).join("bin/wine");
    let found = installed.wine(version);
    if found.is_none() && !version.starts_with("wine-") && !version.starts_with("lutris-")
      && version.to_ascii_lowercase().contains("proton")
    { proton = Some(version.to_string()); }
    else { wine = found.or_else(|| installed.wine.first().map(path)); }
  }
  if let Some(path) = wine
  {
    settings.wine = path.to_string_lossy().into_owned();
    options.mode = "wine".into();
  }
  else if let Some(path) = proton
  {
    options.mode = "umu".into();
    options.proton_path = path;
    if options.umu_program.is_empty() && let Some(program) = &installed.umu
    { options.umu_program = program.to_string_lossy().into_owned(); }
    if let Some(value) = settings.environment.get_mut("PROTONPATH") && let Some(root) = installed.proton(value)
    { *value = root.to_string_lossy().into_owned(); }
  }
  Ok(())
}

pub fn is_library_runtime(path: &Path) -> bool
{
  path.parent().and_then(Path::file_name).is_some_and(|name| name.to_string_lossy().starts_with("Ubuntu-"))
}

pub fn apply_component(settings: &mut GameSettings, kind: &str, path: &Path)
{
  let options = &mut settings.wine_options;
  let directory = path.to_string_lossy().into_owned();
  let name = if kind == "runtime" { path.parent().and_then(Path::file_name).and_then(|s| s.to_str()).unwrap_or("") } else { kind };
  match name
  {
    "wine" => { settings.wine = path.join("bin/wine").to_string_lossy().into_owned(); options.mode = "wine".into(); }
    "proton" => { options.mode = "umu".into(); options.proton_path = directory; }
    "umu" => options.umu_program = path.join("umu-run").to_string_lossy().into_owned(),
    "battleye_runtime" => { options.battleye = Some(true); options.battleye_runtime = directory; }
    "eac_runtime" => { options.eac = Some(true); options.eac_runtime = directory; }
    "dxvk" | "vkd3d" | "dxvk-nvapi" | "d3d_extras" | "dgvoodoo2" => {
      options.versions.remove(name);
      options.components.insert(name.to_string(), directory);
    }
    _ if kind == "runtime" && is_library_runtime(path) => settings.runtime_directory = directory,
    _ => {},
  }
}

pub fn refresh(source: String, pin: Option<String>) -> TaskHandle
{
  task::spawn(move |context|
  {
    let releases = catalog(&source, pin.as_deref(), &context)?;
    let count = releases.len();
    context.events.send(TaskEvent::Catalog(releases)).map_err(|e| e.to_string())?;
    Ok(crate::tr!("Retrieved {count} component versions", count = count))
  })
}

fn catalog(source: &str, pin: Option<&str>, context: &TaskContext) -> Result<Vec<ComponentRelease>, String>
{
  context.check()?;
  if source == "lutris-runtime"
  {
    let metadata = net::json("https://lutris.net/api/runtimes/versions", context)?;
    let runtimes = metadata["runtimes"].as_object().ok_or_else(|| crate::tr!("Invalid Lutris runtime catalog format"))?;
    let mut result = vec![];
    for (name, data) in runtimes
    {
      if !["Ubuntu-18.04-i686", "Ubuntu-18.04-x86_64", "d3d_extras", "dxvk-nvapi", "gamecontrollerdb",
        "umu-games", "winetricks", "battleye_runtime", "eac_runtime", "dgvoodoo2"].contains(&name.as_str()) { continue; }
      let Some(url) = data["url"].as_str().filter(|s| !s.is_empty()) else { continue; };
      result.push(ComponentRelease { name: name.clone(), version: data["created_at"].as_str().unwrap_or("unknown").replace(':', "-"),
        url: url.into(), sha256: None, kind: "runtime".into() });
    }
    return Ok(result);
  }
  if source == "lutris-runners"
  {
    let metadata = net::json("https://lutris.net/api/runners/wine", context)?;
    let versions = metadata["versions"].as_array().ok_or_else(|| crate::tr!("Invalid Lutris runner catalog format"))?;
    return Ok(versions.iter().filter_map(|entry| {
      let arch = entry["architecture"].as_str()?;
      if arch != std::env::consts::ARCH { return None; }
      let name = entry["version"].as_str()?;
      Some(ComponentRelease { name: "wine".into(), version: format!("{name}-{arch}"),
        url: entry["url"].as_str()?.into(), sha256: None, kind: "wine".into() })
    }).collect());
  }
  let (repository, name) = match source
  {
    "dxvk" => ("doitsujin/dxvk", "dxvk"),
    "vkd3d" => ("HansKristian-Work/vkd3d-proton", "vkd3d"),
    "wine" => ("lutris/wine", "wine"),
    "wine-ge" => ("GloriousEggroll/wine-ge-custom", "wine"),
    "proton" => ("GloriousEggroll/proton-ge-custom", "proton"),
    "umu" => ("Open-Wine-Components/umu-launcher", "umu"),
    _ => return Err(crate::tr!("Unknown component source")),
  };
  let endpoint = format!("https://api.github.com/repos/{repository}/releases");
  let metadata = net::json(&format!("{endpoint}?per_page=30"), context)?;
  let mut releases = metadata.as_array().ok_or_else(|| crate::tr!("Invalid GitHub release catalog format"))?.clone();
  let arch = std::env::consts::ARCH;
  if source == "proton" && let Some(version) = pin.and_then(|s| Path::new(s).file_name()?.to_str())
  {
    let tag = version.strip_suffix(&format!("-{arch}")).unwrap_or(version);
    if tag.strip_prefix("GE-Proton").and_then(|s| s.split_once('-')).is_some_and(|(major,minor)|
      major.parse::<u32>().is_ok() && minor.parse::<u32>().is_ok())
    {
      if let Some(index) = releases.iter().position(|release| release["tag_name"] == tag) { releases.swap(0, index); }
      else {
        match net::json(&format!("{endpoint}/tags/{tag}"), context) {
          Ok(release) => releases.insert(0, release),
          Err(error) => { context.check()?; context.log(format!("{tag}: {error}\n")); }
        }
      }
    }
  }
  let mut result = vec![];
  for release in releases
  {
    if release["draft"].as_bool() == Some(true) || release["prerelease"].as_bool() == Some(true) { continue; }
    let Some(assets) = release["assets"].as_array() else { continue; };
    for asset in assets
    {
      let filename = asset["name"].as_str().unwrap_or("");
      if ![".tar.gz", ".tar.xz", ".tar.zst", ".tar"].iter().any(|suffix| filename.ends_with(suffix)) { continue; }
      if source == "proton"
      {
        let Some(tag) = release["tag_name"].as_str() else { continue; };
        let native = format!("{tag}-{arch}.tar.gz");
        let legacy = arch == "x86_64" && filename == format!("{tag}.tar.gz")
          && !assets.iter().any(|asset| asset["name"] == native);
        if filename != native && !legacy { continue; }
      }
      if source == "umu" && !filename.contains("zipapp") { continue; }
      if name == "wine" && !filename.ends_with(&format!("{arch}.tar.xz")) { continue; }
      let Some(url) = asset["browser_download_url"].as_str() else { continue; };
      // Assets in the same release can be distinct Wine variants.
      let version = if name == "wine" { filename.trim_end_matches(".tar.xz").to_string() }
        else { release["tag_name"].as_str().unwrap_or(filename).into() };
      let sha256 = asset["digest"].as_str().and_then(|s| s.strip_prefix("sha256:")).map(str::to_string);
      if source == "proton" && sha256.is_none()
      {
        let checksum = format!("{}.sha512sum", filename.trim_end_matches(".tar.gz"));
        if !assets.iter().any(|asset| asset["name"] == checksum) { continue; }
      }
      result.push(ComponentRelease { name: name.into(), version, url: url.into(), sha256, kind: name.into() });
    }
  }
  Ok(result)
}

pub fn install(release: ComponentRelease, root: PathBuf) -> TaskHandle
{
  task::spawn(move |context|
  {
    let destination = install_release(&release, &root, &context)?;
    // Lutris's Wine catalog can include Proton builds. Inspect the actual payload.
    let kind = if release.kind == "wine" && destination.join("proton").is_file() { "proton".into() } else { release.kind.clone() };
    context.events.send(TaskEvent::Installed { kind, path: destination.clone() }).map_err(|e| e.to_string())?;
    Ok(crate::tr!("Installed {name} {version}: {destination}", name = release.name, version = release.version, destination = destination.display()))
  })
}

pub fn install_release(release: &ComponentRelease, root: &Path, context: &TaskContext) -> Result<PathBuf, String>
{
  context.check()?;
  let installation = storage::components::Installation::new(root, release)?;
  if installation.is_installed(release)?
  {
    context.log(crate::tr!("This version is installed; skipping download\n"));
    return Ok(installation.destination.clone());
  }
  let work = installation.workspace()?;
  let archive = work.path().join("download.part");
  // Older GE releases predate GitHub asset digests. Verify their official
  // checksum file and still record SHA-256 in the local installation manifest.
  let sha512 = if release.kind == "proton" && release.sha256.is_none()
  {
    let base = release.url.strip_suffix(".tar.gz").ok_or_else(|| crate::tr!("Invalid SHA-512 checksum"))?;
    Some(net::sha512sum(&format!("{base}.sha512sum"), context)?)
  }
  else { None };
  if release.sha256.is_none() && sha512.is_none()
  { context.log(crate::tr!("Upstream provides no SHA-256; downloading over HTTPS and recording the local digest\n")); }
  let mut downloaded = None;
  for attempt in 0..3
  {
    context.check()?;
    let attempt_path = archive.with_extension(format!("part-{attempt}"));
    match net::download_checked(&release.url, &attempt_path, release.sha256.as_deref(), sha512.as_deref(), context)
    {
      Ok(digest) => { downloaded = Some((attempt_path, digest)); break; }
      Err(error) =>
      {
        context.check()?;
        if attempt == 2 { return Err(error); }
        context.log(crate::tr!("Download failed; retrying ({attempt}/3): {error}\n", attempt = attempt + 2, error = error));
        for _ in 0..10 { context.check()?; std::thread::sleep(std::time::Duration::from_millis(100)); }
      }
    }
  }
  let (archive, digest) = downloaded.ok_or_else(|| crate::tr!("Download did not complete"))?;
  context.check()?;
  let content = work.path().join("content");
  std::fs::create_dir(&content).map_err(|e| e.to_string())?;
  if release.kind == "runtime" && release.name == "umu-games" && release.url.ends_with(".json.xz")
  {
    use std::io::Read;
    let file = std::fs::File::open(&archive).map_err(|e| e.to_string())?;
    let mut data = Vec::new();
    xz2::read::XzDecoder::new(file).take(16 * 1024 * 1024 + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.len() > 16 * 1024 * 1024 || !serde_json::from_slice::<serde_json::Value>(&data).is_ok_and(|value| value.is_array())
    { return Err(crate::tr!("Invalid UMU game database")); }
    std::fs::write(content.join("umu-games.json"), data).map_err(|e| e.to_string())?;
  }
  else { storage::archive::extract(&archive, &release.url, &content, context)?; }
  context.check()?;
  installation.commit(&content, release, &digest, context)?;
  Ok(installation.destination.clone())
}

pub fn apply_environment(directory: &str, environment: &mut std::collections::BTreeMap<String, String>) -> Result<(), String>
{
  if directory.is_empty() { return Ok(()); }
  let path = crate::util::expand_home(directory)?;
  if !path.is_absolute() || !path.is_dir() { return Err(crate::tr!("Runtime directory must be a valid absolute path")); }
  let mut libraries = vec![];
  // Lutris Ubuntu runtime archives place shared libraries directly at their root.
  let has_libraries = std::fs::read_dir(&path).map_err(|e| e.to_string())?.flatten().any(|entry|
    entry.file_name().to_string_lossy().contains(".so") && entry.path().is_file());
  if has_libraries { libraries.push(path.clone()); }
  for suffix in ["lib", "lib64", "usr/lib", "usr/lib64", "lib/x86_64-linux-gnu", "lib/i386-linux-gnu"]
  {
    let candidate = path.join(suffix);
    if candidate.is_dir() { libraries.push(candidate); }
  }
  if libraries.is_empty() { return Err(crate::tr!("Runtime directory contains no shared libraries or supported library directories (lib, lib64, usr/lib, etc.)")); }
  let inherited = environment.get("LD_LIBRARY_PATH").cloned().or_else(|| std::env::var("LD_LIBRARY_PATH").ok());
  if let Some(value) = inherited { libraries.extend(std::env::split_paths(&value)); }
  let value = std::env::join_paths(libraries).map_err(|e| e.to_string())?;
  environment.insert("LD_LIBRARY_PATH".into(), value.to_string_lossy().into_owned());
  Ok(())
}
