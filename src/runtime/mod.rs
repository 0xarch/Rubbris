use std::path::{Component, Path};

pub fn wine_path(version: &str, custom: &str, runners: &Path) -> Result<String, String>
{
  let lower = version.to_ascii_lowercase();
  if lower.contains("proton") || lower.contains("umu")
  {
    return Err("此条目使用 Proton/UMU；0.2.0 支持标准 Wine，请手动选择兼容的 Wine 与 prefix".into());
  }
  match version
  {
    "" => Err("Lutris 未显式指定 Wine 版本，请在 Wine 程序栏选择版本，避免隐式切换 prefix".into()),
    "system" | "System" | "System wine" => Ok("wine".into()),
    "System wine64" => Ok("wine64".into()),
    "custom" => if custom.is_empty() { Err("缺少 custom_wine_path".into()) } else { Ok(custom.into()) },
    _ =>
    {
      if Path::new(version).components().count() != 1 || !matches!(Path::new(version).components().next(), Some(Component::Normal(_)))
      {
        return Err("Wine 版本名称无效".into());
      }
      Ok(runners.join("wine").join(version).join("bin/wine").to_string_lossy().into_owned())
    }
  }
}

use crate::{context::TaskContext, net, storage, task::{self, TaskHandle}, types::{ComponentRelease, TaskEvent}};
use std::path::PathBuf;

pub fn refresh(source: String) -> TaskHandle
{
  task::spawn(move |context|
  {
    let releases = catalog(&source, &context)?;
    let count = releases.len();
    context.events.send(TaskEvent::Catalog(releases)).map_err(|e| e.to_string())?;
    Ok(format!("已获取 {count} 个组件版本"))
  })
}

pub fn catalog(source: &str, context: &TaskContext) -> Result<Vec<ComponentRelease>, String>
{
  context.check()?;
  if source == "lutris-runtime"
  {
    let metadata = net::json("https://lutris.net/api/runtimes/versions", context)?;
    let runtimes = metadata["runtimes"].as_object().ok_or("Lutris 运行时目录格式错误")?;
    let mut result = vec![];
    for (name, data) in runtimes
    {
      // Platform integrations, Proton and launch helpers are outside this milestone.
      if !["Ubuntu-18.04-i686", "Ubuntu-18.04-x86_64", "d3d_extras", "dxvk-nvapi", "gamecontrollerdb"].contains(&name.as_str()) { continue; }
      let Some(url) = data["url"].as_str().filter(|s| !s.is_empty()) else { continue; };
      result.push(ComponentRelease { name: name.clone(), version: data["created_at"].as_str().unwrap_or("unknown").replace(':', "-"),
        url: url.into(), sha256: None, kind: "runtime".into() });
    }
    return Ok(result);
  }
  let (repository, name) = match source
  {
    "dxvk" => ("doitsujin/dxvk", "dxvk"),
    "vkd3d" => ("HansKristian-Work/vkd3d-proton", "vkd3d"),
    "wine" => ("lutris/wine", "wine"),
    "proton" => ("GloriousEggroll/proton-ge-custom", "proton"),
    "umu" => ("Open-Wine-Components/umu-launcher", "umu"),
    _ => return Err("未知组件源".into()),
  };
  let metadata = net::json(&format!("https://api.github.com/repos/{repository}/releases?per_page=5"), context)?;
  let releases = metadata.as_array().ok_or("GitHub 发布目录格式错误")?;
  let mut result = vec![];
  for release in releases
  {
    if release["draft"].as_bool() == Some(true) || release["prerelease"].as_bool() == Some(true) { continue; }
    let Some(assets) = release["assets"].as_array() else { continue; };
    for asset in assets
    {
      let filename = asset["name"].as_str().unwrap_or("");
      if ![".tar.gz", ".tar.xz", ".tar.zst", ".tar"].iter().any(|suffix| filename.ends_with(suffix)) { continue; }
      if source == "proton" && (!filename.contains("x86_64") || !filename.ends_with(".tar.gz")) { continue; }
      if source == "umu" && !filename.contains("zipapp") { continue; }
      if source == "wine" && !filename.ends_with("x86_64.tar.xz") { continue; }
      let Some(url) = asset["browser_download_url"].as_str() else { continue; };
      // Assets in the same release can be distinct Wine variants.
      let version = if source == "wine" { filename.trim_end_matches(".tar.xz").to_string() }
        else { release["tag_name"].as_str().unwrap_or(filename).into() };
      let sha256 = asset["digest"].as_str().and_then(|s| s.strip_prefix("sha256:")).map(str::to_string);
      result.push(ComponentRelease { name: name.into(), version, url: url.into(), sha256, kind: name.into() });
    }
  }
  Ok(result)
}

