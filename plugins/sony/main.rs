use rubbris::{plugin_api::{LaunchPlan,ProviderGame},plugin_sdk::{self,text,flag,file,executable,managed},tr};

fn extra(data:&serde_json::Value)->Result<Vec<String>,String>
{
  shlex::split(text(data,"arguments","")?).ok_or_else(||tr!("Invalid quoted emulator arguments"))
}

fn prepare(game:&ProviderGame)->Result<LaunchPlan,String>
{
  let data=&game.data;
  let kind=game.type_id.strip_prefix("org.rubbris.sony:").ok_or_else(||tr!("Unregistered plugin game type"))?;
  let default=match kind {"duckstation"=>"duckstation","pcsx2"=>"pcsx2","rpcs3"=>"rpcs3","shadps4"=>"shadPS4QtLauncher","vita3k"=>"Vita3K",_=>return Err(tr!("Unregistered plugin game type"))};
  let program=executable(text(data,"emulator","")?,default)?;
  let mut args=vec![];
  let media=if kind=="vita3k" {
    let title=text(data,"title_id","")?;
    if title.is_empty() || !title.bytes().all(|c|c.is_ascii_alphanumeric() || c==b'_') {return Err(tr!("Enter a valid installed Vita application title ID"));}
    args.extend(["-r".into(),title.into()]);
    if flag(data,"fullscreen",true)? {args.push("-F".into());}
    let config=text(data,"config","")?;
    if !config.is_empty() {let config=file(config,&tr!("Vita3K configuration"))?;args.extend(["-c".into(),config.to_string_lossy().into_owned()]);}
    if flag(data,"load_config",false)? {if config.is_empty() {return Err(tr!("Select a Vita3K configuration before enabling configuration loading"));}args.push("-f".into());}
    None
  } else if kind=="shadps4" {
    let path=rubbris::util::expand_home(text(data,"main_file","")?)?;
    if !path.is_absolute() || !path.is_dir() {return Err(tr!("Select a valid PlayStation 4 game directory"));}
    match text(data,"emulator_choice","bundled")? {
      "bundled"=> {
        let parent=program.parent().ok_or_else(||tr!("Invalid emulator executable directory"))?;
        let found=["Shadps4-sdl.AppImage","shadps4-sdl.AppImage","shadPS4-sdl.AppImage"].into_iter().map(|name|parent.join(name)).find(|p|p.is_file());
        if let Some(path)=found {let path=executable(&path.to_string_lossy(),"")?;args.extend(["-e".into(),path.to_string_lossy().into_owned()]);} else {args.push("-d".into());}
      },
      "default"=>args.push("-d".into()),
      "custom"=>{let path=executable(text(data,"custom_emulator_path","")?,"")?;args.extend(["-e".into(),path.to_string_lossy().into_owned()]);},
      _=>return Err(tr!("Invalid ShadPS4 emulator selection")),
    }
    args.extend(["-g".into(),path.to_string_lossy().into_owned(),"--".into(),"--fullscreen".into(),flag(data,"fullscreen",true)?.to_string()]);Some(path)
  } else {
    let media=file(text(data,"main_file","")?,&tr!("game image or executable"))?;
    if kind=="pcsx2" {
      for (key,arg) in [("fullscreen","-fullscreen"),("full_boot","-slowboot"),("nogui","-nogui")] {if flag(data,key,false)? {args.push(arg.into());}}
    } else if kind=="rpcs3" && flag(data,"nogui",false)? {args.push("--no-gui".into());}
    args.push(media.to_string_lossy().into_owned());Some(media)
  };
  args.extend(extra(data)?);
  Ok(managed(program,args,media.and_then(|p|p.parent().map(|p|p.to_path_buf()))))
}

fn main() {if let Err(error)=plugin_sdk::serve(include_str!("manifest.json"),prepare) {eprintln!("{error}");std::process::exit(1);}}
