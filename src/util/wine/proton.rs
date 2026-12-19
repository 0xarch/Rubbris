use std::{env, fs, io::Read, path::{Path, PathBuf}};
use crate::{discovery, types::GameSettings, util};
use super::{components::data_dir, Environment, runtime_dir};

pub(super) enum Launcher
{
  Wine(PathBuf),
  Umu { program: Option<PathBuf>, root: Option<PathBuf> },
}

pub(super) fn launcher(settings: &GameSettings) -> Result<Launcher, String>
{
  match settings.wine_options.mode.as_str()
  {
    "umu" => return Ok(Launcher::Umu { program: None, root: None }),
    "" | "wine" => {},
    _ => return Err(crate::tr!("Wine mode must be wine or umu")),
  }
  let program = util::executable(&settings.wine)?;
  if let Some(root) = discovery::proton_root(&program)
  { return Ok(Launcher::Umu { program: None, root: Some(root) }); }
  if program.file_name().is_some_and(|name| name == "umu-run" || name == "umu_run.py")
  { return Ok(Launcher::Umu { program: Some(program), root: None }); }
  if program.file_name().is_some_and(|name| name == "proton")
  { return Err(crate::tr!("Select umu mode in Wine options")); }
  Ok(Launcher::Wine(program))
}

pub fn uses_umu(settings: &GameSettings) -> bool
{
  matches!(launcher(settings), Ok(Launcher::Umu { .. }))
}

fn proton_path(value: &str, components: &str) -> Result<String, String>
{
  match value
  {
    "" | "ge-proton" | "GE-Proton (Latest)" => return Ok("GE-Proton".into()),
    "GE-Proton" | "UMU-Proton" | "GE-Latest" | "UMU-Latest" => return Ok(value.to_string()),
    _ => {},
  }
  let path = util::expand_home(value)?;
  let root = if path.is_absolute() { discovery::proton_root(&path) }
    else { discovery::find_proton(value, components) };
  root.map(|p| p.to_string_lossy().into_owned())
    .ok_or_else(|| crate::tr!("Proton build {version} was not found. Select its installation directory.", version = value))
}

fn lookup_id(settings: &GameSettings, store: &str) -> Option<String>
{
  let appid = &settings.wine_options.appid;
  if store.is_empty() || appid.is_empty() { return None; }
  let path = runtime_dir(settings, "umu-games")?.join("umu-games.json");
  let file = fs::File::open(path).ok()?;
  if !file.metadata().ok()?.is_file() { return None; }
  let games: serde_json::Value = serde_json::from_reader(file.take(16 * 1024 * 1024)).ok()?;
  games.as_array()?.iter().find_map(|row| {
    let id = &row["appid"];
    let matches = id.as_str() == Some(appid) || id.as_u64().is_some_and(|value| value.to_string() == *appid);
    if !matches || row["store"].as_str()? != store { return None; }
    row["umu_id"].as_str().filter(|s| !s.is_empty()).map(String::from)
  })
}

fn metadata(settings: &GameSettings, environment: &mut Environment)
{
  let options = &settings.wine_options;
  let store = if options.store.is_empty() {
    match options.service.as_str() { "humblebundle" => "humble", "ea_app" => "ea", other => other }
  } else { &options.store };
  if !store.is_empty() { environment.entry("STORE".into()).or_insert_with(|| store.to_owned()); }
  let store = environment.get("STORE").map(String::as_str).unwrap_or("");
  if !environment.contains_key("GAMEID")
  {
    let id = environment.get("UMU_ID").filter(|s| !s.is_empty()).cloned()
      .or_else(|| (!options.game_id.is_empty()).then(|| options.game_id.clone()))
      .or_else(|| lookup_id(settings, store)).unwrap_or_else(|| "umu-default".into());
    environment.insert("GAMEID".into(), id);
  }
  // A game may redirect saves by changing HOME or XDG_DATA_HOME. Keep
  // UMU's own downloads shared between games in the launcher's data dir.
  let key = if Path::new("/.flatpak-info").exists() || env::var("container").as_deref() == Ok("flatpak")
    { "HOST_XDG_DATA_HOME" } else { "XDG_DATA_HOME" };
  if [key, "HOME"].iter().any(|&k| environment.get(k).is_some_and(|v| env::var(k).as_ref() != Ok(v)))
    && let Some(data) = data_dir(key)
  { environment.entry("UMU_FOLDERS_PATH".into()).or_insert_with(|| data.to_string_lossy().into_owned()); }
  if let Some(locale) = environment.get("LC_ALL").filter(|s| !s.is_empty()).cloned()
  { environment.entry("HOST_LC_ALL".into()).or_insert(locale); }
}

pub(super) fn prepare(settings: &GameSettings, environment: &mut Environment, prefix: &Path,
  program: Option<PathBuf>, root: Option<PathBuf>) -> Result<PathBuf, String>
{
  let options = &settings.wine_options;
  if prefix.join("user.reg").exists() && !prefix.join("tracked_files").exists() && !prefix.join("version").exists() && !options.allow_prefix_conversion
  { return Err(crate::tr!("This prefix may belong to standard Wine. Use a new prefix or explicitly set allow_prefix_conversion=true to allow Proton conversion")); }
  let program = if let Some(program) = program { program }
    else if options.umu_program.is_empty() || options.umu_program == "umu-run" {
      discovery::find_umu(&options.component_root).ok_or_else(|| crate::tr!("Install UMU Launcher or select the umu-run executable"))?
    } else { util::executable(&options.umu_program)? };
  if discovery::proton_root(&program).is_some() || program.file_name().is_some_and(|v| v == "wine" || v == "wine64")
  { return Err(crate::tr!("Select umu-run as the UMU executable")); }

  let selected = environment.get("PROTONPATH").filter(|s| !s.is_empty()).map(String::as_str)
    .or_else(|| root.as_ref().and_then(|p| p.to_str())).unwrap_or(&options.proton_path);
  let path = proton_path(selected, &options.component_root)?;
  let verb = environment.get("PROTON_VERB").filter(|s| !s.is_empty()).unwrap_or(&options.proton_verb);
  let verb = if verb.is_empty() { "waitforexitandrun" } else { verb.as_str() };
  if !matches!(verb, "waitforexitandrun" | "run" | "runinprefix") { return Err(crate::tr!("Invalid Proton verb")); }
  environment.insert("PROTON_VERB".into(), verb.to_owned());
  let wayland = options.wayland && (!Path::new(&path).is_absolute() ||
    ["files", "dist"].iter().all(|dir| super::wayland_supported(&Path::new(&path).join(dir))));
  environment.insert("PROTONPATH".into(), path);
  environment.remove("WINE");
  metadata(settings, environment);
  for (wine, proton) in [("WINEESYNC", "PROTON_NO_ESYNC"), ("WINEFSYNC", "PROTON_NO_FSYNC")]
  {
    if environment.get(wine).is_some_and(|v| v == "0") { environment.entry(proton.into()).or_insert("1".into()); }
  }
  if wayland { environment.entry("PROTON_ENABLE_WAYLAND".into()).or_insert("1".into()); }
  if options.hdr && environment.get("PROTON_ENABLE_WAYLAND").is_some_and(|v| v == "1")
  { environment.entry("PROTON_ENABLE_HDR".into()).or_insert("1".into()); }
  Ok(program)
}
