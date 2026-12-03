use std::path::PathBuf;
use rubbris::{plugin_api::{LaunchPlan,ProviderGame},plugin_sdk::{self,text,flag,file,executable,managed},tr};

fn main()
{
  let _catalogs=rubbris::i18n::init().ok();
  if let Err(error)=plugin_sdk::serve(include_str!("manifest.json"),prepare) {eprintln!("{error}");std::process::exit(1);}
}
fn prepare(provider:&ProviderGame)->Result<LaunchPlan,String>
{
  checked(provider,"org.rubbris.mednafen")?;
  let machine=provider.type_id.strip_prefix("org.rubbris.mednafen:").ok_or_else(||tr!("Unregistered plugin game type"))?;
  if !matches!(machine,"gb"|"gba"|"gg"|"md"|"lynx"|"sms"|"ngp"|"nes"|"pce_fast"|"pcfx"|"psx"|"ss"|"snes"|"wswan"|"vb") {return Err(tr!("Unregistered plugin game type"));}
  let data=&provider.data;let rom=file(text(data,"main_file","")?,&tr!("ROM"))?;
  let program=executable(text(data,"emulator","")?,"mednafen")?;

  let mut args=vec!["-force_module".into(),machine.into(),"-fs".into(),if flag(data,"fullscreen",false)? {"1"} else {"0"}.into()];
  let stretch=text(data,"stretch","aspect_int")?;
  if !matches!(stretch,"0"|"full"|"aspect"|"aspect_int"|"aspect_mult2") {return Err(tr!("Invalid aspect ratio mode"));}
  let scaler=text(data,"scaler","nn4x")?;
  if !matches!(scaler,"none"|"hq2x"|"hq3x"|"hq4x"|"scale2x"|"scale3x"|"scale4x"|"2xsai"|"super2xsai"|"supereagle"|"nn2x"|"nn3x"|"nn4x"|"nny2x"|"nny3x"|"nny4x") {return Err(tr!("Invalid Mednafen video scaler"));}
  args.extend([format!("-{machine}.stretch"),stretch.into(),format!("-{machine}.special"),scaler.into(),format!("-{machine}.videoip"),"1".into(),"-sound.device".into(),text(data,"sound_device","default")?.into()]);
  let resolution=text(data,"resolution","")?;
  if !resolution.is_empty() {
    let (width,height)=resolution.split_once('x').ok_or_else(||tr!("Resolution must use WIDTHxHEIGHT"))?;
    for (key,value) in [("xres",width),("yres",height)] {let value=value.parse::<u32>().ok().filter(|n|*n>0 && *n<=16384).ok_or_else(||tr!("Resolution must use WIDTHxHEIGHT"))?;args.extend([format!("-{machine}.{key}"),value.to_string()]);}
  }
  for key in ["config_file","controller_config"] {let config=text(data,key,"")?;if !config.is_empty() {args.extend(["-loadconfig".into(),file(config,&tr!("Mednafen configuration"))?.to_string_lossy().into_owned()]);}}
  let bios=text(data,"bios_directory","")?;if !bios.is_empty() {args.extend(["-filesys.path_firmware".into(),directory(bios)?.to_string_lossy().into_owned()]);}
  args.push(rom.to_string_lossy().into_owned());let mut plan=managed(program,args,rom.parent().map(|path|path.to_path_buf()));
  let selected=text(data,"config_directory","")?;
  if !selected.is_empty() {let root=rubbris::util::expand_home(selected)?;plugin_sdk::profile_directory(&root)?;plan.environment.insert("MEDNAFEN_HOME".into(),root.to_string_lossy().into_owned());}
  Ok(plan)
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
