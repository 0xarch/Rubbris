pub mod wine;
use std::{env, path::{Path, PathBuf}, os::unix::fs::PermissionsExt};

pub fn expand_home(value: &str) -> Result<PathBuf, String>
{
  if value == "~" || value.starts_with("~/")
  {
    let home = env::var_os("HOME").ok_or_else(|| crate::tr!("Cannot determine HOME"))?;
    return Ok(PathBuf::from(home).join(value.strip_prefix("~/").unwrap_or("")));
  }
  Ok(PathBuf::from(value))
}

pub fn executable(value: &str) -> Result<PathBuf, String>
{
  if value.is_empty() { return Err(crate::tr!("No executable specified")); }
  let path = expand_home(value)?;
  let candidates = if path.is_absolute() { vec![path] }
    else if path.components().count() > 1 { return Err(crate::tr!("Executable must be an absolute path or a command in PATH")); }
    else { env::split_paths(&env::var_os("PATH").unwrap_or_default()).filter(|p| p.is_absolute()).map(|p| p.join(&path)).collect() };
  candidates.into_iter().find(|p| is_executable(p))
    .ok_or_else(|| crate::tr!("Executable not found or not executable: {value}", value = value))
}

fn is_executable(path: &Path) -> bool
{
  path.is_file() && path.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

pub fn arguments(value: &str) -> Result<Vec<String>, String>
{
  shlex::split(value).ok_or_else(|| crate::tr!("Incomplete quote or escape sequence in arguments"))
}
