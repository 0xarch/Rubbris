use std::path::{Path,PathBuf};
use rubbris::{plugin_api::{ProviderGame,LaunchPlan},plugin_sdk::{text,flag,file,executable,managed},tr};
pub fn prepare(game:&ProviderGame)->Result<LaunchPlan,String>
{
  let data=&game.data;let kind=game.type_id.split(':').nth(1).unwrap_or("");
  let default=match kind {"jzintv"=>"jzintv","o2em"=>"o2em","openmsx"=>"openmsx","fsuae"=>"fs-uae","pico8"=>"pico8","vice"=>match text(data,"machine","c64")? {"c64"=>"x64","c128"=>"x128","vic20"=>"xvic","pet"=>"xpet","plus4"=>"xplus4","cbmii"=>"xcbm2",_=>return Err(tr!("Invalid emulator machine"))},_=>return Err(tr!("Unregistered plugin game type"))};
  let mut emulator=executable(text(data,"emulator","")?,default)?;
  if kind=="vice" && flag(data,"_rubbris_managed_emulator",false)? && let Some(parent)=emulator.parent() {
    emulator=executable(&parent.join(default).to_string_lossy(),default)?;
  }
  let mut args=vec![];
  let media=if kind=="pico8" {
    let cartridge=text(data,"rom","")?;
    if cartridge.starts_with("https://") || (!cartridge.is_empty() && cartridge.bytes().all(|c|c.is_ascii_digit())) {
      let url=if cartridge.starts_with("https://") {cartridge.to_owned()} else {let id=cartridge.parse::<u64>().map_err(|e|e.to_string())?;format!("https://www.lexaloffle.com/bbs/cposts/{}/{}.p8.png",id/10000,id)};
      let response=rubbris::plugin_sdk::host_call("host.resources.download",serde_json::json!({"url":url}))?;
      {
        let source=file(response["path"].as_str().ok_or("Missing downloaded cartridge")?,"Cartridge")?;
        if source.metadata().map_err(|e|e.to_string())?.len()>32*1024*1024 {return Err(tr!("Cartridge exceeds 32 MiB"));}
        let cartridge=source.with_file_name("cartridge.p8.png");rubbris::plugin_sdk::write_profile(&cartridge,&std::fs::read(source).map_err(|e|e.to_string())?)?;cartridge
      }
    } else {file(cartridge,"Cartridge")?}
  } else if kind=="fsuae" {file(text(data,"main_file","")?,"Boot disk")?} else {file(text(data,"rom","")?,"ROM")?};
  let working=media.parent().map(Path::to_path_buf);
  match kind {
    "jzintv"=>{
      let resolution=text(data,"resolution","0")?;if !["0","1","2","3","4","5","6"].contains(&resolution) {return Err(tr!("Invalid emulator resolution"));}args.push(format!("-z{resolution}"));
      if flag(data,"fullscreen",false)? {args.push("-f".into());}
      let bios=directory(text(data,"bios_path","")?)?;
      for (option,name) in [("--execimg","exec.bin"),("--gromimg","grom.bin")] {let path=file(&bios.join(name).to_string_lossy(),name)?;args.push(format!("{option}={}",path.display()));}
      args.push(format!("--rom-path={}/",media.parent().ok_or("Missing ROM directory")?.display()));args.push(media.file_name().ok_or("Missing ROM filename")?.to_string_lossy().into_owned());
    },
    "o2em"=>{
      let bios=directory(text(data,"bios_path","")?)?;let platform=text(data,"platform","o2rom")?;
      let name=match platform {"o2rom"=>"o2rom.bin","c52"=>"c52.bin","g7400"=>"g7400.bin","jopac"=>"jopac.bin",_=>return Err(tr!("Invalid emulator machine"))};
      file(&bios.join(name).to_string_lossy(),"BIOS")?;
      args.push(format!("-biosdir={}",bios.display()));
      if platform!="o2rom" {args.push(format!("-{platform}"));}
      for key in ["fullscreen","scanlines"] {if flag(data,key,false)? {args.push(format!("-{key}"));}}
      for (key,option,default) in [("controller1","-s1","2"),("controller2","-s2","1")] {let value=text(data,key,default)?;if !["0","1","2","3"].contains(&value) {return Err(tr!("Invalid joystick mode"));}args.push(format!("{option}={value}"));}
      args.push(format!("-romdir={}/",media.parent().ok_or("Missing ROM directory")?.display()));args.push(media.file_name().ok_or("Missing ROM filename")?.to_string_lossy().into_owned());
    },
    "openmsx"=>args.push(media.to_string_lossy().into_owned()),
    "vice"=>{
      let machine=text(data,"machine","c64")?;let prefix=match machine {"c64"|"c128"=>"VICII","vic20"=>"VIC","pet"|"cbmii"=>"CRTC","plus4"=>"TED",_=>return Err(tr!("Invalid emulator machine"))};
      args.extend(["-chdir".into(),media.parent().ok_or("Missing ROM directory")?.to_string_lossy().into_owned()]);
      if flag(data,"fullscreen",false)? {args.push(format!("-{prefix}full"));}
  if flag(data,"double",true)? {args.push(format!("-{prefix}dsize"));}
      let renderer=text(data,"renderer","opengl")?;if !["opengl","software"].contains(&renderer) {return Err(tr!("Invalid graphics renderer"));}args.extend(["-sdl2renderer".into(),renderer.into()]);
      if !flag(data,"aspect_ratio",true)? {args.extend(["-sdlaspectmode".into(),"0".into()]);}
  if flag(data,"drivesound",false)? {args.push("-drivesound".into());}
      if flag(data,"joy",false)? {let count=match machine {"pet"|"cbmii"=>0,"vic20"=>1,_=>2};for i in 1..=count {args.extend([format!("-joydev{i}"),"4".into()]);}}
      if media.extension().is_some_and(|ext|ext.eq_ignore_ascii_case("crt")) {let option=match machine {"c64"|"c128"=>Some("-cartcrt"),"vic20"=>Some("-cartgeneric"),"plus4"=>Some("-cart"),_=>None};if let Some(option)=option {args.push(option.into());}}
      args.push(media.to_string_lossy().into_owned());
    },
    "fsuae"=>{
      let model=text(data,"platform","A500")?;if !["A500","A500+","A600","A1200","A3000","A4000","A1000","CD32","CDTV"].contains(&model) {return Err(tr!("Invalid emulator machine"));}
      args.push(format!("--amiga_model={model}"));
      for (key,option,default) in [("cpumodel","cpu","auto"),("fmemory","fast_memory","0"),("ziiimem","zorro_iii_memory","0"),("fdvolume","floppy_drive_volume","0"),("fdspeed","floppy_drive_speed","100"),("grafixcard","graphics_card","None"),("grafixmemory","graphics_memory","0")] {
        let value=text(data,key,default)?;if value.contains(['\n','\r','\0']) {return Err(tr!("Invalid emulator option: {key}",key=key));}args.push(format!("--{option}={value}"));
      }
      for key in ["kickstart_file","kickstart_ext_file"] {let value=text(data,key,"")?;if !value.is_empty() {args.push(format!("--{key}={}",file(value,"Kickstart ROM")?.display()));}}
      if flag(data,"gfx_fullscreen_amiga",false)? {args.extend(["--fullscreen".into(),"--fullscreen_mode=fullscreen".into()]);}
      for (key,option,value) in [("jitcompiler","jit_compiler","1"),("bsdsocket","bsdsocket_library","1"),("gamemode","game_mode","0"),("govwarning","governor_warning","0"),("scanlines","scanlines","1")] {if flag(data,key,false)? {args.push(format!("--{option}={value}"));}}
      let mut disks=vec![media.clone()];for value in text(data,"disks","")?.lines().filter(|s|!s.is_empty()) {let path=file(value,"Floppy disk")?;if !disks.contains(&path) {disks.push(path);}}
      if disks.len()>32 {return Err(tr!("Too many disk images"));}
      for (i,path) in disks.iter().enumerate() {let kind=if ["CD32","CDTV"].contains(&model) {"cdrom_drive"} else if path.extension().is_some_and(|e|e.eq_ignore_ascii_case("hdf")) {"hard_drive"} else {"floppy_drive"};args.push(format!("--{kind}_{i}={}",path.display()));if kind=="floppy_drive" {args.push(format!("--floppy_image_{i}={}",path.display()));}}
      let cd=text(data,"cdrom_image","")?;if !cd.is_empty() {args.push(format!("--cdrom_drive_0={}",file(cd,"CD-ROM")?.display()));}
    },
    "pico8"=>{
      args.extend(["-windowed".into(),if flag(data,"fullscreen",true)? {"0"} else {"1"}.into()]);
      let size=text(data,"window_size","640x512")?;let(w,h)=size.split_once('x').ok_or_else(||tr!("Invalid emulator resolution"))?;
      for value in [w,h] {if !value.parse::<u32>().is_ok_and(|n|n>0 && n<=16384) {return Err(tr!("Invalid emulator resolution"));}}
      args.extend(["-width".into(),w.into(),"-height".into(),h.into()]);args.extend(rubbris::util::arguments(text(data,"args","")?)?);
      args.push(if flag(data,"splore",false)? {"-splore"} else {"-run"}.into());args.push(media.to_string_lossy().into_owned());
    },_=>unreachable!(),
  }
  Ok(managed(emulator,args,working))
}
fn directory(value:&str)->Result<PathBuf,String>{let path=rubbris::util::expand_home(value)?;if !path.is_absolute() || !path.is_dir() {return Err(tr!("Select a valid BIOS directory"));}Ok(path)}
