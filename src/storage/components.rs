use std::{ffi::CString, fs, os::unix::ffi::OsStrExt, path::{Component, Path, PathBuf}};
use crate::{context::TaskContext, types::ComponentRelease};

pub struct Installation
{
  pub destination: PathBuf,
  parent: PathBuf,
}

impl Installation
{
  pub fn new(root: &Path, release: &ComponentRelease) -> Result<Self, String>
  {
    if !root.is_absolute() { return Err("安装根目录须为绝对路径".into()); }
    for value in [&release.name, &release.version, &release.kind]
    {
      let mut parts = Path::new(value).components();
      if !matches!(parts.next(), Some(Component::Normal(_))) || parts.next().is_some() { return Err("组件名称或版本无效".into()); }
    }
    let parent = root.join(&release.kind).join(&release.name);
    fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    let parent = parent.canonicalize().map_err(|e| e.to_string())?;
    Ok(Self { destination: parent.join(&release.version), parent })
  }

  pub fn is_installed(&self, release: &ComponentRelease) -> Result<bool, String>
  {
    if fs::symlink_metadata(&self.destination).is_err() { return Ok(false); }
    if self.destination.is_symlink() { return Err("安装位置是符号链接，拒绝覆盖".into()); }
    let marker = self.destination.join(".rubbris-install.json");
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(marker).map_err(|_| "目标目录已存在且不属于此组件安装，未覆盖")?).map_err(|e| e.to_string())?;
    let installed: ComponentRelease = serde_json::from_value(manifest["release"].clone()).map_err(|e| e.to_string())?;
    if installed != *release { return Err("此目录的安装记录与所选组件不符，未覆盖".into()); }
    Ok(true)
  }

  pub fn workspace(&self) -> Result<tempfile::TempDir, String>
  {
    tempfile::Builder::new().prefix(".rubbris-install-").tempdir_in(&self.parent).map_err(|e| e.to_string())
  }

  pub fn commit(&self, content: &Path, release: &ComponentRelease, digest: &str, context: &TaskContext) -> Result<(), String>
  {
    let children = fs::read_dir(content).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    let payload = if children.len() == 1 && children[0].file_type().map_err(|e| e.to_string())?.is_dir()
    { children[0].path() } else { content.to_path_buf() };
    validate_links(&payload, &payload, context)?;
    if release.kind == "wine" && !payload.join("bin/wine").is_file() { return Err("Wine 归档缺少 bin/wine".into()); }
    if release.kind == "proton" && !payload.join("proton").is_file() { return Err("Proton 归档缺少 proton 文件".into()); }
    let marker = payload.join(".rubbris-install.json");
    let mut file = fs::File::options().write(true).create_new(true).open(marker).map_err(|e| e.to_string())?;
    use std::io::Write;
    file.write_all(serde_json::to_string_pretty(&serde_json::json!({ "release": release, "download_sha256": digest })).map_err(|e| e.to_string())?.as_bytes()).map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    let source = CString::new(payload.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let target = CString::new(self.destination.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    // Linux atomic publication without replacing any existing user directory.
    context.check()?;
    let status = unsafe { libc::renameat2(libc::AT_FDCWD, source.as_ptr(), libc::AT_FDCWD, target.as_ptr(), libc::RENAME_NOREPLACE) };
    if status != 0 { return Err(format!("安装提交失败：{}", std::io::Error::last_os_error())); }
    Ok(())
  }
}

fn validate_links(directory: &Path, root: &Path, context: &TaskContext) -> Result<(), String>
{
  let canonical_root = root.canonicalize().map_err(|e| e.to_string())?;
  for child in fs::read_dir(directory).map_err(|e| e.to_string())?
  {
    context.check()?;
    let child = child.map_err(|e| e.to_string())?;
    let kind = child.file_type().map_err(|e| e.to_string())?;
    if kind.is_symlink()
    {
      let target = child.path().canonicalize().map_err(|_| format!("归档存在无法解析的链接：{}", child.path().display()))?;
      if !target.starts_with(&canonical_root) { return Err("归档链接超出组件目录".into()); }
    }
    else if kind.is_dir() { validate_links(&child.path(), root, context)?; }
  }
  Ok(())
}
