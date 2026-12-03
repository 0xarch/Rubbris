use rubbris::{plugin_api::{LaunchPlan,ProviderGame},plugin_sdk::{self,text,flag,file,executable,managed},tr};

fn choice<'a>(data:&'a serde_json::Value,key:&str,default:&'a str,allowed:&[&str])->Result<&'a str,String>
{
  let value=text(data,key,default)?;
  if !allowed.contains(&value) {return Err(tr!("Invalid Sega option: {key}",key=key));}Ok(value)
}
fn extra(data:&serde_json::Value)->Result<Vec<String>,String>
{
  shlex::split(text(data,"arguments","")?).ok_or_else(||tr!("Invalid quoted emulator arguments"))
}

fn prepare(game:&ProviderGame)->Result<LaunchPlan,String>
{
  let data=&game.data;
  let kind=game.type_id.strip_prefix("org.rubbris.sega:").ok_or_else(||tr!("Unregistered plugin game type"))?;
  let default=match kind {"osmose"=>"osmose","redream"=>"redream","reicast"=>"reicast",_=>return Err(tr!("Unregistered plugin game type"))};
  let program=executable(text(data,"emulator","")?,default)?;
  let media=file(text(data,if kind=="reicast" {"iso"} else {"main_file"},"")?,&tr!("ROM or disc image"))?;
  let image=media.to_string_lossy().into_owned();let mut args=vec![];
  match kind {
    "osmose"=>{args.push(image);if flag(data,"fullscreen",false)? {args.extend(["-fs".into(),"-bilinear".into()]);}},
    "redream"=> {
      args.push(format!("--fullscreen={}",u8::from(flag(data,"fullscreen",false)?)));
      for (key,option,default,allowed) in [
        ("ar","aspect","4:3",["4:3","stretch"].as_slice()),("region","region","usa",["usa","europe","japan"].as_slice()),
        ("language","language","english",["english","german","french","spanish","italian","japanese"].as_slice()),
        ("broadcast","broadcast","ntsc",["ntsc","pal","pal_m","pal_n"].as_slice()),
        ("time_sync","time_sync","audio and video",["audio and video","audio","video","none"].as_slice()),
        ("int_res","res","2",["1","2","3","4","5","6","7","8"].as_slice()),
      ] {args.push(format!("--{option}={}",choice(data,key,default,allowed)?));}args.push(image);
    },
    "reicast"=> {
      // Use Reicast's command-line config overrides; never rewrite ~/.reicast/emu.cfg.
      if image.contains([',','\n','\r']) {return Err(tr!("Reicast disc image paths cannot contain commas or line breaks"));}
      args.extend(["-config".into(),format!("config:image={image}"),"-config".into(),format!("x11:fullscreen={}",u8::from(flag(data,"fullscreen",false)?))]);
      let mut players=1;
      for index in 1..=4 {
        let key=format!("device_id_{index}");let value=text(data,&key,"-1")?;
        let device=value.parse::<i32>().ok().filter(|n|(-1..=255).contains(n)).ok_or_else(||tr!("Gamepad device ID must be -1 or an integer from 0 to 255"))?;
        if index>1 && device>=0 {players+=1;}
        args.extend(["-config".into(),format!("input:evdev_{key}={device}")]);
      }
      args.extend(["-config".into(),format!("players:nb={players}")]);
    },_=>unreachable!(),
  }
  args.extend(extra(data)?);
  Ok(managed(program,args,media.parent().map(|p|p.to_path_buf())))
}
fn main() {if let Err(error)=plugin_sdk::serve(include_str!("manifest.json"),prepare) {eprintln!("{error}");std::process::exit(1);}}
