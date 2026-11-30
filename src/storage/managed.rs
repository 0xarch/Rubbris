use std::{fs, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};
use crate::context::TaskContext;

pub fn root() -> Result<PathBuf, String>
{
  let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
    .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))).ok_or_else(|| crate::tr!("Cannot determine the game data directory"))?;
  Ok(data.join("rubbris/games"))
}

pub fn create(context: &TaskContext) -> Result<PathBuf, String>
{
  context.check()?;
  let root = root()?; fs::create_dir_all(&root).map_err(|e| e.to_string())?;
  let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
  let directory = root.join(format!("game-{stamp}-{}", std::process::id()));
  fs::create_dir(&directory).map_err(|e| e.to_string())?;
  fs::write(directory.join(".rubbris-managed"), "Rubbris managed workspace v1\n").map_err(|e| e.to_string())?;
  fs::create_dir(directory.join("files")).map_err(|e| e.to_string())?;
  Ok(directory)
}

pub fn validate(path: &Path) -> Result<PathBuf, String>
{
  let root = root()?.canonicalize().map_err(|e| e.to_string())?;
  if fs::symlink_metadata(path).map_err(|e| e.to_string())?.file_type().is_symlink() { return Err(crate::tr!("Managed directory cannot be a symbolic link")); }
  let path = path.canonicalize().map_err(|e| e.to_string())?;
  if path.parent() != Some(root.as_path()) || !path.file_name().and_then(|s| s.to_str()).is_some_and(|name| name.starts_with("game-"))
  { return Err(crate::tr!("Directory is not a child of the Rubbris game data root")); }
  let marker = path.join(".rubbris-managed");
  if fs::symlink_metadata(&marker).map_err(|e| e.to_string())?.file_type().is_symlink()
    || fs::read_to_string(marker).map_err(|e| e.to_string())? != "Rubbris managed workspace v1\n"
  { return Err(crate::tr!("Invalid managed directory marker")); }
  Ok(path)
}

pub fn trash(path: &Path, context: &TaskContext) -> Result<(), String>
{
  context.check()?;
  let path = validate(path)?;
  // Use the desktop trash service: do not recursively delete user-selected paths.
  let status = std::process::Command::new(crate::util::executable("gio")?).arg("trash").arg("--").arg(&path).status().map_err(|e| e.to_string())?;
  if !status.success() { return Err(crate::tr!("Failed to move game data to Trash; the library record was preserved")); }
  Ok(())
}
