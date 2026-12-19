pub mod managed;
pub use rubbris::discovery;
pub mod state;
pub mod components;
pub mod archive;
use std::{collections::BTreeMap, fs, path::{Component, Path}};
mod sqlite;
use serde_yaml::{Mapping, Value};
use crate::{context::TaskContext, types::{GameSettings, LibraryGame, LaunchTools}, util};

fn yaml(path: &Path, required: bool) -> Result<Value, String>
{
  let text = match fs::read_to_string(path)
  {
    Ok(text) => text,
    Err(e) if !required && e.kind() == std::io::ErrorKind::NotFound => return Ok(Value::Mapping(Mapping::new())),
    Err(e) => return Err(format!("{}：{e}", path.display())),
  };
  let value: Value = serde_yaml::from_str(&text).map_err(|e| format!("{}：{e}", path.display()))?;
  if value.is_null() { return Ok(Value::Mapping(Mapping::new())); }
  if !value.is_mapping() { return Err(crate::tr!("{path}: configuration must be a mapping", path = path.display())); }
  Ok(value)
}

fn section(value: &Value, key: &str) -> Result<Mapping, String>
{
  match &value[key]
  {
    Value::Null => Ok(Mapping::new()),
    Value::Mapping(map) => Ok(map.clone()),
    _ => Err(crate::tr!("Configuration section {key} must be a mapping", key = key)),
  }
}

fn text(map: &Mapping, key: &str) -> String
{
  map.get(Value::String(key.into())).and_then(Value::as_str).unwrap_or("").into()
}

fn scalar(value: &Value) -> Result<String, String>
{
  match value
  {
    Value::String(s) => Ok(s.clone()),
    Value::Bool(b) => Ok(b.to_string()),
    Value::Number(n) => Ok(n.to_string()),
    _ => Err(crate::tr!("Environment variables and DLL overrides must be strings, numbers or booleans")),
  }
}

fn environment(map: &Mapping) -> Result<BTreeMap<String, String>, String>
{
  match map.get(Value::String("env".into()))
  {
    None | Some(Value::Null) => Ok(BTreeMap::new()),
    Some(Value::Mapping(env)) => env.iter().map(|(k,v)|
    {
      let key = k.as_str().filter(|s| !s.is_empty()).ok_or_else(|| crate::tr!("Invalid environment variable name"))?;
      Ok((key.to_string(), scalar(v)?))
    }).collect(),
    _ => Err(crate::tr!("system.env must be a mapping")),
  }
}

fn boolean(map: &Mapping, key: &str, default: bool) -> Result<bool, String>
{
  match map.get(Value::String(key.into()))
  {
    None | Some(Value::Null) => Ok(default),
    Some(Value::Bool(value)) => Ok(*value),
    _ => Err(crate::tr!("system.{key} must be a boolean", key = key)),
  }
}

fn option_text(map: &Mapping, key: &str) -> Result<String, String>
{
  match map.get(Value::String(key.into()))
  {
    None | Some(Value::Null) => Ok(String::new()),
    Some(value) => scalar(value),
  }
}

fn launch_tools(map: &Mapping) -> Result<LaunchTools, String>
{
  let window_mode = if map.contains_key(Value::String("gamescope_window_mode".into()))
    { option_text(map, "gamescope_window_mode")? } else { "-f".into() };
  if !matches!(window_mode.as_str(), "" | "-f" | "-b") { return Err(crate::tr!("Invalid system.gamescope_window_mode")); }
  Ok(LaunchTools {
    mangohud: boolean(map, "mangohud", false)?, mangohud_dlsym: true,
    gamescope: boolean(map, "gamescope", false)?, gamemode: boolean(map, "gamemode", false)?,
    game_resolution: option_text(map, "gamescope_game_res")?, output_resolution: option_text(map, "gamescope_output_res")?,
    window_mode, fps: option_text(map, "gamescope_fps_limiter")?, fsr_sharpness: option_text(map, "gamescope_fsr_sharpness")?,
    hdr: boolean(map, "gamescope_hdr", false)?, grab_cursor: boolean(map, "gamescope_force_grab_cursor", false)?,
    gamescope_flags: option_text(map, "gamescope_flags")?, ..Default::default()
  })
}

