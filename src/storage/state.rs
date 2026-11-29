use std::{fs, io::{Read, Write}, path::PathBuf, sync::Mutex};
use sha2::{Digest, Sha256};
use crate::types::AppData;

pub struct Store
{
  path: PathBuf,
  revision: Mutex<Option<String>>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Document
{
  schema: u32,
  data: AppData,
}

impl Store
{
  pub fn new(path: PathBuf) -> Self { Self { path, revision: Mutex::new(None) } }

  pub fn default_path() -> Result<PathBuf, String>
  {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
      .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
      .ok_or("无法确定配置目录")?;
    Ok(base.join("rubbris/state.json"))
  }

  fn read(&self) -> Result<Option<Vec<u8>>, String>
  {
    let file = match fs::File::open(&self.path)
    {
      Ok(file) => file,
      Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
      Err(error) => return Err(format!("读取 {} 失败：{error}", self.path.display())),
    };
    let mut data = vec![];
    file.take(32 * 1024 * 1024 + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.len() > 32 * 1024 * 1024 { return Err("配置文件超过 32 MiB".into()); }
    Ok(Some(data))
  }

  pub fn load(&self) -> Result<Option<AppData>, String>
  {
    let mut revision = self.revision.lock().map_err(|e| e.to_string())?;
    let Some(bytes) = self.read()? else { *revision = Some(String::new()); return Ok(None); };
    let mut document: Document = serde_json::from_slice(&bytes).map_err(|e| format!("配置损坏，原文件保留：{e}"))?;
    if document.schema != 1 { return Err(format!("不支持配置版本 {}，原文件保留", document.schema)); }
    for game in &mut document.data.games
    {
      if game.settings.source.is_empty() { game.settings.source = if game.settings.steam_app_id.is_empty() { "unknown" } else { "steam" }.into(); }
    }
    document.data.defaults.source = "rubbris".into();
    *revision = Some(format!("{:x}", Sha256::digest(&bytes)));
    Ok(Some(document.data))
  }

  pub fn save(&self, data: AppData) -> Result<(), String>
  {
    let mut revision = self.revision.lock().map_err(|e| e.to_string())?;
    let expected = revision.as_ref().ok_or("配置未成功读取，拒绝覆盖")?;
    let current = self.read()?.map(|bytes| format!("{:x}", Sha256::digest(bytes))).unwrap_or_default();
    if &current != expected { return Err("配置被外部修改，请重启加载后再保存；原文件保留".into()); }
    let bytes = serde_json::to_vec_pretty(&Document { schema: 1, data }).map_err(|e| e.to_string())?;
    if bytes.len() > 32 * 1024 * 1024 { return Err("配置超过 32 MiB，未保存".into()); }
    let parent = self.path.parent().ok_or("配置路径缺少父目录")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    temporary.write_all(&bytes).map_err(|e| e.to_string())?;
    temporary.as_file().sync_all().map_err(|e| e.to_string())?;
    temporary.persist(&self.path).map_err(|e| e.to_string())?;
    *revision = Some(format!("{:x}", Sha256::digest(&bytes)));
    fs::File::open(parent).and_then(|file| file.sync_all()).map_err(|e| e.to_string())?;
    Ok(())
  }
}
