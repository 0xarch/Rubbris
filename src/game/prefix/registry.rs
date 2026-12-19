use std::{fs, io::Write, path::{Path, PathBuf}};
use crate::{context::TaskContext, process, types::{LaunchSpec, WineOptions}};
use super::Environment;

// Only reject a driver when this is a recognizable Wine layout. Wrappers
// and distribution-specific layouts can still supply it at runtime.
fn supports_wayland(program: &Path) -> bool
{
  let Some(root) = program.parent().and_then(Path::parent) else { return true; };
  let mut known = false;
  for lib in ["lib", "lib64"]
  {
    for arch in ["x86_64-windows", "i386-windows"]
    {
      let dir = root.join(lib).join("wine").join(arch);
      if dir.join("winewayland.drv").is_file() { return true; }
      known |= dir.join("ntdll.dll").is_file();
    }
  }
  !known
}

// Generate an ASCII REGEDIT4 file from a fixed set of values. Use Wine's
// registry service so a running wineserver cannot overwrite edits to user.reg.
pub(super) fn changes(options: &WineOptions, umu: bool, environment: &Environment, context: &TaskContext) -> Result<String, String>
{
  let get = |key: &str| options.registry.get(key).map(String::as_str).unwrap_or_default();
  let mut edits = String::new();
  let mut set = |section: &str, key: &str, value: &str| {
    edits.push_str(&format!("\r\n[HKEY_CURRENT_USER\\{section}]\r\n\"{key}\"={value}\r\n"));
  };
  let graphics = if umu { "" } else if options.wayland { "wayland" } else { get("Graphics") };
  let graphics = if graphics == "wayland" && environment.get("WINE").is_some_and(|path| !supports_wayland(Path::new(path)))
  {
    context.log(crate::tr!("The selected Wine build has no Wayland driver. Keeping the existing graphics driver.\n"));
    ""
  }
  else { graphics };
  for (section, key, value, choices) in [
    (r"Software\Wine\Drivers", "Graphics", graphics, &["x11", "wayland"][..]),
    (r"Software\Wine\Drivers", "Audio", get("Audio"), &["pulse", "alsa", "oss"][..]),
    (r"Software\Wine\DirectInput", "MouseWarpOverride", get("MouseWarpOverride"), &["enable", "disable", "force"][..]),
  ]
  {
    if value.is_empty() { continue; }
    if value == "auto" { set(section, key, "-"); }
    else if choices.contains(&value) { set(section, key, &format!("\"{value}\"")); }
    else { return Err(crate::tr!("Invalid Wine registry setting: {key}", key = key)); }
  }

  if !umu
  {
    match get("Desktop")
    {
      "true" => {
        let size = get("WineDesktop");
        let size = if size.is_empty() || size == "auto" { "1024x768" } else { size };
        let valid = |value: &str| value.parse::<u16>().is_ok_and(|number| number > 0);
        if !size.split_once('x').is_some_and(|(width, height)| valid(width) && valid(height))
        { return Err(crate::tr!("Wine virtual desktop size must use WIDTHxHEIGHT")); }
        set(r"Software\Wine\Explorer", "Desktop", "\"WineDesktop\"");
        set(r"Software\Wine\Explorer\Desktops", "WineDesktop", &format!("\"{size}\""));
      }
      "false" => set(r"Software\Wine\Explorer", "Desktop", "-"),
      _ => {},
    }
  }
  let crash = get("ShowCrashDialog");
  if matches!(crash, "true" | "false")
  {
    set(r"Software\Wine\WineDbg", "ShowCrashDialog", if crash == "true" { "dword:00000001" } else { "dword:00000000" });
  }
  if matches!(get("Dpi"), "true" | "false")
  {
    let dpi = match (get("Dpi"), get("ExplicitDpi"))
    {
      ("false", _) | (_, "auto" | "") => 96,
      (_, value) => value.parse::<u16>().ok().filter(|dpi| *dpi != 0)
        .ok_or_else(|| crate::tr!("Wine DPI must be a positive integer"))?,
    };
    for key in [r"Software\Wine\Fonts", r"Control Panel\Desktop"] { set(key, "LogPixels", &format!("dword:{dpi:08x}")); }
  }
  if get("autoconf_joypad") == "true" && let Ok(inputs) = fs::read_dir("/sys/class/input")
  {
    for input in inputs.flatten().filter(|entry| entry.file_name().as_encoded_bytes().starts_with(b"js"))
    {
      let Ok(name) = fs::read_to_string(input.path().join("device/name")) else { continue; };
      let name = name.trim();
      if name.contains("HARPOON RGB") && name.bytes().all(|b| b.is_ascii_graphic() || b == b' ') && !name.contains(['"', '\\'])
      {
        for suffix in ["js", "event"]
        { set(r"Software\Wine\DirectInput\Joysticks", &format!("{name} ({suffix})"), "\"disabled\""); }
      }
    }
  }
  Ok(edits)
}

pub(super) fn apply(drive: &Path, edits: &str, executable: PathBuf, mut environment: Environment, umu: bool, context: &TaskContext) -> Result<(), String>
{
  // A file on C: is also visible inside UMU's runtime container.
  let mut file = tempfile::Builder::new().prefix("rubbris-").suffix(".reg").tempfile_in(drive).map_err(|e| e.to_string())?;
  write!(file, "REGEDIT4\r\n{edits}").map_err(|e| e.to_string())?;
  let name = file.path().file_name().unwrap().to_string_lossy();
  let arguments = vec!["reg.exe".into(), "import".into(), format!("C:\\{name}")];
  if umu { environment.insert("PROTON_VERB".into(), "runinprefix".into()); }
  context.log(crate::tr!("Applying Wine registry settings…\n"));
  process::run_helper(LaunchSpec { executable, arguments, environment, ..Default::default() }, context)
}
