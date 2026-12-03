//! Downloaded plugin tools live in owned, versioned directories. Selecting a
//! version only publishes a small receipt, so cancellation preserves the old tool.
use std::{fs, io::{Read, Write}, os::unix::fs::PermissionsExt, path::{Component, Path, PathBuf}};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use crate::{context::TaskContext, plugin_api::Resource, types::ComponentRelease};

#[derive(Clone, Debug)]
pub struct InstalledResource
{
  pub version: String,
  pub executable: PathBuf,
  pub directory: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct Receipt
{
  version: String,
  directory: String,
  executable: PathBuf,
}

fn identifier(value: &str) -> Result<(), String>
{
  if value.is_empty() || value.len() > 128 || !value.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-')) || value == "." || value == ".." {
    return Err(crate::tr!("Invalid resource identifier"));
  }
  Ok(())
}

fn root(plugin_id: &str, resource_id: &str) -> Result<PathBuf, String>
{
  identifier(plugin_id)?; identifier(resource_id)?;
  let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|path| path.is_absolute())
    .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
    .ok_or_else(|| crate::tr!("Missing HOME"))?;
  let root = base.join("rubbris/plugins").join(plugin_id).join("resources").join(resource_id);
  Ok(root)
}

pub fn catalog(resource: &Resource, context: &TaskContext) -> Result<Vec<ComponentRelease>, String>
{
  context.check()?;
  let metadata = if let Some(url) = rubbris::plugin_sdk::catalog::metadata_url(resource) {
    crate::net::json(&url, context)?
  } else { serde_json::Value::Null };
  rubbris::plugin_sdk::catalog::releases(resource, &metadata)
}

fn read_receipt(root: &Path, path: &Path) -> Result<InstalledResource, String>
{
  let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
  if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 64 * 1024 { return Err(crate::tr!("Invalid resource installation record")); }
  let receipt: Receipt = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
  identifier(&receipt.directory)?;
  if receipt.executable.as_os_str().is_empty() || receipt.executable.components().any(|part| !matches!(part, Component::Normal(_))) {
    return Err(crate::tr!("Invalid resource installation record"));
  }
  let directory = root.join("versions").join(&receipt.directory);
  let executable = directory.join(&receipt.executable);
  let canonical_directory = directory.canonicalize().map_err(|e| e.to_string())?;
  let canonical_root = root.canonicalize().map_err(|e| e.to_string())?;
  let resolved = executable.canonicalize().map_err(|e| e.to_string())?;
  if !canonical_directory.starts_with(&canonical_root) || !resolved.starts_with(&canonical_directory) || !resolved.is_file() {
    return Err(crate::tr!("Resource executable escapes its installation"));
  }
  Ok(InstalledResource { version: receipt.version, executable, directory })
}

pub fn installed(plugin_id: &str, resource: &Resource) -> Result<Option<InstalledResource>, String>
{
  let root = root(plugin_id, &resource.id)?;
  let path = root.join("selected.json");
  if !path.try_exists().map_err(|e| e.to_string())? { return Ok(None); }
  read_receipt(&root, &path).map(Some)
}

pub fn versions(plugin_id: &str, resource: &Resource) -> Result<Vec<InstalledResource>, String>
{
  let root = root(plugin_id, &resource.id)?;
  let mut versions = vec![];
  let Ok(entries) = fs::read_dir(root.join("versions")) else { return Ok(versions); };
  for entry in entries.take(256) {
    let entry = entry.map_err(|e| e.to_string())?;
    if !entry.file_type().map_err(|e| e.to_string())?.is_dir() { continue; }
    if let Ok(version) = read_receipt(&root, &entry.path().join(".rubbris-resource.json")) { versions.push(version); }
  }
  versions.sort_by(|a, b| a.version.cmp(&b.version));
  Ok(versions)
}

