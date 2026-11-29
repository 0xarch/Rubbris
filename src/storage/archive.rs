use std::{fs::{self, File}, io::{Read, Write}, path::{Component, Path, PathBuf}, os::unix::fs::{symlink, PermissionsExt}};
use crate::context::TaskContext;

fn relative(path: &Path) -> Result<PathBuf, String>
{
  if path.components().count() > 64 { return Err("归档路径层级超过 64".into()); }
  let mut result = PathBuf::new();
  for part in path.components()
  {
    match part
    {
      Component::Normal(name) => result.push(name),
      Component::CurDir => {},
      _ => return Err(format!("归档路径无效：{}", path.display())),
    }
  }
  Ok(result)
}

pub fn extract(archive: &Path, url: &str, destination: &Path, context: &TaskContext) -> Result<(), String>
{
  if url.split('?').next().unwrap_or(url).ends_with(".zip") { return extract_zip(archive, destination, context); }
  let file = File::open(archive).map_err(|e| e.to_string())?;
  let suffix = url.split('?').next().unwrap_or(url);
  let reader: Box<dyn Read> = if suffix.ends_with(".tar.gz") || suffix.ends_with(".tgz")
  { Box::new(flate2::read::GzDecoder::new(file)) }
  else if suffix.ends_with(".tar.xz") { Box::new(xz2::read::XzDecoder::new(file)) }
  else if suffix.ends_with(".tar.zst") { Box::new(zstd::stream::read::Decoder::new(file).map_err(|e| e.to_string())?) }
  else if suffix.ends_with(".tar") { Box::new(file) }
  else { return Err("支持 tar、tar.gz、tar.xz、tar.zst 归档".into()); };
  let mut archive = tar::Archive::new(reader);
  let mut links = vec![];
  let mut count = 0u64;
  let mut size = 0u64;
  for entry in archive.entries().map_err(|e| e.to_string())?
  {
    context.check()?;
    let mut entry = entry.map_err(|e| e.to_string())?;
    let path = relative(&entry.path().map_err(|e| e.to_string())?)?;
    if path.as_os_str().is_empty() { continue; }
    count += 1;
    size = size.checked_add(entry.size()).ok_or("归档大小溢出")?;
    if count > 200_000 || size > 32 * 1024 * 1024 * 1024 { return Err("归档超过解压限制".into()); }
    let target = destination.join(&path);
    let kind = entry.header().entry_type();
    if kind.is_dir() { fs::create_dir_all(&target).map_err(|e| e.to_string())?; }
    else if kind.is_file()
    {
      if let Some(parent) = target.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
      let mut output = File::options().write(true).create_new(true).open(&target).map_err(|e| e.to_string())?;
      let mut buffer = [0u8; 65536];
      loop
      {
        context.check()?;
        let length = entry.read(&mut buffer).map_err(|e| e.to_string())?;
        if length == 0 { break; }
        output.write_all(&buffer[..length]).map_err(|e| e.to_string())?;
      }
      let mode = entry.header().mode().map_err(|e| e.to_string())?;
      fs::set_permissions(&target, fs::Permissions::from_mode(if mode & 0o111 != 0 { 0o755 } else { 0o644 })).map_err(|e| e.to_string())?;
    }
    else if kind.is_symlink() || kind.is_hard_link()
    {
      let link = entry.link_name().map_err(|e| e.to_string())?.ok_or("缺失链接目标")?.into_owned();
      if kind.is_symlink()
      {
        let mut resolved = path.parent().unwrap_or(Path::new("")).to_path_buf();
        for part in link.components()
        {
          match part
          {
            Component::Normal(p) => resolved.push(p),
            Component::CurDir => {},
            Component::ParentDir if resolved.pop() => {},
            _ => return Err("归档符号链接越界".into()),
          }
        }
      }
      else { relative(&link)?; }
      links.push((path, link, kind.is_symlink()));
    }
    else { return Err("归档包含不支持的特殊文件".into()); }
    if count.is_multiple_of(100) { context.progress("解压组件", count, None); }
  }
  // Create links last so archive files never traverse a symlink during extraction.
  for (path, _, _) in &links
  {
    if let Some(parent) = destination.join(path).parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
  }
  for (path, link, symbolic) in links
  {
    context.check()?;
    let target = destination.join(path);
    let parent = target.parent().ok_or("链接缺少父目录")?;
    if !parent.canonicalize().map_err(|e| e.to_string())?.starts_with(destination.canonicalize().map_err(|e| e.to_string())?)
    { return Err("链接父目录越界".into()); }
    if symbolic { symlink(link, target).map_err(|e| e.to_string())?; }
    else
    {
      let source = destination.join(link).canonicalize().map_err(|e| e.to_string())?;
      if !source.starts_with(destination.canonicalize().map_err(|e| e.to_string())?) { return Err("硬链接越界".into()); }
      fs::hard_link(source, target).map_err(|e| e.to_string())?;
    }
  }
  if count == 0 { return Err("归档为空".into()); }
  Ok(())
}


fn extract_zip(archive: &Path, destination: &Path, context: &TaskContext) -> Result<(), String>
{
  let mut zip = zip::ZipArchive::new(File::open(archive).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
  if zip.len() > 200_000 { return Err("ZIP 条目超过限制".into()); }
  let mut size = 0u64;
  for index in 0..zip.len() {
    context.check()?; let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
    let name = entry.enclosed_name().ok_or("ZIP 路径越界")?; let path = relative(&name)?; let target = destination.join(path);
    size = size.checked_add(entry.size()).ok_or("ZIP 大小溢出")?; if size > 32 * 1024 * 1024 * 1024 { return Err("ZIP 展开超过限制".into()); }
    let mode = entry.unix_mode().unwrap_or(0o644); if mode & 0o170000 == 0o120000 { return Err("ZIP 符号链接不支持".into()); }
    if entry.is_dir() { fs::create_dir_all(&target).map_err(|e| e.to_string())?; continue; }
    if let Some(parent) = target.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    let mut output = File::options().write(true).create_new(true).open(&target).map_err(|e| e.to_string())?;
    let mut buffer = [0u8; 65536]; loop { context.check()?; let count = entry.read(&mut buffer).map_err(|e| e.to_string())?; if count == 0 { break; } output.write_all(&buffer[..count]).map_err(|e| e.to_string())?; }
    fs::set_permissions(&target,fs::Permissions::from_mode(mode & 0o777)).map_err(|e| e.to_string())?;
  } Ok(())
}
