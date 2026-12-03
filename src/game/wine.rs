use std::path::Path;
use crate::{types::GameSettings,util};
pub use crate::util::wine::prepare;

pub fn utility(settings: GameSettings, tool: String) -> crate::task::TaskHandle
{
  crate::task::spawn(move |context| {
    if !["winecfg", "regedit", "wineconsole", "control", "taskmgr", "winetricks"].contains(&tool.as_str())
    { return Err(crate::tr!("Unknown Wine tool")); }
    let mut environment = settings.environment.clone();
    let wine = prepare(&settings, &mut environment)?;
    let (executable, arguments) = if tool == "winetricks"
    {
      if settings.wine_options.mode == "umu" { return Err(crate::tr!("Winetricks with UMU requires a supported external entry point and cannot be launched automatically")); }
      (util::executable("winetricks")?, vec![])
    }
    else if settings.wine_options.mode == "umu" { (wine, vec![tool]) }
    else
    {
      let sibling = wine.parent().unwrap_or(Path::new("/")).join(&tool);
      if sibling.is_file() && tool != "control" && tool != "taskmgr" { (util::executable(&sibling.to_string_lossy())?, vec![]) }
      else { (wine, vec![tool]) }
    };
    crate::process::run(crate::types::LaunchSpec { executable, arguments, working_directory: None, environment, ..Default::default() }, context)
  })
}
