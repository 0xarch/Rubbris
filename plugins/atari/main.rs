use std::{collections::BTreeMap, io::BufReader, path::{Path,PathBuf}};
use serde_json::{json,Value};
use rubbris::{plugin_api::{self,LaunchPlan,ProviderGame,read_frame,write_frame},tr};

fn main()
{
  let _catalogs=rubbris::i18n::init().ok();
  if let Err(error)=serve() {eprintln!("Atari plugin: {error}");std::process::exit(1);}
}

fn serve()->Result<(),String>
{
  let mut input=BufReader::new(std::io::stdin());let mut output=std::io::stdout();let mut initialized=false;
  while let Some(request)=read_frame(&mut input)? {
    let Some(id)=request.get("id") else {continue;};
    let result:Result<Value,String>=(|| match request["method"].as_str().unwrap_or("") {
      "plugin.initialize"=> {
        if request["params"]["protocol_major"].as_u64()!=Some(plugin_api::MAJOR as u64) {return Err(tr!("Unsupported plugin protocol"));}
        initialized=true;serde_json::from_str(include_str!("manifest.json")).map_err(|e|e.to_string())
      },
      _ if !initialized=>Err(tr!("Initialize the plugin before calling methods")),
      "games.validate"=> {
        let provider:ProviderGame=serde_json::from_value(request["params"]["game"]["settings"]["provider"].clone()).map_err(|e|e.to_string())?;
        prepare(&provider)?;Ok(json!({"valid":true}))
      },
      "launch.prepare"=> {
        let provider:ProviderGame=serde_json::from_value(request["params"]["provider"].clone()).map_err(|e|e.to_string())?;
        serde_json::to_value(prepare(&provider)?).map_err(|e|e.to_string())
      },
      _=>Err(tr!("Unsupported plugin method")),
    })();
    let response=match result {Ok(result)=>json!({"jsonrpc":"2.0","id":id,"result":result}),Err(message)=>json!({"jsonrpc":"2.0","id":id,"error":{"code":-32000,"message":message}})};
    write_frame(&mut output,&response)?;
  }
  Ok(())
}

fn text<'a>(data:&'a Value,key:&str,default:&'a str)->Result<&'a str,String>
{
  match data.get(key) {None|Some(Value::Null)=>Ok(default),Some(Value::String(value))=>Ok(value),_=>Err(tr!("Invalid Atari option: {key}",key=key))}
}
fn flag(data:&Value,key:&str,default:bool)->Result<bool,String>
{
  match data.get(key) {None|Some(Value::Null)=>Ok(default),Some(Value::Bool(value))=>Ok(*value),_=>Err(tr!("Invalid Atari option: {key}",key=key))}
}
fn file(value:&str,label:&str)->Result<PathBuf,String>
{
  let path=rubbris::util::expand_home(value)?;
  if !path.is_absolute() || !path.is_file() {return Err(tr!("Select a valid {label} file",label=label));}
  Ok(path)
}
fn argument(arguments:&mut Vec<String>,option:&str,path:&Path)
{
  arguments.push(option.into());arguments.push(path.to_string_lossy().into_owned());
}

