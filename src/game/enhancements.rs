use std::path::PathBuf;
use crate::{types::{LaunchSpec, LaunchTools}, util};

fn tool(custom: &str, name: &str) -> Result<PathBuf, String>
{
  util::executable(if custom.trim().is_empty() { name } else { custom })
    .map_err(|error| crate::tr!("Enabled tool {name} is unavailable: {error}", name = name, error = error))
}

fn prepend(spec: &mut LaunchSpec, program: PathBuf, mut arguments: Vec<String>)
{
  arguments.push(spec.executable.to_string_lossy().into_owned());
  arguments.append(&mut spec.arguments);
  spec.executable = program;
  spec.arguments = arguments;
}

fn number(value: &str, label: &str, minimum: u32, maximum: u32) -> Result<String, String>
{
  let value = value.trim().parse::<u32>().map_err(|_| crate::tr!("{label} must be an integer", label = label))?;
  if !(minimum..=maximum).contains(&value) { return Err(crate::tr!("{label} must be between {minimum} and {maximum}", label = label, minimum = minimum, maximum = maximum)); }
  Ok(value.to_string())
}

fn resolution(value: &str, width: &str, height: &str) -> Result<Vec<String>, String>
{
  if value.trim().is_empty() { return Ok(vec![]); }
  let value = value.trim().to_ascii_lowercase();
  let (w, h) = value.split_once('x').ok_or_else(|| crate::tr!("Resolution must use widthxheight, for example 1920x1080"))?;
  Ok(vec![width.into(), number(w, &crate::tr!("Resolution width"), 1, 16384)?, height.into(), number(h, &crate::tr!("Resolution height"), 1, 16384)?])
}

pub fn apply(mut spec: LaunchSpec, options: &LaunchTools) -> Result<LaunchSpec, String>
{
  if options.mangohud && !options.gamescope
  {
    let program = tool(&options.mangohud_program, "mangohud")?;
    spec.environment.insert("MANGOHUD".into(), "1".into());
    spec.environment.insert("MANGOHUD_DLSYM".into(), if options.mangohud_dlsym { "1" } else { "0" }.into());
    prepend(&mut spec, program, vec![]);
  }
  if options.mangohud && !options.mangohud_config.is_empty()
  {
    if options.mangohud_config.contains('\0') { return Err(crate::tr!("MangoHud configuration contains invalid characters")); }
    spec.environment.insert("MANGOHUD_CONFIG".into(), options.mangohud_config.clone());
  }
  // GameMode wraps the game/Wine command, inside Gamescope when enabled.
  if options.gamemode
  {
    let program = tool(&options.gamemode_program, "gamemoderun")?;
    prepend(&mut spec, program, vec![]);
  }
  if options.gamescope
  {
    let program = tool(&options.gamescope_program, "gamescope")?;
    let mut flags = util::arguments(&options.gamescope_flags)?;
    if flags.iter().any(|arg| arg == "--")
    { return Err(crate::tr!("Additional Gamescope arguments cannot contain the -- command separator")); }
    flags.extend(resolution(&options.game_resolution, "-w", "-h")?);
    flags.extend(resolution(&options.output_resolution, "-W", "-H")?);
    match options.window_mode.as_str()
    {
      "" => {},
      "-f" | "-b" => flags.push(options.window_mode.clone()),
      _ => return Err(crate::tr!("Invalid Gamescope window mode")),
    }
    if !options.fps.trim().is_empty()
    {
      flags.extend(["-r".into(), number(&options.fps, &crate::tr!("Frame limit"), 0, 1000)?]);
    }
    if !options.fsr_sharpness.trim().is_empty()
    {
      flags.extend(["-F".into(), "fsr".into(), "--fsr-sharpness".into(), number(&options.fsr_sharpness, &crate::tr!("FSR sharpness"), 0, 20)?]);
    }
    if options.hdr
    {
      flags.push("--hdr-enabled".into());
      spec.environment.insert("DXVK_HDR".into(), "1".into());
    }
    if options.grab_cursor { flags.push("--force-grab-cursor".into()); }
    if options.mangohud
    {
      let app = tool(&options.mangoapp_program, "mangoapp")?;
      // Gamescope spawns mangoapp by name. Prepend its directory only for this child.
      let parent = app.parent().ok_or_else(|| crate::tr!("The mangoapp executable has no parent directory"))?;
      if app.file_name().and_then(|s| s.to_str()) != Some("mangoapp")
      { return Err(crate::tr!("The custom MangoApp executable must be named mangoapp")); }
      let inherited = spec.environment.get("PATH").cloned().or_else(|| std::env::var("PATH").ok()).unwrap_or_default();
      let paths = std::iter::once(parent.to_path_buf()).chain(std::env::split_paths(&inherited));
      spec.environment.insert("PATH".into(), std::env::join_paths(paths).map_err(|e| e.to_string())?.to_string_lossy().into_owned());
      flags.push("--mangoapp".into());
    }
    // Do not inject MangoHud into the compositor. Gamescope owns the MangoApp overlay.
    spec.environment.insert("MANGOHUD".into(), "0".into());
    spec.environment.insert("MANGOHUD_DLSYM".into(), "0".into());
    flags.push("--".into());
    prepend(&mut spec, program, flags);
  }
  Ok(spec)
}
