use std::{fs, path::{Path, PathBuf}, os::unix::fs::{OpenOptionsExt,MetadataExt}, io::Write};
use rubbris::{plugin_api::{LaunchPlan,ProviderGame}, plugin_sdk::{text,flag,file,executable,managed}, tr};

fn main()
{
  if let Err(error)=rubbris::plugin_sdk::serve(include_str!("manifest.json"),prepare) { eprintln!("{error}");std::process::exit(1); }
}

fn directory(value:&str)->Result<PathBuf,String>
{
  let path=rubbris::util::expand_home(value)?;
  if !path.is_absolute() || !path.is_dir() { return Err(tr!("Select a valid emulator data directory")); }
  Ok(path)
}

fn safe_subdirectory(root:&Path,relative:&str)->Result<(),String>
{
  let mut path=root.to_path_buf();
  for part in relative.split('/') {
    path.push(part);
    match fs::symlink_metadata(&path) {Ok(m) if m.file_type().is_symlink() || !m.is_dir()=>return Err(tr!("Emulator keys directory is unsafe")),Ok(_)=>{},Err(e) if e.kind()==std::io::ErrorKind::NotFound=>fs::create_dir(&path).map_err(|e|e.to_string())?,Err(e)=>return Err(e.to_string())}
  }
  Ok(())
}

fn write_private(path:&Path,bytes:&[u8])->Result<(),String>
{
  // Never follow a preexisting destination symlink, including inside a profile.
  let mut output=fs::OpenOptions::new().write(true).create(true).truncate(false).mode(0o600).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path).map_err(|e|e.to_string())?;
  let metadata=output.metadata().map_err(|e|e.to_string())?;
  if !metadata.is_file() || metadata.nlink()!=1 {return Err(tr!("Emulator configuration destination is not a regular file"));}
  output.set_len(0).map_err(|e|e.to_string())?;
  output.write_all(bytes).map_err(|e|e.to_string())
}

fn snes_config(path:&Path,options:&[(&str,String)])->Result<(),String>
{
  use std::io::Read;
  let mut xml=match fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path) {
    Ok(mut input)=>{
      let metadata=input.metadata().map_err(|e|e.to_string())?;
      if !metadata.is_file() || metadata.len()>1024*1024 {return Err(tr!("Invalid SNES configuration file"));}
      let mut value=String::new();input.read_to_string(&mut value).map_err(|e|e.to_string())?;value
    },
    Err(error) if error.kind()==std::io::ErrorKind::NotFound=>"<?xml version=\"1.0\"?>\n<snes9x><preferences></preferences></snes9x>\n".into(),
    Err(error)=>return Err(error.to_string()),
  };
  for (name,value) in options {
    let mut cursor=0;let mut found=false;
    while let Some(start)=xml[cursor..].find("<option") {
      let start=cursor+start;let end=xml[start..].find('>').map(|n|start+n).ok_or_else(||tr!("Invalid SNES configuration file"))?;
      let tag=&xml[start..=end];
      if [format!("name=\"{name}\""),format!("name='{name}'")].iter().any(|key|tag.contains(key)) {
        let value_start=tag.find("value=\"").map(|i|(i+7,'\"')).or_else(||tag.find("value='").map(|i|(i+7,'\''))).ok_or_else(||tr!("Invalid SNES configuration file"))?;
        let first=start+value_start.0;let last=xml[first..=end].find(value_start.1).map(|i|first+i).ok_or_else(||tr!("Invalid SNES configuration file"))?;
        xml.replace_range(first..last,value);found=true;break;
      }
      cursor=end+1;
    }
    if !found {
      let end=xml.find("</preferences>").ok_or_else(||tr!("Invalid SNES configuration file"))?;
      xml.insert_str(end,&format!("<option name=\"{name}\" value=\"{value}\"/>"));
    }
  }
  write_private(path,xml.as_bytes())
}