pub fn select(plugin_id: &str, resource: &Resource, installed: &InstalledResource) -> Result<(), String>
{
  let root = root(plugin_id, &resource.id)?;
  let owned = read_receipt(&root, &installed.directory.join(".rubbris-resource.json"))?;
  if owned.directory != installed.directory || owned.executable != installed.executable { return Err(crate::tr!("Invalid resource installation record")); }
  let bytes = fs::read(installed.directory.join(".rubbris-resource.json")).map_err(|e| e.to_string())?;
  let mut output = tempfile::NamedTempFile::new_in(&root).map_err(|e| e.to_string())?;
  output.write_all(&bytes).and_then(|_| output.as_file().sync_all()).map_err(|e| e.to_string())?;
  output.persist(root.join("selected.json")).map_err(|e| e.to_string())?;
  Ok(())
}

pub fn remove(plugin_id: &str, resource: &Resource, installed: &InstalledResource) -> Result<(), String>
{
  let root = root(plugin_id, &resource.id)?;
  let owned = read_receipt(&root, &installed.directory.join(".rubbris-resource.json"))?;
  if owned.directory != installed.directory || owned.executable != installed.executable || installed.directory.is_symlink() { return Err(crate::tr!("Invalid resource installation record")); }
  if self::installed(plugin_id, resource)?.is_some_and(|selected| selected.directory == installed.directory) {
    fs::remove_file(root.join("selected.json")).map_err(|e| e.to_string())?;
  }
  fs::remove_dir_all(&installed.directory).map_err(|e| e.to_string())
}

pub fn install(plugin_id: &str, resource: &Resource, release: &ComponentRelease, context: &TaskContext) -> Result<PathBuf, String>
{
  install_from(plugin_id, resource, release, None, context)
}

/// A local archive or executable is an explicit alternative for proprietary or
/// discontinued distributions; it is copied into the same managed store.
pub fn import_local(plugin_id: &str, resource: &Resource, source: &Path, context: &TaskContext) -> Result<PathBuf, String>
{
  if !source.is_absolute() || !source.is_file() { return Err(crate::tr!("Select a valid emulator package")); }
  let name = source.file_name().and_then(|name| name.to_str()).ok_or_else(|| crate::tr!("Invalid emulator package path"))?;
  let digest = digest_file(source, context)?;
  let release = ComponentRelease { name: resource.id.clone(), version: format!("local-{name}-{}", &digest[..12]), url: source.to_string_lossy().into_owned(), sha256: Some(digest), kind: resource.id.clone() };
  install_from(plugin_id, resource, &release, Some(source), context)
}

fn digest_file(source: &Path, context: &TaskContext) -> Result<String, String>
{
  let mut input = fs::File::open(source).map_err(|e| e.to_string())?;
  let mut digest = Sha256::new(); let mut buffer = [0u8; 65536]; let mut total = 0u64;
  loop {
    context.check()?;
    let count = input.read(&mut buffer).map_err(|e| e.to_string())?; if count == 0 { break; }
    total += count as u64; if total > 8 * 1024 * 1024 * 1024 { return Err(crate::tr!("Download exceeds the 8 GiB limit")); }
    digest.update(&buffer[..count]);
  }
  Ok(format!("{:x}", digest.finalize()))
}