// Used by both the library importer and the Wine installer. Keep structured
// settings separate from explicit system.env overrides so edits take effect.
pub fn apply_wine_options(output: &mut crate::types::WineOptions, options: &Mapping, game: &Mapping) -> Result<(), String>
{
  for (key, setting) in [
    ("esync", &mut output.esync), ("fsync", &mut output.fsync), ("fsr", &mut output.fsr),
    ("dxvk", &mut output.dxvk), ("vkd3d", &mut output.vkd3d), ("dxvk_nvapi", &mut output.dxvk_nvapi),
    ("d3d_extras", &mut output.d3d_extras), ("dgvoodoo2", &mut output.dgvoodoo2),
    ("battleye", &mut output.battleye), ("eac", &mut output.eac),
  ]
  {
    if let Some(value) = options.get(key).and_then(Value::as_bool) { *setting = Some(value); }
  }
  for name in ["dxvk", "vkd3d", "dxvk_nvapi", "d3d_extras", "dgvoodoo2"]
  {
    let version = option_text(options, &format!("{name}_version"))?;
    if !version.is_empty() && version != "auto"
    {
      let name = if name == "dxvk_nvapi" { "dxvk-nvapi" } else { name };
      output.versions.insert(name.into(), version);
    }
  }
  if let Some(overrides) = options.get("overrides").and_then(Value::as_mapping)
  {
    for (dll, order) in overrides
    {
      let order = if order.is_null() { String::new() } else { scalar(order)? };
      output.dll_overrides.insert(scalar(dll)?, order);
    }
  }
  for key in ["Graphics", "Audio", "MouseWarpOverride", "Desktop", "WineDesktop", "ShowCrashDialog",
    "Dpi", "ExplicitDpi", "autoconf_joypad", "desktop_integration"]
  {
    let map = if key == "desktop_integration" { game } else { options };
    if let Some(value) = map.get(key).filter(|v| !v.is_null()) { output.registry.insert(key.into(), scalar(value)?); }
  }
  if let Some(value) = options.get("show_debug").and_then(Value::as_str)
  {
    output.debug_inherit = value == "inherit";
    output.debug_enabled = value.is_empty();
    output.debug = if output.debug_inherit { String::new() } else { value.into() };
  }
  if let Some(value) = options.get("Graphics").and_then(Value::as_str) { output.wayland = value == "wayland"; }
  output.hdr = boolean(options, "proton_hdr", output.hdr)?;
  output.system_winetricks = boolean(options, "system_winetricks", output.system_winetricks)?;
  if let Some(path) = game.get("client_exe").and_then(Value::as_str) { output.client_exe = path.into(); }
  Ok(())
}