pub fn install(release: ComponentRelease, root: PathBuf) -> TaskHandle
{
  task::spawn(move |context|
  {
    let destination = install_release(&release, &root, &context)?;
    context.events.send(TaskEvent::Installed { kind: release.kind.clone(), path: destination.clone() }).map_err(|e| e.to_string())?;
    Ok(format!("已安装 {} {}：{}", release.name, release.version, destination.display()))
  })
}

pub fn install_release(release: &ComponentRelease, root: &Path, context: &TaskContext) -> Result<PathBuf, String>
{
  context.check()?;
  let installation = storage::components::Installation::new(root, release)?;
  if installation.is_installed(release)?
  {
    context.log("该版本已安装，跳过下载\n".into());
    return Ok(installation.destination.clone());
  }
  let work = installation.workspace()?;
  let archive = work.path().join("download.part");
  if release.sha256.is_none() { context.log("上游未提供 SHA-256；通过 HTTPS 下载并记录本地摘要\n".into()); }
  let mut downloaded = None;
  for attempt in 0..3
  {
    context.check()?;
    let attempt_path = archive.with_extension(format!("part-{attempt}"));
    match net::download(&release.url, &attempt_path, release.sha256.as_deref(), context)
    {
      Ok(digest) => { downloaded = Some((attempt_path, digest)); break; }
      Err(error) =>
      {
        context.check()?;
        if attempt == 2 { return Err(error); }
        context.log(format!("下载失败，重新尝试（{}/3）：{error}\n", attempt + 2));
        for _ in 0..10 { context.check()?; std::thread::sleep(std::time::Duration::from_millis(100)); }
      }
    }
  }
  let (archive, digest) = downloaded.ok_or("下载未完成")?;
  context.check()?;
  let content = work.path().join("content");
  std::fs::create_dir(&content).map_err(|e| e.to_string())?;
  storage::archive::extract(&archive, &release.url, &content, context)?;
  context.check()?;
  installation.commit(&content, release, &digest, context)?;
  Ok(installation.destination.clone())
}

pub fn apply_environment(directory: &str, environment: &mut std::collections::BTreeMap<String, String>) -> Result<(), String>
{
  if directory.is_empty() { return Ok(()); }
  let path = crate::util::expand_home(directory)?;
  if !path.is_absolute() || !path.is_dir() { return Err("运行时目录须为有效的绝对路径".into()); }
  let mut libraries = vec![];
  // Lutris Ubuntu runtime archives place shared libraries directly at their root.
  let has_libraries = std::fs::read_dir(&path).map_err(|e| e.to_string())?.flatten().any(|entry|
    entry.file_name().to_string_lossy().contains(".so") && entry.path().is_file());
  if has_libraries { libraries.push(path.clone()); }
  for suffix in ["lib", "lib64", "usr/lib", "usr/lib64", "lib/x86_64-linux-gnu", "lib/i386-linux-gnu"]
  {
    let candidate = path.join(suffix);
    if candidate.is_dir() { libraries.push(candidate); }
  }
  if libraries.is_empty() { return Err("运行时目录中没有共享库或受支持的库目录（lib、lib64、usr/lib 等）".into()); }
  let inherited = environment.get("LD_LIBRARY_PATH").cloned().or_else(|| std::env::var("LD_LIBRARY_PATH").ok());
  if let Some(value) = inherited { libraries.extend(std::env::split_paths(&value)); }
  let value = std::env::join_paths(libraries).map_err(|e| e.to_string())?;
  environment.insert("LD_LIBRARY_PATH".into(), value.to_string_lossy().into_owned());
  Ok(())
}