fn prepare(game:&ProviderGame)->Result<LaunchPlan,String>
{
  if game.plugin_id!="org.rubbris.nintendo" || game.schema!=1 || !game.data.is_object() { return Err(tr!("Invalid plugin game data")); }
  let runner=game.type_id.strip_prefix("org.rubbris.nintendo:").filter(|v|matches!(*v,"azahar"|"cemu"|"dolphin"|"mupen64plus"|"snes9x"|"ryujinx"|"yuzu")).ok_or_else(||tr!("Unregistered plugin game type"))?;
  let data=&game.data;
  let default=match runner {"dolphin"=>"dolphin-emu","snes9x"=>"snes9x-gtk","ryujinx"=>"Ryujinx",other=>other};
  let program=executable(text(data,"emulator","")?,default)?;
  let media=if runner=="cemu" {
    let dir=text(data,"main_file","")?;
    if dir.is_empty() { file(text(data,"wua_rom","")?,&tr!("Compressed ROM"))? } else { directory(dir)? }
  } else { file(text(data,"main_file","")?,&tr!("ROM"))? };
  let mut args=Vec::<String>::new();
  let mut profile=None;
  let mut isolated_home=None;
  match runner {
    "azahar"=>{ if flag(data,"fullscreen",true)? {args.push("-f".into());}args.push(media.to_string_lossy().into_owned()); },
    "cemu"=>{
      if flag(data,"fullscreen",true)? {args.push("-f".into());}
      let mlc=text(data,"mlc","")?;if !mlc.is_empty() {args.extend(["-m".into(),directory(mlc)?.to_string_lossy().into_owned()]);}
      for (key,option) in [("ud","-u"),("nsight","--nsight"),("legacy","--legacy")] {if flag(data,key,false)? {args.push(option.into());}}
      args.extend(["-g".into(),media.to_string_lossy().into_owned()]);
    },
    "dolphin"=>{
      let platform=text(data,"platform","0")?;if !matches!(platform,"0"|"1") {return Err(tr!("Invalid Nintendo platform"));}
      if flag(data,"batch",true)? {args.push("--batch".into());}
      let user=text(data,"user_directory","")?;if !user.is_empty() {args.extend(["-u".into(),directory(user)?.to_string_lossy().into_owned()]);}
      args.extend(["-e".into(),media.to_string_lossy().into_owned()]);
    },
    "mupen64plus"=>{
      args.push(if flag(data,"hideosd",true)? {"--noosd"} else {"--osd"}.into());
      args.push(if flag(data,"fullscreen",true)? {"--fullscreen"} else {"--windowed"}.into());args.push(media.to_string_lossy().into_owned());
    },
    "snes9x"=>{
      let selected=text(data,"config_directory","")?;
      let sound=text(data,"sound_driver","1")?;if !matches!(sound,"0"|"1"|"2") {return Err(tr!("Invalid SNES sound driver"));}
      let options=[("fullscreen",u8::from(flag(data,"fullscreen",true)?).to_string()),("maintain_aspect_ratio",u8::from(flag(data,"maintain_aspect_ratio",true)?).to_string()),("sound_driver",sound.to_owned())];
      if selected.is_empty() {
        // The emulator owns its regular config. Only explicitly configured
        // shared values update existing options; don't create a partial config.
        let explicit=data.get("_rubbris_explicit_shared").and_then(serde_json::Value::as_array);
        let options=options.into_iter().filter(|(key,_)|explicit.is_some_and(|keys|keys.iter().any(|value|value.as_str()==Some(key)))).collect::<Vec<_>>();
        if !options.is_empty() {
          let home=rubbris::util::expand_home("~")?;
          let config_home=std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|path|path.is_absolute()).unwrap_or_else(||home.join(".config"));
          let config=[home.join(".snes9x/snes9x.xml"),config_home.join("snes9x/snes9x.xml")].into_iter().find(|path|path.is_file()).ok_or_else(||tr!("Open Snes9x once to initialize its settings before applying shared display options"))?;
          snes_config(&config,&options)?;
        }
      } else {
        let root=rubbris::util::expand_home(selected)?;rubbris::plugin_sdk::profile_directory(&root)?;
        for relative in [".snes9x", ".config/snes9x"] {let config_dir=root.join(relative);safe_subdirectory(&root,relative)?;snes_config(&config_dir.join("snes9x.xml"),&options)?;}
        isolated_home=Some(root);
      }
      args.push(media.to_string_lossy().into_owned());
    },
    "ryujinx"|"yuzu"=>{
      let selected=text(data,"config_directory","")?;
      if !selected.is_empty() {
        let root=rubbris::util::expand_home(selected)?;rubbris::plugin_sdk::profile_directory(&root)?;
        if runner=="ryujinx" {args.extend(["--root-data-dir".into(),root.to_string_lossy().into_owned()]);}else{isolated_home=Some(root.clone());}
        profile=Some(root);
      }
      if runner=="ryujinx" {
        let app=text(data,"application_id","")?;if !app.is_empty(){args.extend(["--application-id".into(),app.into()]);}
        args.push(media.to_string_lossy().into_owned());
      } else {
        if flag(data,"fullscreen",true)? {args.push("-f".into());}
        args.extend(["-g".into(),media.to_string_lossy().into_owned()]);
      }
    },_=>unreachable!(),
  }
  let working=if runner=="mupen64plus" {program.parent().map(Path::to_path_buf)} else {media.parent().map(Path::to_path_buf)};
  let mut plan=managed(program,args,working);
  if let Some(profile)=profile {plan.environment.insert("RUBBRIS_EMULATOR_DATA".into(),profile.to_string_lossy().into_owned());}
  if let Some(root)=isolated_home {
    plan.environment.insert("HOME".into(),root.to_string_lossy().into_owned());
    plan.environment.insert("XDG_CONFIG_HOME".into(),root.join(".config").to_string_lossy().into_owned());
    plan.environment.insert("XDG_DATA_HOME".into(),root.join("data").to_string_lossy().into_owned());
  }
  Ok(plan)
}
