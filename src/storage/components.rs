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
    if !root.is_absolute() { return Err(crate::tr!("Installation root must be an absolute path")); }
    for value in [&release.name, &release.version, &release.kind]
    {
      let mut parts = Path::new(value).components();
      if !matches!(parts.next(), Some(Component::Normal(_))) || parts.next().is_some() { return Err(crate::tr!("Invalid component name or version")); }
    }
    let parent = root.join(&release.kind).join(&release.name);
    fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    let parent = parent.canonicalize().map_err(|e| e.to_string())?;
    Ok(Self { destination: parent.join(&release.version), parent })
  }

  pub fn is_installed(&self, release: &ComponentRelease) -> Result<bool, String>
  {
    if fs::symlink_metadata(&self.destination).is_err() { return Ok(false); }
    if self.destination.is_symlink() { return Err(crate::tr!("Installation destination is a symbolic link; refusing to overwrite")); }
    let marker = self.destination.join(".rubbris-install.json");
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(marker).map_err(|_| crate::tr!("Destination exists and does not belong to this component installation; it was not overwritten"))?).map_err(|e| e.to_string())?;
    let installed: ComponentRelease = serde_json::from_value(manifest["release"].clone()).map_err(|e| e.to_string())?;
    if installed != *release { return Err(crate::tr!("Installation record does not match the selected component; the directory was not overwritten")); }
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
    if release.kind == "wine" && !payload.join("bin/wine").is_file() && !payload.join("proton").is_file() { return Err(crate::tr!("Wine archive is missing bin/wine")); }
    if release.kind == "proton" && !payload.join("proton").is_file() { return Err(crate::tr!("Proton archive is missing the proton file")); }
    if release.kind == "umu" && !payload.join("umu-run").is_file() { return Err(crate::tr!("UMU archive is missing umu-run")); }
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
    if status != 0 { return Err(crate::tr!("Failed to finalize installation: {error}", error = std::io::Error::last_os_error())); }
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
      let target = child.path().canonicalize().map_err(|_| crate::tr!("Archive contains an unresolvable link: {path}", path = child.path().display()))?;
      if !target.starts_with(&canonical_root) { return Err(crate::tr!("Archive link escapes the component directory")); }
    }
    else if kind.is_dir() { validate_links(&child.path(), root, context)?; }
  }
  Ok(())
}
