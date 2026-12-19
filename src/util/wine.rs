//! Shared, non-mutating Wine launch plan for games, installers and plugins.
mod capabilities;
mod components;
mod proton;

use std::{collections::BTreeMap, env, fs, io::Read, path::{Path, PathBuf}};
use crate::{types::GameSettings, util};
pub use capabilities::{vulkan_supported, wayland_supported};
pub use components::runtime_dir;
pub use proton::uses_umu;

type Environment = BTreeMap<String, String>;

pub fn prefix(settings: &GameSettings) -> Result<PathBuf, String>
{
  let configured = (!settings.prefix.is_empty()).then(|| settings.prefix.clone())
    .or_else(|| settings.environment.get("WINEPREFIX").filter(|s| !s.is_empty()).cloned())
    .or_else(|| env::var("WINEPREFIX").ok().filter(|s| !s.is_empty()));
  if let Some(value) = configured
  {
    let path = util::expand_home(&value)?;
    if !path.is_absolute() || (path.exists() && !path.is_dir())
    { return Err(crate::tr!("Wine prefix must be an absolute directory path")); }
    return Ok(path);
  }
  let target = util::expand_home(&settings.executable)?;
  for parent in target.ancestors().skip(1).filter(|p| p.is_absolute() && p.parent().is_some())
  {
    for path in [parent.to_owned(), parent.join("prefix"), parent.join("pfx")]
    {
      if path.join("drive_c").is_dir() && path.join("user.reg").is_file() { return Ok(path); }
    }
  }
  Err(crate::tr!("Explicitly specify a Wine prefix"))
}

fn architecture(path: &Path, configured: &str, umu: bool) -> Result<&'static str, String>
{
  // The architecture is in the header. Registry values can contain non-UTF8
  // data, and a full system.reg can be hundreds of megabytes.
  let mut header = Vec::new();
  let registry = path.join("system.reg");
  if registry.is_file()
  {
    fs::File::open(registry).and_then(|file| file.take(4096).read_to_end(&mut header)).map_err(|e| e.to_string())?;
  }
  let text = String::from_utf8_lossy(&header);
  let existing = text.lines().find_map(|line| line.strip_prefix("#arch=")).map(str::trim);
  let arch = match configured
  {
    "" | "auto" => existing.unwrap_or(if cfg!(target_pointer_width = "64") || umu { "win64" } else { "win32" }),
    other => other,
  };
  if existing.is_some_and(|value| value != arch)
  { return Err(crate::tr!("The selected architecture does not match the existing prefix")); }
  match arch
  {
    "win64" => Ok("win64"),
    "win32" if umu => Err(crate::tr!("Proton/UMU does not support win32 prefixes")),
    "win32" => Ok("win32"),
    _ => Err(crate::tr!("Wine architecture must be auto, win32 or win64")),
  }
}

fn debugging(settings: &GameSettings, environment: &mut Environment)
{
  let options = &settings.wine_options;
  let debug = match options.debug.as_str()
  {
    "inherit" => return,
    "" if options.debug_inherit => return,
    "" if options.debug_enabled => "",
    "" if settings.source == "lutris" => "-all",
    "" => return,
    value => value,
  };
  let value = environment.entry("WINEDEBUG".into()).or_insert_with(|| debug.into());
  let (dxvk, umu) = match value.as_str()
  {
    "" => ("info", "warning"),
    "+all" => ("debug", "debug"),
    _ => ("error", "1"),
  };
  environment.entry("DXVK_LOG_LEVEL".into()).or_insert(dxvk.into());
  environment.entry("UMU_LOG".into()).or_insert(umu.into());
}