fn install_from(plugin_id: &str, resource: &Resource, release: &ComponentRelease, local: Option<&Path>, context: &TaskContext) -> Result<PathBuf, String>
{
  context.check()?;
  let root = root(plugin_id, &resource.id)?;
  rubbris::plugin_sdk::profile_directory(&root)?;
  let identity = format!("{:x}", Sha256::digest(format!("{}\n{}\n{}", release.version, release.url, release.sha256.as_deref().unwrap_or("")).as_bytes()));
  let package = ComponentRelease { name: "versions".into(), kind: resource.id.clone(), version: identity.clone(), ..release.clone() };
  let parent = root.parent().ok_or_else(|| crate::tr!("Missing installation directory"))?;
  let installation = crate::storage::components::Installation::new(parent, &package)?;
  if installation.is_installed(&package)? {
    let installed = read_receipt(&root, &installation.destination.join(".rubbris-resource.json"))?;
    select(plugin_id, resource, &installed)?;
    context.log(crate::tr!("This version is installed; skipping download\n"));
    return Ok(installed.executable);
  }
  let work = installation.workspace()?;
  let archive = work.path().join("download");
  let digest = if let Some(source) = local {
    let mut input = fs::File::open(source).map_err(|e| e.to_string())?;
    let mut output = fs::File::options().create_new(true).write(true).open(&archive).map_err(|e| e.to_string())?;
    let mut buffer = [0u8; 65536];
    loop { context.check()?; let count = input.read(&mut buffer).map_err(|e| e.to_string())?; if count == 0 { break; } output.write_all(&buffer[..count]).map_err(|e| e.to_string())?; }
    output.sync_all().map_err(|e| e.to_string())?;
    let digest = digest_file(&archive, context)?;
    if release.sha256.as_deref() != Some(&digest) { return Err(crate::tr!("SHA-256 verification failed; the component was not installed")); }
    digest
  } else { crate::net::download(&release.url, &archive, release.sha256.as_deref(), context)? };
  context.check()?;
  let content = work.path().join("content"); fs::create_dir(&content).map_err(|e| e.to_string())?;
  let mut local_program=None;
  let suffix = release.url.split('?').next().unwrap_or(&release.url).to_ascii_lowercase();
  if suffix.ends_with(".7z") || suffix.ends_with(".tar.bz2") || suffix.ends_with(".tbz2") {
    let converted = work.path().join("converted.tar");
    convert_archive(&archive, &converted, context)?;
    crate::storage::archive::extract(&converted, "converted.tar", &content, context)?;
  } else if [".zip", ".tar", ".tar.gz", ".tgz", ".tar.xz", ".tar.zst"].iter().any(|ending| suffix.ends_with(ending)) {
    crate::storage::archive::extract(&archive, &suffix, &content, context)?;
  } else {
    let filename = release.url.split('?').next().unwrap_or(&release.url).rsplit('/').next().filter(|name| !name.is_empty()).ok_or_else(|| crate::tr!("Invalid emulator package path"))?;
    if local.is_none() && !suffix.ends_with(".appimage") && !suffix.ends_with(".exe") && !suffix.ends_with(".so") && !resource.executables.iter().any(|candidate| Path::new(candidate).file_name().is_some_and(|name| name == filename)) {
      return Err(crate::tr!("Unsupported emulator package format"));
    }
    fs::rename(&archive, content.join(filename)).map_err(|e| e.to_string())?;
    if local.is_some() {local_program=Some(content.join(filename));}
  }
  let children = fs::read_dir(&content).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
  let payload = if children.len() == 1 && children[0].file_type().map_err(|e| e.to_string())?.is_dir() { children[0].path() } else { content.clone() };
  let mut executable = if let Some(program)=local_program {program} else {find_executable(&payload, &resource.executables, context)?};
  if !executable.to_string_lossy().ends_with(".so") { fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?; }
  if executable.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("AppImage")) {
    // Keep AppImage startup independent of a system FUSE installation. The
    // wrapper belongs to this immutable package, alongside the original asset.
    let directory = executable.parent().ok_or_else(|| crate::tr!("Missing installation directory"))?;
    let wrapper = directory.join(".rubbris-launch");
    if wrapper.exists() { return Err(crate::tr!("Emulator package conflicts with reserved resource files")); }
    let name = executable.file_name().and_then(|name| name.to_str()).ok_or_else(|| crate::tr!("Invalid emulator package path"))?;
    let name = name.replace('\'', "'\\''");
    let script = format!("#!/bin/sh\nexport APPIMAGE_EXTRACT_AND_RUN=1\nexec \"$(dirname -- \"$0\")\"/'{name}' \"$@\"\n");
    let mut file = fs::File::options().create_new(true).write(true).open(&wrapper).map_err(|e| e.to_string())?;
    file.write_all(script.as_bytes()).and_then(|_| file.sync_all()).map_err(|e| e.to_string())?;
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    executable = wrapper;
  }
  let relative = executable.strip_prefix(&payload).map_err(|e| e.to_string())?.to_path_buf();
  let receipt = Receipt { version: release.version.clone(), directory: identity, executable: relative.clone() };
  let mut file = fs::File::options().create_new(true).write(true).open(payload.join(".rubbris-resource.json")).map_err(|e| e.to_string())?;
  file.write_all(&serde_json::to_vec_pretty(&receipt).map_err(|e| e.to_string())?).and_then(|_| file.sync_all()).map_err(|e| e.to_string())?;
  installation.commit(&content, &package, &digest, context)?;
  let installed = read_receipt(&root, &installation.destination.join(".rubbris-resource.json"))?;
  // A cancellation before publication leaves the existing selection untouched.
  context.check()?;
  select(plugin_id, resource, &installed)?;
  Ok(installed.executable)
}

