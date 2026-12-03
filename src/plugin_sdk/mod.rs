pub mod configuration;
pub use configuration::configuration_plan;
pub mod catalog;
use std::{collections::BTreeMap,io::BufReader,path::{Path,PathBuf}};
use serde_json::{Value,json};
use std::cell::RefCell;
thread_local! {static IO:RefCell<(BufReader<std::io::Stdin>,std::io::Stdout)>=RefCell::new((BufReader::new(std::io::stdin()),std::io::stdout()));}
use crate::{plugin_api::{self,ProviderGame,LaunchPlan,read_frame,write_frame},tr};

pub fn serve(manifest:&str,prepare:fn(&ProviderGame)->Result<LaunchPlan,String>)->Result<(),String>
{
  serve_with_services(manifest,prepare,|_,_|Err(tr!("Unsupported plugin method")))
}

pub fn serve_with_services(manifest:&str,prepare:fn(&ProviderGame)->Result<LaunchPlan,String>,service:fn(&str,Value)->Result<Value,String>)->Result<(),String>
{
  let _catalogs=crate::i18n::init().ok();
  let manifest:plugin_api::Manifest=serde_json::from_str(manifest).map_err(|e|e.to_string())?;
  let mut initialized=false;
  while let Some(request)=IO.with(|io|read_frame(&mut io.borrow_mut().0))? {
    let Some(id)=request.get("id") else {continue;};
    let result:Result<Value,String>=(|| {
      let method=request["method"].as_str().unwrap_or("");
      if method=="plugin.initialize" {
        if request["params"]["protocol_major"].as_u64()!=Some(plugin_api::MAJOR as u64) {return Err(tr!("Unsupported plugin protocol"));}
        initialized=true;return serde_json::to_value(&manifest).map_err(|e|e.to_string());
      }
      if !initialized {return Err(tr!("Initialize the plugin before calling methods"));}
      if method=="games.validate" || method=="launch.prepare" {
        let provider:ProviderGame=serde_json::from_value(if method=="games.validate" {request["params"]["game"]["settings"]["provider"].clone()} else {request["params"]["provider"].clone()}).map_err(|e|e.to_string())?;
        if provider.plugin_id!=manifest.id || provider.schema!=1 || !provider.data.is_object() || !manifest.game_types.iter().any(|kind|kind.id==provider.type_id) {return Err(tr!("Invalid plugin game data"));}
        let plan=prepare(&provider)?;
        if method=="games.validate" {return Ok(json!({"valid":true}));}
        return serde_json::to_value(plan).map_err(|e|e.to_string());
      }
      if manifest.services.iter().any(|name|name==method) {return service(method,request["params"].clone());}
      Err(tr!("Unsupported plugin method"))
    })();
    let response=match result {Ok(result)=>json!({"jsonrpc":"2.0","id":id,"result":result}),Err(message)=>json!({"jsonrpc":"2.0","id":id,"error":{"code":-32000,"message":message}})};
    IO.with(|io|write_frame(&mut io.borrow_mut().1,&response))?;
  }
  Ok(())
}

pub fn text<'a>(data:&'a Value,key:&str,default:&'a str)->Result<&'a str,String>
{
  match data.get(key) {None|Some(Value::Null)=>Ok(default),Some(Value::String(value))=>Ok(value),_=>Err(tr!("Invalid emulator option: {key}",key=key))}
}
pub fn flag(data:&Value,key:&str,default:bool)->Result<bool,String>
{
  match data.get(key) {None|Some(Value::Null)=>Ok(default),Some(Value::Bool(value))=>Ok(*value),_=>Err(tr!("Invalid emulator option: {key}",key=key))}
}
pub fn file(value:&str,label:&str)->Result<PathBuf,String>
{
  let path=crate::util::expand_home(value)?;
  if !path.is_absolute() || !path.is_file() {return Err(tr!("Select a valid {label} file",label=label));}Ok(path)
}
pub fn executable(value:&str,default:&str)->Result<PathBuf,String> {crate::util::executable(if value.is_empty() {default} else {value})}
pub fn managed(executable:PathBuf,arguments:Vec<String>,working_directory:Option<PathBuf>)->LaunchPlan
{
  LaunchPlan {executable:executable.to_string_lossy().into_owned(),arguments,working_directory:working_directory.map(|p|p.to_string_lossy().into_owned()),environment:BTreeMap::new(),mode:"managed".into(),can_stop:true,tracking_available:true}
}

