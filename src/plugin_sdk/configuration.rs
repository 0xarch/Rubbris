//! Convert a validated game launch plan into its emulator configuration session.
use crate::{plugin_api::LaunchPlan,tr};

fn options(arguments:&[String],names:&[&str])->Vec<String>
{
  let mut kept=vec![];let mut index=0;
  while index<arguments.len() {
    if names.contains(&arguments[index].as_str()) && let Some(value)=arguments.get(index+1) {
      kept.extend([arguments[index].clone(),value.clone()]);index+=2;
    } else {index+=1;}
  }
  kept
}

/// Retain only configuration/profile options; never retain a game boot argument.
/// The caller supplies a plan prepared by the provider, so scoped paths and
/// generated configurations remain identical to the game's actual session.
pub fn configuration_plan(type_id:&str,plan:&LaunchPlan)->Result<LaunchPlan,String>
{
  let (plugin,kind)=type_id.split_once(':').ok_or_else(||tr!("Unregistered plugin game type"))?;
  let mut result=plan.clone();
  result.arguments=match (plugin,kind) {
    ("org.rubbris.nintendo","dolphin")=>options(&plan.arguments,&["-u"]),
    ("org.rubbris.nintendo","cemu")=>options(&plan.arguments,&["-m"]),
    ("org.rubbris.nintendo","ryujinx")=>options(&plan.arguments,&["--root-data-dir"]),
    ("org.rubbris.nintendo","azahar"|"snes9x"|"yuzu")=>vec![],
    ("org.rubbris.sony","duckstation"|"pcsx2"|"rpcs3"|"shadps4"|"vita3k")=>vec![],
    ("org.rubbris.retroarch","libretro")=>options(&plan.arguments,&["--config","--appendconfig"]),
    ("org.rubbris.atari",kind) if kind.starts_with("libretro_")=>options(&plan.arguments,&["--config","--appendconfig"]),
    ("org.rubbris.atari","hatari")=>vec![],
    ("org.rubbris.commodore","vice")=>vec![],
    ("org.rubbris.arcade","mame"|"machine")=>vec![],
    ("org.rubbris.sega","redream")=>vec![],
    ("org.rubbris.xbox","xemu")=>vec![],
    // These engines configure through in-game menus, configuration files or
    // a separate upstream frontend; a bare invocation is not a settings UI.
    ("org.rubbris.nintendo","mupen64plus")|
    ("org.rubbris.atari","atari800")|
    ("org.rubbris.mednafen",_)|
    ("org.rubbris.intellivision",_)|
    ("org.rubbris.odyssey",_)|
    ("org.rubbris.msx",_)|
    ("org.rubbris.commodore","fsuae")|
    ("org.rubbris.sega","osmose"|"reicast")|
    ("org.rubbris.pico8",_)|
    ("org.rubbris.xbox","xenia")=>return Err(tr!("This emulator uses in-game menus or configuration files; configure it while the game is running")),
    _=>return Err(tr!("This plugin does not provide an emulator configuration window")),
  };
  Ok(result)
}