fn find_executable(root: &Path, candidates: &[String], context: &TaskContext) -> Result<PathBuf, String>
{
  let canonical = root.canonicalize().map_err(|e| e.to_string())?;
  for candidate in candidates {
    let path = Path::new(candidate);
    if path.components().all(|part| matches!(part, Component::Normal(_))) {
      let path = root.join(path);
      if path.is_file() && path.canonicalize().is_ok_and(|path| path.starts_with(&canonical)) { return Ok(path); }
    }
  }
  let mut queue = vec![(root.to_path_buf(), 0)]; let mut files = vec![]; let mut count = 0;
  while let Some((directory, depth)) = queue.pop() {
    context.check()?;
    for entry in fs::read_dir(directory).map_err(|e| e.to_string())? {
      let entry = entry.map_err(|e| e.to_string())?; count += 1;
      if count > 200_000 { return Err(crate::tr!("Archive exceeds extraction limits")); }
      let kind = entry.file_type().map_err(|e| e.to_string())?;
      if kind.is_dir() && depth < 16 { queue.push((entry.path(), depth + 1)); }
      else if entry.path().is_file() && entry.path().canonicalize().is_ok_and(|path| path.starts_with(&canonical)) { files.push(entry.path()); }
    }
  }
  files.sort();
  for candidate in candidates {
    let name = Path::new(candidate).file_name().and_then(|name| name.to_str());
    if let Some(name) = name
      && let Some(path) = files.iter().find(|path| path.file_name().and_then(|value| value.to_str()).is_some_and(|value| {
        if let Some((prefix, suffix)) = name.split_once('*') { !suffix.contains('*') && value.starts_with(prefix) && value.ends_with(suffix) }
        else { value == name }
      })) { return Ok(path.clone()); }
  }
  // Upstream AppImage filenames usually contain release numbers; the manifest
  // lists the stable emulator binary name instead.
  if let Some(path) = files.iter().find(|path| path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("AppImage"))) { return Ok(path.clone()); }
  Err(crate::tr!("The emulator package contains no supported executable"))
}


fn convert_archive(archive: &Path, target: &Path, context: &TaskContext) -> Result<(), String>
{
  use std::{os::unix::process::CommandExt, process::{Command, Stdio}, thread, time::{Duration, Instant}};
  let mut source = std::ffi::OsString::from("@"); source.push(archive);
  let mut child = Command::new("bsdtar").args([std::ffi::OsStr::new("-cf"), target.as_os_str(), &source])
    .process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()
    .map_err(|error| crate::tr!("Install bsdtar (libarchive) to unpack this emulator package: {error}", error = error))?;
  if let Some(mut errors) = child.stderr.take() {
    let context = context.clone();
    thread::spawn(move || { let mut buffer = [0u8; 4096]; while let Ok(count) = errors.read(&mut buffer) { if count == 0 { break; } context.log(String::from_utf8_lossy(&buffer[..count]).into_owned()); } });
  }
  let started = Instant::now();
  let result = loop {
    if let Err(error) = context.check() { break Err(error); }
    if target.metadata().is_ok_and(|metadata| metadata.len() > 32 * 1024 * 1024 * 1024) { break Err(crate::tr!("Archive exceeds extraction limits")); }
    if started.elapsed() > Duration::from_secs(600) { break Err(crate::tr!("Archive conversion timed out")); }
    match child.try_wait() {
      Ok(Some(status)) => break if status.success() { Ok(()) } else { Err(crate::tr!("Failed to unpack emulator package: {status}", status = status)) },
      Ok(None) => thread::sleep(Duration::from_millis(100)),
      Err(error) => break Err(error.to_string()),
    }
  };
  if result.is_err() { unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL); } }
  let _ = child.wait();
  result
}
