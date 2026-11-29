use std::{env, path::{Path, PathBuf}, os::unix::fs::PermissionsExt};

pub fn expand_home(value: &str) -> Result<PathBuf, String>
{
  if value == "~" || value.starts_with("~/")
  {
    let home = env::var_os("HOME").ok_or("无法取得 HOME")?;
    return Ok(PathBuf::from(home).join(value.strip_prefix("~/").unwrap_or("")));
  }
  Ok(PathBuf::from(value))
}

pub fn executable(value: &str) -> Result<PathBuf, String>
{
  if value.is_empty() { return Err("未指定可执行文件".into()); }
  let path = expand_home(value)?;
  let candidates = if path.is_absolute() { vec![path] }
    else if path.components().count() > 1 { return Err("可执行文件须使用绝对路径或 PATH 中的命令名".into()); }
    else { env::split_paths(&env::var_os("PATH").unwrap_or_default()).filter(|p| p.is_absolute()).map(|p| p.join(&path)).collect() };
  candidates.into_iter().find(|p| is_executable(p))
    .ok_or_else(|| format!("找不到可执行程序或没有执行权限：{value}"))
}

fn is_executable(path: &Path) -> bool
{
  path.is_file() && path.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

pub fn arguments(value: &str) -> Result<Vec<String>, String>
{
  shlex::split(value).ok_or_else(|| "参数的引号或转义不完整".into())
}
