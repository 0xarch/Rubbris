use std::path::{Path,PathBuf};
use serde_json::Value;
use rubbris::{plugin_api::{LaunchPlan,ProviderGame},plugin_sdk::{self,text,flag,file,executable,managed},tr};

fn main()
{
  let _catalogs=rubbris::i18n::init().ok();
  if let Err(error)=plugin_sdk::serve_with_services(include_str!("manifest.json"),prepare,service) {eprintln!("{error}");std::process::exit(1);}
}
fn prepare(provider:&ProviderGame)->Result<LaunchPlan,String>
{
  checked(provider,"org.rubbris.retroarch")?;
  if provider.type_id!="org.rubbris.retroarch:libretro" {return Err(tr!("Unregistered plugin game type"));}
  launch(&provider.data)
}
fn service(method:&str,params:Value)->Result<Value,String>
{
  if method!="services.libretro.prepare" {return Err(tr!("Unsupported plugin method"));}
  serde_json::to_value(launch(params.get("data").unwrap_or(&params))?).map_err(|e|e.to_string())
}
fn quote(path:&Path)->Result<String,String>
{
  let value=path.to_str().ok_or_else(||tr!("Emulator path contains invalid text"))?;
  if value.contains(['\n','\r','\0']) {return Err(tr!("Emulator path contains invalid text"));}
  Ok(format!("\"{}\"",value.replace('\\',"\\\\").replace('"',"\\\"")))
}
fn launch(data:&Value)->Result<LaunchPlan,String>
{
  let content=text(data,"main_file",text(data,"content","")?)?;
  let rom=file(content,&tr!("ROM"))?;
  let program=executable(text(data,"emulator","")?,"retroarch")?;
  let core=text(data,"core","")?;
  if core.is_empty() {return Err(tr!("Select a Libretro core"));}
  let core=if Path::new(core).is_absolute() || core.starts_with('~') {file(core,&tr!("Libretro core"))?} else {
    if !core.chars().all(|c|c.is_ascii_alphanumeric() || matches!(c,'_'|'-')) {return Err(tr!("Invalid Libretro core identifier"));}
    let filename=format!("{core}_libretro.so");
    let custom=text(data,"core_directory","")?;
    let candidates=if !custom.is_empty() {vec![directory(custom)?.join(&filename)]} else {
      let mut dirs=vec![PathBuf::from("/usr/lib/libretro"),PathBuf::from("/usr/lib64/libretro"),PathBuf::from("/usr/lib/x86_64-linux-gnu/libretro")];
      if let Some(home)=std::env::var_os("HOME") {dirs.push(PathBuf::from(home).join(".local/lib/libretro"));}
      dirs.into_iter().map(|dir|dir.join(&filename)).collect()
    };
    candidates.into_iter().find(|path|path.is_file()).ok_or_else(||tr!("Libretro core was not found; choose its library or core directory"))?
  };
  let config=text(data,"config_file","")?;
  let selected=text(data,"config_directory","")?;
  let system=text(data,"system_directory","")?;
  let mut args=vec![];
  if !config.is_empty() {args.extend(["--config".into(),file(config,&tr!("RetroArch configuration"))?.to_string_lossy().into_owned()]);}
  if !selected.is_empty() || !system.is_empty() {
    // A small append-only override preserves the emulator's normal config,
    // controllers and assets; output directories change only on explicit choice.
    let base=std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|path|path.is_absolute()).or_else(||std::env::var_os("HOME").map(|home|PathBuf::from(home).join(".cache"))).ok_or_else(||tr!("Missing HOME"))?.join("rubbris/retroarch-overrides");
    plugin_sdk::profile_directory(&base)?;
    let mut contents=String::new();
    if !selected.is_empty() {
      let root=rubbris::util::expand_home(selected)?;plugin_sdk::profile_directory(&root)?;
      for (option,folder) in [("savefile_directory","saves"),("savestate_directory","states"),("screenshot_directory","screenshots")] {let path=root.join(folder);plugin_sdk::profile_directory(&path)?;contents.push_str(&format!("{option} = {}\n",quote(&path)?));}
    }
    if !system.is_empty() {contents.push_str(&format!("system_directory = {}\n",quote(&directory(system)?)?));}
    use sha2::{Digest,Sha256};let path=base.join(format!("{:x}.cfg",Sha256::digest(contents.as_bytes())));plugin_sdk::write_profile(&path,contents.as_bytes())?;
    args.extend(["--appendconfig".into(),path.to_string_lossy().into_owned()]);
  }
  args.extend(["--libretro".into(),core.to_string_lossy().into_owned()]);
  if flag(data,"fullscreen",true)? {args.push("--fullscreen".into());}
  if flag(data,"verbose",false)? {args.push("--verbose".into());}
  args.push(rom.to_string_lossy().into_owned());Ok(managed(program,args,rom.parent().map(Path::to_path_buf)))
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