fn settings(config: &Path, runner: &str, config_id: &str, directory: &str, fallback_exe: &str) -> Result<GameSettings, String>
{
  if !crate::types::supports_runner(runner)
  {
    return Err(crate::tr!("Unsupported runner: {runner}; this entry requires a native application or standard Wine configuration", runner = runner));
  }
  for value in [runner, config_id]
  {
    if Path::new(value).components().count() != 1 || !matches!(Path::new(value).components().next(), Some(Component::Normal(_)))
    { return Err(crate::tr!("Invalid runner or configpath")); }
  }
  let system = yaml(&config.join("system.yml"), false)?;
  let runner_config = yaml(&config.join("runners").join(format!("{runner}.yml")), false)?;
  let game = yaml(&config.join("games").join(format!("{config_id}.yml")), true)?;
  let mut merged = Mapping::new();
  let mut env = BTreeMap::new();
  for level in [&system, &runner_config, &game]
  {
    let layer = section(level, "system")?;
    env.extend(environment(&layer)?);
    merged.extend(layer);
  }
  let mut options = section(&runner_config, runner)?;
  options.extend(section(&game, runner)?);
  let data = section(&game, "game")?;
  let mut exe = text(&data, "exe");
  if exe.is_empty() { exe = fallback_exe.into(); }
  let mut path = util::expand_home(&exe)?;
  let base = util::expand_home(directory)?;
  if !path.is_absolute() && !directory.is_empty() { path = base.join(path); }
  if !path.is_absolute() && runner == "linux" { path = util::executable(&exe)?; }
  let mut working = text(&data, "working_dir");
  if working.is_empty() && runner == "linux" && !directory.is_empty() { working = directory.into(); }
  if !working.is_empty()
  {
    let p = util::expand_home(&working)?;
    working = if p.is_absolute() { p } else { base.join(p) }.to_string_lossy().into_owned();
  }
  let mut prefix = text(&data, "prefix");
  if !prefix.is_empty()
  {
    let p = util::expand_home(&prefix)?;
    prefix = if p.is_absolute() { p } else { base.join(p) }.to_string_lossy().into_owned();
  }
  let execution = crate::types::ExecutionOptions {
    prefix_command: option_text(&merged, "prefix_command")?, terminal: boolean(&merged, "terminal", false)?, terminal_app: option_text(&merged, "terminal_app")?,
    single_cpu: boolean(&merged, "single_cpu", false)?, limit_cpu_count: option_text(&merged, "limit_cpu_count")?,
    locale: option_text(&merged, "locale")?, pulse_latency: boolean(&merged, "pulse_latency", false)?,
    sdl_gamecontrollerconfig: option_text(&merged, "sdl_gamecontrollerconfig")?, sdl_video_fullscreen: option_text(&merged, "sdl_video_fullscreen")?,
    ld_preload: text(&data, "ld_preload"), ld_library_path: text(&data, "ld_library_path"),
    prelaunch_command: option_text(&merged, "prelaunch_command")?, prelaunch_wait: boolean(&merged, "prelaunch_wait", false)?,
    postexit_command: option_text(&merged, "postexit_command")?, include_processes: option_text(&merged, "include_processes")?,
    exclude_processes: option_text(&merged, "exclude_processes")?, killswitch: option_text(&merged, "killswitch")?,
    disable_runtime: boolean(&merged, "disable_runtime", false)?,
    prefer_system_libs: boolean(&merged, "prefer_system_libs", true)?, use_sniper_runtime: boolean(&merged, "use_sniper_runtime", false)?, sniper_program: String::new(),
    gpu: option_text(&merged, "gpu")?, manual_command: option_text(&merged, "manual_command")?,
    disable_screen_saver: boolean(&merged, "disable_screen_saver", true)?, antimicro_config: option_text(&merged, "antimicro_config")?,
    display: option_text(&merged, "display")?, resolution: option_text(&merged, "resolution")?, reset_desktop: boolean(&merged, "reset_desktop", false)?,
    use_us_layout: boolean(&merged, "use_us_layout", false)?, disable_compositor: boolean(&merged, "disable_compositor", false)?,
  };
  let mut notes = vec![];
  let tools = launch_tools(&merged)?;
  let supported = ["env", "game_path", "mangohud", "gamescope", "gamemode", "gamescope_game_res", "gamescope_output_res",
    "gamescope_window_mode", "gamescope_fps_limiter", "gamescope_fsr_sharpness", "gamescope_hdr", "gamescope_force_grab_cursor", "gamescope_flags", "prefix_command", "terminal", "terminal_app", "single_cpu", "limit_cpu_count", "locale", "pulse_latency",
    "sdl_gamecontrollerconfig", "sdl_video_fullscreen", "prelaunch_command", "prelaunch_wait", "postexit_command", "include_processes", "exclude_processes", "killswitch", "disable_runtime", "prefer_system_libs", "use_sniper_runtime", "gpu", "manual_command", "disable_screen_saver", "antimicro_config", "display", "resolution", "reset_desktop", "use_us_layout", "disable_compositor"];
  let extra: Vec<_> = merged.keys().filter_map(Value::as_str).filter(|k| !supported.contains(k)).collect();
  if !extra.is_empty() { notes.push(crate::tr!("Unapplied system options: {options}", options = extra.join(", "))); }
  let mut wine_options = crate::types::WineOptions::default();
  if runner == "wine" { apply_wine_options(&mut wine_options, &options, &data)?; }
  Ok(GameSettings
  {
    game_id: String::new(), provider: None,
    runner: runner.into(), executable: path.to_string_lossy().into_owned(),
    arguments: text(&data, "args"), working_directory: working,
    wine: text(&options, "version"), custom_wine: text(&options, "custom_wine_path"), prefix, arch: text(&data, "arch"), environment: env, notes, tools, execution, wine_options, runtime_directory: String::new(), icon_path: String::new(), banner_path: String::new(), full_icon_card: false, managed_directory: String::new(), source: "lutris".into(), favorite: false, categories: Vec::new(), steam_app_id: String::new(), playtime_seconds: 0,
  })
}

pub fn read_library(database: &Path, config: &Path, context: &TaskContext) -> Result<Vec<LibraryGame>, String>
{
  let rows = sqlite::read_games(database)?;
  let mut games = vec![];
  for row in rows
  {
    if context.is_cancelled() { return Err(crate::tr!("Loading cancelled")); }
    let [name, runner, id, directory, exe, slug, playtime, service, appid] = row;
    let result = settings(config, &runner, &id, &directory, &exe);
    let (mut settings, error) = match result
    {
      Ok(settings) => (settings, None),
      Err(error) => (GameSettings { runner, source: "lutris".into(), ..Default::default() }, Some(error)),
    };
    if settings.runner == "wine"
    {
      settings.wine_options.service = service;
      settings.wine_options.appid = appid;
    }
    settings.playtime_seconds = playtime.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.0).map(|hours| (hours * 3600.0) as u64).unwrap_or(0);
    if !slug.is_empty() && !slug.contains(['/', '\\']) && slug != "." && slug != ".."
      && let Some(data) = database.parent()
    {
        let icon = data.parent().unwrap_or(data).join("icons/hicolor/128x128/apps").join(format!("lutris_{slug}.png"));
        let local_icon = data.join("icons").join(format!("lutris_{slug}.png"));
        settings.icon_path = [icon, local_icon].into_iter().find(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        settings.banner_path = [data.join("banners").join(format!("{slug}.jpg")), data.join("banners").join(format!("{slug}.png"))].into_iter().find(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    }
    games.push(LibraryGame { name, settings, error });
  }
  Ok(games)
}
