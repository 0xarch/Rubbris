use std::{collections::BTreeMap, io::BufReader, sync::{Arc, atomic::AtomicBool, mpsc}, thread};
use serde_json::{json, Value};
pub use rubbris::{context, discovery, i18n, mark, plugin_api, task, tr, types, util};
mod storage { pub use rubbris::discovery; }
mod library;
use plugin_api::{Manifest, ProviderGame, LaunchPlan, read_frame, write_frame};

fn main()
{
  let _catalogs = i18n::init().ok();
  if let Err(error) = serve() { eprintln!("Steam plugin: {error}"); std::process::exit(1); }
}

fn serve() -> Result<(), String>
{
  let (requests,pending)=mpsc::sync_channel(8);
  thread::spawn(move || {
    let mut reader=BufReader::new(std::io::stdin());
    loop { match read_frame(&mut reader) {
      Ok(Some(request))=>if requests.send(Ok(request)).is_err() {break;},
      Ok(None)=>break,
      Err(error)=>{let _=requests.send(Err(error));break;},
    }}
  });
  let mut writer = std::io::stdout();
  let mut initialized = false;
  let mut snapshot: Option<Vec<types::LibraryGame>> = None;
  while let Ok(request) = pending.recv()
  {
    let request=request?;
    let Some(id) = request.get("id").cloned() else { continue; };
    let result: Result<Value,String> = (|| { match request["method"].as_str().unwrap_or("")
    {
      "plugin.initialize" => {
        if request["params"]["protocol_major"].as_u64() != Some(plugin_api::MAJOR as u64) { Err("Unsupported protocol version".into()) }
        else { initialized = true; serde_json::from_str::<Value>(include_str!("manifest.json")).map_err(|e| e.to_string()) }
      }
      _ if !initialized => Err("Initialize the plugin before calling methods".into()),
      "imports.scan" => {
        let root = request["params"]["settings"]["root"].as_str().unwrap_or("").to_owned();
        let offset = request["params"]["offset"].as_u64().unwrap_or(0) as usize;
        if offset == 0 {
        // Snapshot data is scoped to this import connection; one bounded page per reply.
        let (events, receiver) = mpsc::sync_channel(256);
        let context = context::TaskContext { cancelled: Arc::new(AtomicBool::new(false)), events };
        let cancellation=context.cancelled.clone();
        let work = thread::spawn(move || -> Result<Vec<types::LibraryGame>, String> {
          let roots = if root.trim().is_empty() { storage::discovery::locations("", "")?.steam }
            else { let path = util::expand_home(root.trim())?; if !path.is_absolute() || !path.join("steamapps").is_dir() { return Err(tr!("Select a Steam root directory containing steamapps")); } vec![path] };
          let mut games = library::import(roots, &context)?;
          for game in &mut games {
            game.settings.runner = plugin_api::STEAM_TYPE.into();
            game.settings.provider = Some(ProviderGame { plugin_id: plugin_api::STEAM.into(), type_id: plugin_api::STEAM_TYPE.into(), external_id: game.settings.steam_app_id.clone(), schema: 1, data: json!({"app_id":game.settings.steam_app_id}),..Default::default() });
          }
          Ok(games)
        });
        loop {
          match pending.try_recv() {
            Ok(Ok(message)) if message["method"]=="tasks.cancel" && message["params"]["task_id"]==id => cancellation.store(true,std::sync::atomic::Ordering::Relaxed),
            Ok(Ok(message)) if message.get("id").is_some()=>write_frame(&mut writer,&json!({"jsonrpc":"2.0","id":message["id"],"error":{"code":-32000,"message":"Plugin busy"}}))?,
            Ok(Err(_)) | Err(mpsc::TryRecvError::Disconnected)=>cancellation.store(true,std::sync::atomic::Ordering::Relaxed),
            _=>{},
          }
          let event=match receiver.recv_timeout(std::time::Duration::from_millis(20)) {
            Ok(event)=>event,
            Err(mpsc::RecvTimeoutError::Timeout)=>continue,
            Err(mpsc::RecvTimeoutError::Disconnected)=>break,
          };
          match event {
            types::TaskEvent::Log(message) => write_frame(&mut writer, &json!({"jsonrpc":"2.0","method":"tasks.log","params":{"task_id":id,"message":message}}))?,
            types::TaskEvent::Progress {label,current,total} => write_frame(&mut writer, &json!({"jsonrpc":"2.0","method":"tasks.progress","params":{"task_id":id,"label":label,"current":current,"total":total}}))?,
            _ => {},
          }
        }
        snapshot = Some(work.join().map_err(|_| "Steam scan panicked".to_owned())??);
        }
        let games = snapshot.as_ref().ok_or("Start scanning at offset zero")?;
        let end = offset.saturating_add(64).min(games.len());
        let page = games.get(offset..end).ok_or("Invalid page offset")?;
        Ok(json!({"games":page,"next_offset":if end < games.len() {Some(end)} else {None}}))
      }
      "games.validate" => {
        let data = &request["params"]["game"]["settings"]["provider"];
        validate_id(data["external_id"].as_str().unwrap_or("")).map(|_| json!({"valid":true}))
      }
      "launch.prepare" => {
        let data = &request["params"]["provider"];
        match validate_id(data["external_id"].as_str().unwrap_or("")) {
          Ok(id) => serde_json::to_value(LaunchPlan { executable: "steam".into(), arguments: vec!["-applaunch".into(),id.to_string()], working_directory: None, environment: BTreeMap::new(), mode: "delegated".into(), can_stop: false, tracking_available: false }).map_err(|e| e.to_string()),
          Err(error) => Err(error),
        }
      }
      _ => { let _: Manifest = serde_json::from_str(include_str!("manifest.json")).map_err(|e| e.to_string())?; Err("Unsupported method".into()) },
    } })();
    let response = match result { Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}), Err(message) => json!({"jsonrpc":"2.0","id":id,"error":{"code":-32000,"message":message}}) };
    write_frame(&mut writer, &response)?;
  }
  Ok(())
}

fn validate_id(id: &str) -> Result<u32, String>
{
  id.parse::<u32>().ok().filter(|id| *id > 0).ok_or_else(|| tr!("Invalid Steam App ID"))
}
