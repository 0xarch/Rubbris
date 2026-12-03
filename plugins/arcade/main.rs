use std::path::PathBuf;
use rubbris::{plugin_api::{LaunchPlan,ProviderGame},plugin_sdk::{self,text,flag,file,executable,managed},tr};

fn main()
{
  let _catalogs=rubbris::i18n::init().ok();
  if let Err(error)=plugin_sdk::serve(include_str!("manifest.json"),prepare) {eprintln!("{error}");std::process::exit(1);}
}
fn prepare(provider:&ProviderGame)->Result<LaunchPlan,String>
{
  checked(provider,"org.rubbris.arcade")?;
  if !matches!(provider.type_id.as_str(),"org.rubbris.arcade:mame"|"org.rubbris.arcade:machine") {return Err(tr!("Unregistered plugin game type"));}
  let data=&provider.data;let program=executable(text(data,"emulator","")?,"mame")?;
  let rom=file(text(data,"main_file","")?,&tr!("ROM"))?;
  let mut args=vec!["-skip_gameinfo".into()];
  let selected=text(data,"config_directory","")?;
  let root=if selected.is_empty(){None}else{let root=rubbris::util::expand_home(selected)?;plugin_sdk::profile_directory(&root)?;Some(root)};
  if let Some(root)=&root {
    args.extend(["-inipath".into(),root.to_string_lossy().into_owned()]);
    for (option,folder) in [("-cfg_directory","cfg"),("-nvram_directory","nvram"),("-state_directory","states"),("-snapshot_directory","snapshots"),("-diff_directory","diff"),("-input_directory","input")] {let path=root.join(folder);plugin_sdk::profile_directory(&path)?;args.extend([option.into(),path.to_string_lossy().into_owned()]);}
  }
  args.push(if flag(data,"fullscreen",true)? {"-nowindow"} else {"-window"}.into());
  if flag(data,"waitvsync",false)? {args.push("-waitvsync".into());}
  if flag(data,"verbose",false)? {args.extend(["-verbose".into(),"-oslog".into(),"-log".into()]);}
  let video=text(data,"video","opengl")?;
  if !matches!(video,""|"opengl"|"bgfx"|"accel"|"soft") {return Err(tr!("Invalid MAME video backend"));}
  if !video.is_empty() {args.extend(["-video".into(),video.into()]);}
  let key=text(data,"uimodekey","SCRLOCK")?;
  if !key.is_empty() {if !key.chars().all(|c|c.is_ascii_alphanumeric() || matches!(c,'_'|'|')) {return Err(tr!("Invalid MAME menu key"));}args.extend(["-uimodekey".into(),key.into()]);}
  if flag(data,"crt",false)? {
    if video!="opengl" {return Err(tr!("MAME CRT shaders require the OpenGL backend"));}
    let shaders=directory(text(data,"shader_directory","")?)?;args.extend(["-gl_glsl".into(),"-nounevenstretch".into()]);
    for (index,name) in ["Gaussx","Gaussy","CRT-geom-halation"].iter().enumerate() {
      let base=shaders.join(name);if !base.with_extension("vsh").is_file() || !base.with_extension("fsh").is_file() {return Err(tr!("MAME CRT shader files are missing"));}
      args.extend([format!("-glsl_shader_mame{index}"),base.to_string_lossy().into_owned()]);
    }
  }
  let extra=text(data,"rompath","")?;let mut rompaths=vec![rom.parent().ok_or_else(||tr!("ROM has no parent directory"))?.to_string_lossy().into_owned()];
  if !extra.is_empty() {rompaths.push(directory(extra)?.to_string_lossy().into_owned());}
  if rompaths.iter().any(|path|path.contains(';')) {return Err(tr!("MAME ROM paths cannot contain semicolons"));}
  args.extend(["-rompath".into(),rompaths.join(";")]);
  let machine=text(data,"machine","")?;
  if provider.type_id.ends_with(":machine") && machine.is_empty() {return Err(tr!("Select a MAME machine identifier"));}
  if machine.is_empty() {
    let name=rom.file_stem().and_then(|name|name.to_str()).ok_or_else(||tr!("Invalid MAME ROM name"))?;
    if name.starts_with('-') {return Err(tr!("Invalid MAME ROM name"));}args.push(name.into());
  } else {
    if !machine.chars().all(|c|c.is_ascii_alphanumeric() || c=='_') {return Err(tr!("Invalid MAME machine identifier"));}
    args.push(machine.into());
    args.extend(rubbris::util::arguments(text(data,"slots","")?)?);
    let device=text(data,"device","")?;
    if device.is_empty() || !device.chars().all(|c|c.is_ascii_alphanumeric() || c=='_') {return Err(tr!("Select a valid MAME storage device"));}
    args.extend([format!("-{device}"),rom.to_string_lossy().into_owned()]);
  }
  let autoboot=text(data,"autoboot_command","")?;
  if !autoboot.is_empty() {
    let delay=text(data,"autoboot_delay","0")?.parse::<u32>().ok().filter(|n|*n<=120).ok_or_else(||tr!("Autoboot delay must be between 0 and 120 seconds"))?;
    args.extend(["-autoboot_command".into(),format!("{autoboot}\\n"),"-autoboot_delay".into(),delay.to_string()]);
  }
  let extra=rubbris::util::arguments(text(data,"args","")?)?;
  args.extend(extra);Ok(managed(program,args,rom.parent().map(|path|path.to_path_buf())))
}
fn directory(value:&str)->Result<PathBuf,String>
{
  let path=rubbris::util::expand_home(value)?;
  if !path.is_absolute() || !path.is_dir() {return Err(tr!("Select a valid emulator directory"));}Ok(path)
}
fn checked(provider:&ProviderGame,id:&str)->Result<(),String>
{
  if provider.plugin_id!=id || provider.schema!=1 || !provider.data.is_object() {return Err(tr!("Invalid plugin game data"));}Ok(())
}