fn tuning(settings: &GameSettings, environment: &mut Environment, umu: bool) -> Result<(), String>
{
  let options = &settings.wine_options;
  let imported = settings.source == "lutris";
  let dxvk = options.dxvk != Some(false) && vulkan_supported();
  let defaults = [
    ("WINEESYNC", options.esync.or_else(|| imported.then(capabilities::esync_supported))),
    ("WINEFSYNC", options.fsync.or_else(|| imported.then(capabilities::fsync_supported))),
    ("WINE_FULLSCREEN_FSR", options.fsr.or(imported.then_some(true))),
    ("WINE_LARGE_ADDRESS_AWARE", options.large_address_aware.or((dxvk && (imported || options.dxvk == Some(true))).then_some(true))),
  ];
  for (key, value) in defaults
  {
    if let Some(value) = value { environment.entry(key.into()).or_insert(if value { "1" } else { "0" }.into()); }
  }
  if environment.get("WINEESYNC").is_some_and(|v| v == "1") && !capabilities::esync_supported()
  { return Err(crate::tr!("Esync requires a hard open-file limit of at least 524288. Disable Esync or increase the limit.")); }
  if environment.get("WINEFSYNC").is_some_and(|v| v == "1") && !capabilities::fsync_supported()
  { return Err(crate::tr!("Fsync is unavailable on this kernel. Disable Fsync for this game.")); }

  if !dxvk { environment.entry("PROTON_USE_WINED3D".into()).or_insert("1".into()); }
  if umu
  {
    environment.entry("PROTON_DXVK_D3D8".into()).or_insert(if dxvk { "1" } else { "0" }.into());
    if dxvk && capabilities::legacy_vulkan() { environment.entry("PROTON_DXVK_SAREK".into()).or_insert("1".into()); }
  }
  if let Some(enabled) = options.dxvk_nvapi.or(imported.then_some(true))
  {
    if enabled { environment.entry("DXVK_NVAPIHACK".into()).or_insert("0".into()); }
    environment.entry("DXVK_ENABLE_NVAPI".into()).or_insert(if enabled { "1" } else { "0" }.into());
  }
  for (enabled, configured, key, name) in [
    (options.battleye, &options.battleye_runtime, "PROTON_BATTLEYE_RUNTIME", "battleye_runtime"),
    (options.eac, &options.eac_runtime, "PROTON_EAC_RUNTIME", "eac_runtime"),
  ]
  {
    if enabled == Some(false) || environment.contains_key(key) { continue; }
    let path = if configured.is_empty() { runtime_dir(settings, name) }
      else { Some(util::expand_home(configured)?) };
    if let Some(path) = path
    {
      if !path.is_absolute() || !path.is_dir() { return Err(crate::tr!("{key} must point to an installed runtime directory", key = key)); }
      environment.insert(key.into(), path.to_string_lossy().into_owned());
    }
  }
  Ok(())
}

fn overrides(settings: &GameSettings, environment: &mut Environment) -> Result<(), String>
{
  let mut entries = Vec::new();
  for (name, value) in &settings.wine_options.dll_overrides
  {
    if name.is_empty() || name.contains(['=', ';', '\0']) || value.contains([';', '\0'])
    { return Err(crate::tr!("Invalid DLL overrides format")); }
    let order = value.replace(' ', "").replace("native", "n").replace("builtin", "b").replace("disabled", "");
    entries.push(format!("{name}={order}"));
  }
  // An explicit environment setting takes precedence over the runner's DLL
  // choices. Let the prefix layer add overrides only for deployed libraries.
  if let Some(existing) = environment.get("WINEDLLOVERRIDES") { entries.push(existing.clone()); }
  if settings.source == "lutris" && !entries.iter().flat_map(|entry| entry.split(';'))
    .filter_map(|entry| entry.split_once('=')).flat_map(|(names, _)| names.split(','))
    .any(|name| name.trim().eq_ignore_ascii_case("winemenubuilder"))
  { entries.push("winemenubuilder=".into()); }
  if !entries.is_empty() { environment.insert("WINEDLLOVERRIDES".into(), entries.join(";")); }
  Ok(())
}