pub fn wine(program:&str,arguments:Vec<String>,data:&Value)->Result<LaunchPlan,String>
{
  let program=file(program,"Windows executable")?;
  let settings=crate::types::GameSettings {wine:text(data,"wine","wine")?.into(),prefix:text(data,"prefix","")?.into(),arch:"win64".into(),wine_options:crate::types::WineOptions {mode:text(data,"wine_mode","wine")?.into(),umu_program:text(data,"umu_program","")?.into(),proton_path:text(data,"proton_path","")?.into(),game_id:text(data,"game_id","")?.into(),store:text(data,"store","")?.into(),allow_prefix_conversion:flag(data,"allow_prefix_conversion",false)?,..Default::default()},..Default::default()};
  let mut environment=BTreeMap::new();let executable=crate::util::wine::prepare(&settings,&mut environment)?;
  let mut args=vec![program.to_string_lossy().into_owned()];args.extend(arguments);
  let mut plan=managed(executable,args,program.parent().map(Path::to_path_buf));plan.environment=environment;Ok(plan)
}

pub fn dependency(plugin:&str,method:&str,params:Value)->Result<Value,String>
{
  host_call("host.plugins.call",json!({"plugin_id":plugin,"method":method,"params":params}))
}

pub fn host_call(method:&str,params:Value)->Result<Value,String>
{
  let id="sdk-host-call";
  IO.with(|io|write_frame(&mut io.borrow_mut().1,&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})))?;
  let response=IO.with(|io|read_frame(&mut io.borrow_mut().0))?.ok_or_else(||tr!("Plugin connection closed"))?;
  if response["id"]==id {
    if let Some(error)=response.get("error") {return Err(error["message"].as_str().unwrap_or("Host callback error").into());}
    return response.get("result").cloned().ok_or_else(||tr!("Missing RPC result"));
  }
  if response["method"]=="tasks.cancel" {return Err(tr!("Task cancelled"));}
  Err(tr!("Unexpected RPC response ID"))
}

// Emulator profiles are explicit owned paths; never traverse existing symlinks.
pub fn profile_directory(path:&Path)->Result<(),String>
{
  if !path.is_absolute() {return Err(tr!("Configuration directory must be an absolute path"));}
  let mut current=PathBuf::new();
  for component in path.components() {
    match component {std::path::Component::RootDir|std::path::Component::Normal(_)=>current.push(component.as_os_str()),_=>return Err(tr!("Invalid emulator data path"))}
    match std::fs::symlink_metadata(&current) {
      Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir()=>return Err(tr!("Emulator data path contains a symlink or non-directory")),
      Ok(_)=>{},
      Err(error) if error.kind()==std::io::ErrorKind::NotFound=>std::fs::create_dir(&current).map_err(|e|e.to_string())?,
      Err(error)=>return Err(error.to_string()),
    }
  }
  Ok(())
}

pub fn write_profile(path:&Path,bytes:&[u8])->Result<(),String>
{
  use std::io::Write;
  let parent=path.parent().ok_or_else(||tr!("Invalid emulator data path"))?;profile_directory(parent)?;
  if std::fs::symlink_metadata(path).is_ok_and(|metadata|!metadata.is_file() || metadata.file_type().is_symlink()) {return Err(tr!("Emulator data path contains a symlink or non-directory"));}
  let mut temporary=tempfile::NamedTempFile::new_in(parent).map_err(|e|e.to_string())?;
  temporary.write_all(bytes).map_err(|e|e.to_string())?;temporary.as_file().sync_all().map_err(|e|e.to_string())?;
  temporary.persist(path).map_err(|e|e.to_string())?;Ok(())
}