fn prepare(provider:&ProviderGame)->Result<LaunchPlan,String>
{
  if provider.plugin_id!="org.rubbris.atari" || provider.schema!=1 || !provider.data.is_object() {return Err(tr!("Invalid plugin game data"));}
  let data=&provider.data;
  if let Some(kind)=provider.type_id.strip_prefix("org.rubbris.atari:libretro_") {
    let core=match kind {"2600"=>"stella","7800"=>"prosystem","lynx"=>"handy","jaguar"=>"virtualjaguar",_=>return Err(tr!("Unregistered plugin game type"))};
    let mut params=data.clone();params["content"]=text(data,"rom","")?.into();
    if params.get("core").and_then(Value::as_str).is_none_or(|value|value.is_empty()) {params["core"]=core.into();}
    return serde_json::from_value(rubbris::plugin_sdk::dependency("org.rubbris.retroarch","services.libretro.prepare",params)?).map_err(|e|e.to_string());
  }
  let emulator=match provider.type_id.as_str() {"org.rubbris.atari:atari800"=>"atari800","org.rubbris.atari:hatari"=>"hatari",_=>return Err(tr!("Unregistered plugin game type"))};
  let custom=text(data,"emulator","")?;
  let executable=rubbris::util::executable(if custom.is_empty() {emulator} else {custom})?;
  let mut args=vec![];
  let fullscreen=flag(data,"fullscreen",false)?;
  let media=if emulator=="atari800" {
    args.push(if fullscreen {"-fullscreen"} else {"-windowed"}.into());
    let resolution=text(data,"resolution","desktop")?;
    if !resolution.is_empty() && resolution!="desktop" {
      let (w,h)=resolution.split_once('x').ok_or_else(||tr!("Resolution must be desktop or WIDTHxHEIGHT"))?;
      let dimension=|value:&str|value.parse::<u32>().ok().filter(|n|*n>0 && *n<=16384);
      let (w,h)=(dimension(w).ok_or_else(||tr!("Resolution must be desktop or WIDTHxHEIGHT"))?,dimension(h).ok_or_else(||tr!("Resolution must be desktop or WIDTHxHEIGHT"))?);
      args.extend(["-fs-width".into(),w.to_string(),"-fs-height".into(),h.to_string()]);
    }
    let machine=text(data,"machine","atari")?;
    if !matches!(machine,"atari"|"xl"|"320xe"|"rambo"|"5200") {return Err(tr!("Invalid Atari machine"));}
    args.push(format!("-{machine}"));
    let directory=text(data,"bios_path","")?;
    let mut bios=BTreeMap::<String,PathBuf>::new();
    if !directory.is_empty() {
      let directory=rubbris::util::expand_home(directory)?;
      if !directory.is_absolute() || !directory.is_dir() {return Err(tr!("Select a valid BIOS directory"));}
      let mut entries=std::fs::read_dir(directory).map_err(|e|e.to_string())?.take(1025).collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
      if entries.len()>1024 {return Err(tr!("BIOS directory contains too many files"));}entries.sort_by_key(|entry|entry.file_name());
      for entry in entries {
        let path=entry.path();if !path.is_file() || !path.metadata().is_ok_and(|m|m.len()<=1024*1024) {continue;}
        let bytes=std::fs::read(&path).map_err(|e|e.to_string())?;
        let digest=gtk::glib::compute_checksum_for_data(gtk::glib::ChecksumType::Md5,&bytes).ok_or_else(||tr!("Could not calculate BIOS checksum"))?;
        for (key,expected) in [("xlxe_rom","06daac977823773a3eea3422fd26a703"),("basic_rom","0bac0c6a50104045d902df4503a4c30b"),("osb_rom","a3e8d617c95d08031fe1b20d541434b2")] {
          if digest==expected {bios.entry(key.into()).or_insert_with(||path.clone());}
        }
      }
    }
    for key in ["xlxe_rom","basic_rom","osa_rom","osb_rom","5200_rom"] {
      let value=text(data,key,"")?;if !value.is_empty() {bios.insert(key.into(),file(value,key)?);}
    }
    let required=match machine {"atari"=>["osa_rom","osb_rom"].as_slice(),"5200"=>["5200_rom"].as_slice(),_=>["xlxe_rom"].as_slice()};
    if !required.iter().any(|key|bios.contains_key(*key)) {return Err(tr!("No matching OS BIOS found for the selected Atari machine"));}
    for (key,path) in bios {argument(&mut args,&format!("-{key}"),&path);}
    let rom=file(text(data,"rom","")?,"ROM")?;args.push(rom.to_string_lossy().into_owned());rom
  } else {
    args.push(if fullscreen {"--fullscreen"} else {"--window"}.into());
    args.extend(["--zoom".into(),if flag(data,"zoom",true)? {"2"} else {"1"}.into()]);
    for (key,option) in [("borders","--borders"),("status","--statusbar")] {args.extend([option.into(),flag(data,key,false)?.to_string()]);}
    for (key,default) in [("joy0","none"),("joy1","real")] {
      let value=text(data,key,default)?;if !matches!(value,"none"|"keys"|"real") {return Err(tr!("Invalid joystick mode"));}
      args.extend([format!("--{key}"),value.into()]);
    }
    argument(&mut args,"--tos",&file(text(data,"bios_file","")?,"TOS BIOS")?);
    let disk=file(text(data,"disk_a","")?,"Floppy Disk A")?;argument(&mut args,"--disk-a",&disk);
    let second=text(data,"disk_b","")?;if !second.is_empty() {argument(&mut args,"--disk-b",&file(second,"Floppy Disk B")?);}disk
  };
  Ok(LaunchPlan {executable:executable.to_string_lossy().into_owned(),arguments:args,working_directory:media.parent().map(|p|p.to_string_lossy().into_owned()),environment:BTreeMap::new(),mode:"managed".into(),can_stop:true,tracking_available:true})
}