fn runtime_libraries(settings: &GameSettings, environment: &mut Environment) -> Result<(), String>
{
  if settings.execution.disable_runtime || settings.execution.use_sniper_runtime
    || settings.environment.contains_key("LD_LIBRARY_PATH") { return Ok(()); }
  let mut extra = Vec::new();
  for name in ["Ubuntu-18.04-i686", "Ubuntu-18.04-x86_64"]
  {
    if let Some(path) = runtime_dir(settings, name) { extra.push(path); }
  }
  if extra.is_empty() { return Ok(()); }
  let previous = environment.get("LD_LIBRARY_PATH").cloned().or_else(|| env::var("LD_LIBRARY_PATH").ok());
  let mut paths: Vec<PathBuf> = previous.as_ref().map(|s| env::split_paths(s).collect()).unwrap_or_default();
  for path in extra { if !paths.contains(&path) { paths.push(path); } }
  environment.insert("LD_LIBRARY_PATH".into(), env::join_paths(paths).map_err(|e| e.to_string())?.to_string_lossy().into_owned());
  Ok(())
}

fn bundled_libraries(settings: &GameSettings, environment: &mut Environment, program: &Path) -> Result<(), String>
{
  let Some(root) = program.parent().filter(|p| p.ends_with("bin")).and_then(Path::parent) else { return Ok(()); };
  if matches!(root.to_str(), Some("/" | "/usr" | "/usr/local")) { return Ok(()); }
  for (suffix, variable) in [("mono", "WINE_MONO_CACHE_DIR"), ("gecko", "WINE_GECKO_CACHE_DIR")]
  {
    let path = root.join(suffix);
    if path.is_dir() { environment.entry(variable.into()).or_insert_with(|| path.to_string_lossy().into_owned()); }
  }
  let libraries = [root.join("lib64"), root.join("lib")];
  let plugins: Vec<_> = libraries.iter().map(|p| p.join("gstreamer-1.0")).filter(|p| p.is_dir()).collect();
  if !plugins.is_empty()
  {
    let value = env::join_paths(plugins).map_err(|e| e.to_string())?;
    environment.entry("GST_PLUGIN_SYSTEM_PATH_1_0".into()).or_insert_with(|| value.to_string_lossy().into_owned());
  }
  if !settings.execution.disable_runtime && !settings.execution.use_sniper_runtime
    && !settings.environment.contains_key("LD_LIBRARY_PATH")
  {
    let mut paths: Vec<_> = libraries.into_iter().filter(|p| p.is_dir()).collect();
    if !paths.is_empty()
    {
      if let Some(previous) = environment.get("LD_LIBRARY_PATH").cloned().or_else(|| env::var("LD_LIBRARY_PATH").ok())
      { paths.extend(env::split_paths(&previous)); }
      environment.insert("LD_LIBRARY_PATH".into(), env::join_paths(paths).map_err(|e| e.to_string())?.to_string_lossy().into_owned());
    }
  }
  Ok(())
}

pub fn prepare(settings: &GameSettings, environment: &mut Environment) -> Result<PathBuf, String>
{
  let launch = proton::launcher(settings)?;
  let umu = matches!(launch, proton::Launcher::Umu { .. });
  let path = prefix(settings)?;
  let arch = architecture(&path, &settings.arch, umu)?;
  environment.insert("WINEPREFIX".into(), path.to_string_lossy().into_owned());
  environment.insert("WINEARCH".into(), arch.into());
  debugging(settings, environment);
  tuning(settings, environment, umu)?;
  overrides(settings, environment)?;
  runtime_libraries(settings, environment)?;
  match launch
  {
    proton::Launcher::Wine(program) =>
    {
      if settings.wine_options.hdr { return Err(crate::tr!("Proton HDR requires UMU mode")); }
      bundled_libraries(settings, environment, &program)?;
      environment.insert("WINE".into(), program.to_string_lossy().into_owned());
      Ok(program)
    }
    proton::Launcher::Umu { program, root } => proton::prepare(settings, environment, &path, program, root),
  }
}
