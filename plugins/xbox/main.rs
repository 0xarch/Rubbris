use rubbris::{plugin_api::{LaunchPlan,ProviderGame},plugin_sdk::{self,text,flag,file,executable,managed,wine},tr};

fn extra(data:&serde_json::Value)->Result<Vec<String>,String>
{
  shlex::split(text(data,"arguments","")?).ok_or_else(||tr!("Invalid quoted emulator arguments"))
}

fn prepare(game:&ProviderGame)->Result<LaunchPlan,String>
{
  let data=&game.data;
  match game.type_id.as_str() {
    "org.rubbris.xbox:xemu"=> {
      let program=executable(text(data,"emulator","")?,"xemu")?;
      let media=file(text(data,"main_file","")?,&tr!("Xbox DVD image"))?;
      let mut args=vec![];
      if flag(data,"fullscreen",true)? {args.push("-full-screen".into());}
      args.extend(["-dvd_path".into(),media.to_string_lossy().into_owned()]);
      args.extend(extra(data)?);
      Ok(managed(program,args,media.parent().map(|p|p.to_path_buf())))
    },
    "org.rubbris.xbox:xenia"=> {
      let program=file(text(data,"emulator","")?,&tr!("Xenia Windows executable"))?;
      let media=file(text(data,"main_file","")?,&tr!("Xbox 360 game"))?;
      let mut args=vec![];
      if flag(data,"fullscreen",true)? {args.push("--fullscreen".into());}
      args.push(media.to_string_lossy().into_owned());
      args.extend(extra(data)?);
      wine(&program.to_string_lossy(),args,data)
    },
    _=>Err(tr!("Unregistered plugin game type")),
  }
}
fn main() {if let Err(error)=plugin_sdk::serve(include_str!("manifest.json"),prepare) {eprintln!("{error}");std::process::exit(1);}}
