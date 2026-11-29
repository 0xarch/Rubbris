use std::{collections::BTreeMap, fs, io::Read, path::{Component, Path, PathBuf}};
use serde_yaml::Value;
use crate::{context::TaskContext, storage, task::{self, TaskHandle}, types::{GameSettings, LibraryGame, TaskEvent}};

fn get<'a>(value: &'a Value, key: &str) -> &'a Value { value.get(key).unwrap_or(&Value::Null) }
fn text(value: &Value) -> Result<&str, String> { value.as_str().ok_or_else(|| "脚本字段须为文本".into()) }
fn substitute(value: &str, vars: &BTreeMap<String, String>) -> Result<String, String>
{
  let mut result = vars.get(value).cloned().unwrap_or_else(|| value.into());
  let mut ordered: Vec<_> = vars.iter().collect(); ordered.sort_by_key(|(name,_)| std::cmp::Reverse(name.len()));
  for (name, replacement) in ordered { result = result.replace(&format!("${name}"), replacement); }
  Ok(result)
}
fn path(value: &str, root: &Path, vars: &BTreeMap<String, String>) -> Result<PathBuf, String>
{
  let mut value = vars.get(value).cloned().unwrap_or_else(|| value.to_string());
  let mut ordered: Vec<_> = vars.iter().collect(); ordered.sort_by_key(|(name,_)| std::cmp::Reverse(name.len()));
  for (name, replacement) in ordered { value = value.replace(&format!("${name}"), replacement); }
  if value.contains('$') { return Err(format!("未支持的脚本变量：{value}")); }
  let candidate = PathBuf::from(value); let candidate = if candidate.is_absolute() { candidate } else { root.join(candidate) };
  if candidate.components().any(|part| matches!(part, Component::ParentDir)) || !candidate.starts_with(root) { return Err("脚本路径超出托管目录".into()); }
  let mut ancestor = Some(candidate.as_path());
  while let Some(part) = ancestor { if part == root { break; }
    if fs::symlink_metadata(part).is_ok_and(|m| m.file_type().is_symlink()) { return Err("脚本路径经过符号链接".into()); } ancestor = part.parent(); }
  Ok(candidate)
}

pub fn install(file: String, settings: GameSettings) -> TaskHandle
{
  task::spawn(move |context| run(&file, settings, &context))
}

fn run(file: &str, mut settings: GameSettings, context: &TaskContext) -> Result<String, String>
{
  let file = crate::util::expand_home(file)?;
  let mut bytes = Vec::new(); fs::File::open(&file).map_err(|e| e.to_string())?.take(8 * 1024 * 1024 + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
  if bytes.len() > 8 * 1024 * 1024 { return Err("安装脚本超过 8 MiB".into()); }
  let document: Value = serde_yaml::from_slice(&bytes).map_err(|e| e.to_string())?;
  let document = document.get("results").unwrap_or(&document);
  let document = if let Some(items) = document.as_sequence() { if items.len() != 1 { return Err("请提供只包含一个安装版本的脚本".into()); } &items[0] } else { document };
  let body = document.get("script").unwrap_or(document);
  let runner = get(document, "runner").as_str().or_else(|| get(body, "runner").as_str()).unwrap_or("wine");
  if !matches!(runner, "wine" | "linux") { return Err(format!("不支持脚本运行器：{runner}")); }
  let name = get(document, "name").as_str().or_else(|| get(body, "name").as_str()).unwrap_or("脚本游戏").to_string();
  let steps = get(body, "installer").as_sequence().ok_or("脚本缺少 installer 列表")?;
  if steps.len() > 1000 { return Err("脚本步骤超过限制".into()); }
  // Preflight every command before creating or downloading anything.
  for step in steps {
    let map = step.as_mapping().ok_or("安装步骤须为单指令映射")?;
    if map.len() != 1 { return Err("每个步骤只能包含一个指令".into()); }
    let (command, data) = map.iter().next().ok_or("空步骤")?;
    match text(command)? {
      "mkdir" | "copy" | "extract" | "execute" | "chmodx" => {},
      "task" if matches!(get(data,"name").as_str(), Some("wineexec" | "wine.wineexec" | "create_prefix" | "wine.create_prefix")) => {},
      other => return Err(format!("尚不支持指令 {other}，脚本未执行")),
    }
  }
  let root = storage::managed::create(context)?.canonicalize().map_err(|e| e.to_string())?;
  let cache = root.join("cache"); fs::create_dir(&cache).map_err(|e| e.to_string())?; fs::write(root.join("installer.yaml"), &bytes).map_err(|e| e.to_string())?;
  let mut vars = BTreeMap::from([("GAMEDIR".into(), root.to_string_lossy().into_owned()), ("CACHE".into(), cache.to_string_lossy().into_owned())]);
  settings.runner = runner.into(); settings.source = "rubbris".into(); settings.managed_directory = root.to_string_lossy().into_owned(); settings.prefix = root.join("prefix").to_string_lossy().into_owned(); settings.working_directory = root.to_string_lossy().into_owned();
  let result = (|| -> Result<(), String> {
    if let Some(files) = get(body,"files").as_sequence() {
      for entry in files {
        context.check()?; let map = entry.as_mapping().ok_or("files 条目须为映射")?;
        for (id, source) in map {
          let id = text(id)?; if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { return Err("资源标识无效".into()); }
          let url = source.as_str().or_else(|| get(source,"url").as_str()).ok_or("资源缺少 url")?;
          let fallback = if url.starts_with("http") { url.split('?').next().and_then(|url| url.rsplit('/').next()).filter(|name| !name.is_empty()).unwrap_or(id) } else { Path::new(url).file_name().and_then(|name| name.to_str()).unwrap_or(id) };
          let filename = get(source,"filename").as_str().unwrap_or(fallback); let target = path(filename, &cache, &BTreeMap::new())?;
          if let Some(parent) = target.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
          if url.starts_with("https://") || url.starts_with("http://") { crate::net::download(url, &target, get(source,"sha256").as_str(), context)?; }
          else {
            let source = url.strip_prefix("file://").unwrap_or(url); let source = PathBuf::from(source);
            let source = if source.is_absolute() { source } else { file.parent().ok_or("脚本目录缺失")?.join(source) };
            fs::copy(source, &target).map_err(|e| e.to_string())?;
          }
          vars.insert(id.into(), target.to_string_lossy().into_owned());
        }
      }
    }
    let game = get(body,"game");
    if let Some(prefix) = get(game,"prefix").as_str() { settings.prefix = path(prefix, &root, &vars)?.to_string_lossy().into_owned(); }
    if let Some(arch) = get(game,"arch").as_str() { settings.arch = arch.into(); }
    for (index, step) in steps.iter().enumerate() {
      context.check()?; context.progress("执行安装脚本", index as u64, Some(steps.len() as u64));
      let (command,data) = step.as_mapping().and_then(|m| m.iter().next()).ok_or("无效步骤")?;
      context.log(format!("步骤 {}：{}\n",index+1,text(command)?));
      match text(command)? {
        "mkdir" => fs::create_dir_all(path(text(data)?, &root, &vars)?).map_err(|e| e.to_string())?,
        "copy" => {
          let src = path(text(get(data,"src"))?, &root, &vars)?; let dst = path(text(get(data,"dst"))?, &root, &vars)?;
          let dst = if dst.is_dir() { dst.join(src.file_name().ok_or("源文件无名称")?) } else { dst };
          let dst = path(dst.to_str().ok_or("目标路径编码无效")?, &root, &vars)?;
          if let Some(parent) = dst.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; } fs::copy(src,dst).map_err(|e| e.to_string())?;
        }
        "chmodx" => {
          use std::os::unix::fs::PermissionsExt;
          let file = path(text(data)?, &root, &vars)?; let mut mode = fs::metadata(&file).map_err(|e| e.to_string())?.permissions(); mode.set_mode(mode.mode() | 0o100); fs::set_permissions(file, mode).map_err(|e| e.to_string())?;
        }
        "extract" => {
          if get(data,"nested").as_bool() == Some(true) { return Err("extract nested 暂不支持".into()); }
          let src = path(text(data.get("file").or_else(|| data.get("src")).ok_or("extract 缺少 file/src")?)?, &root, &vars)?;
          let dst = path(get(data,"dst").as_str().unwrap_or("$GAMEDIR"), &root, &vars)?;
          fs::create_dir_all(&dst).map_err(|e| e.to_string())?;
          let staging = root.join(format!(".extract-{index}")); fs::create_dir(&staging).map_err(|e| e.to_string())?;
          let format = get(data,"format").as_str();
          let suffix = match format { Some("tgz" | "tar.gz") => "archive.tar.gz", Some("txz" | "tar.xz") => "archive.tar.xz", Some("tar") => "archive.tar", Some("zip") => "archive.zip", Some(other) => return Err(format!("extract 不支持格式：{other}")), None => src.to_str().ok_or("归档名称无效")? };
          storage::archive::extract(&src, suffix, &staging, context)?;
          let entries: Vec<_> = fs::read_dir(&staging).map_err(|e| e.to_string())?.collect::<Result<_,_>>().map_err(|e| e.to_string())?;
          let source = if data.get("nomerge").is_none() && entries.len() == 1 && entries[0].file_type().map_err(|e| e.to_string())?.is_dir() { entries[0].path() } else { staging.clone() };
          validate_moved_links(&source, &dst, &root, context)?;
          move_contents(&source, &dst, context)?;
        }
        "execute" => {
          let raw = data.as_str().or_else(|| get(data,"command").as_str());
          let (program,args) = if let Some(command) = raw {
            let mut values = crate::util::arguments(command)?;
            values.extend(crate::util::arguments(get(data,"args").as_str().unwrap_or(""))?);
            let (program,args) = values.split_first().ok_or("execute 命令为空")?;
            (substitute(program,&vars)?, args.iter().map(|arg| substitute(arg,&vars)).collect::<Result<Vec<_>,_>>()?)
          } else {
            let program = path(text(get(data,"file"))?,&root,&vars)?.to_string_lossy().into_owned();
            let args = crate::util::arguments(get(data,"args").as_str().unwrap_or(""))?.iter().map(|arg| substitute(arg,&vars)).collect::<Result<Vec<_>,_>>()?; (program,args)
          };
          if data.get("return_code").is_some_and(|value| value.as_str() != Some("0") && value.as_u64() != Some(0)) { return Err("execute 目前只支持成功退出码 0".into()); }
          if get(data,"terminal").as_bool() == Some(true) { return Err("execute terminal 暂不支持".into()); }
          let working = path(get(data,"working_dir").as_str().unwrap_or("$GAMEDIR"), &root,&vars)?;
          let mut environment = settings.environment.clone();
          if let Some(env) = get(data,"env").as_mapping() { for (key,value) in env { environment.insert(text(key)?.into(),substitute(text(value)?,&vars)?); } }
          crate::process::run(crate::types::LaunchSpec { executable: crate::util::executable(&program)?, arguments: args, working_directory: Some(working), environment, ..Default::default() },context.clone())?;
        }
        "task" => {
          if let Some(prefix) = get(data,"prefix").as_str() { settings.prefix = path(prefix,&root,&vars)?.to_string_lossy().into_owned(); }
          if get(data,"name").as_str().is_some_and(|s| s.ends_with("create_prefix")) {
            if settings.wine_options.mode == "umu" { return Err("Proton prefix 由 UMU 首次运行初始化，不支持独立 create_prefix 步骤".into()); }
            let mut environment = settings.environment.clone(); let program = super::wine::prepare(&settings,&mut environment)?;
            crate::process::run(crate::types::LaunchSpec { executable: program, arguments: vec!["wineboot".into(),"-u".into()], environment, ..Default::default() },context.clone())?;
          } else {
            settings.executable = path(text(get(data,"executable"))?,&root,&vars)?.to_string_lossy().into_owned();
            settings.arguments = crate::util::arguments(get(data,"args").as_str().unwrap_or(""))?.iter().map(|arg| substitute(arg,&vars).and_then(|value| shlex::try_quote(&value).map(|value| value.into_owned()).map_err(|e| e.to_string()))).collect::<Result<Vec<_>,_>>()?.join(" ");
            crate::process::run(super::prepare(&settings)?,context.clone())?;
          }
        }
        _ => unreachable!(),
      }
    }
    settings.arguments = get(game,"args").as_str().unwrap_or("").into();
    settings.executable = get(game,"exe").as_str().map(|exe| path(exe,&root,&vars)).transpose()?.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(); Ok(())
  })();
  if result.is_err() { settings.executable.clear(); }
  context.events.send(TaskEvent::GameDraft(Box::new(LibraryGame { name, settings, error: None }))).map_err(|e| e.to_string())?;
  result.map(|_| "脚本执行结束，请核对游戏启动配置".into())
}


fn move_contents(source: &Path, destination: &Path, context: &TaskContext) -> Result<(), String>
{
  for entry in fs::read_dir(source).map_err(|e| e.to_string())? {
    context.check()?; let entry = entry.map_err(|e| e.to_string())?; let target = destination.join(entry.file_name());
    if fs::symlink_metadata(&target).is_ok() { return Err(format!("解压目标已存在：{}", target.display())); }
    fs::rename(entry.path(),target).map_err(|e| e.to_string())?;
  } Ok(())
}


// Resolve links against their projected location before moving any archive entry.
// Relative links can change meaning when the archive's top directory is flattened.
fn validate_moved_links(source: &Path, destination: &Path, root: &Path, context: &TaskContext) -> Result<(), String>
{
  fn resolve(candidate: &Path, source: &Path, destination: &Path, root: &Path) -> Result<(), String>
  {
    use std::{collections::VecDeque, ffi::OsString};
    let mut pending: VecDeque<OsString> = candidate.strip_prefix(root).map_err(|_| "解压链接超出托管目录")?
      .components().map(|part| part.as_os_str().to_owned()).collect();
    let mut current = root.to_path_buf(); let mut links = 0;
    while let Some(part) = pending.pop_front()
    {
      if part == "." { continue; }
      if part == ".."
      {
        if current == root { return Err("解压链接超出托管目录".into()); }
        current.pop(); continue;
      }
      current.push(&part);
      let projected = current.strip_prefix(destination).ok().map(|relative| source.join(relative));
      let actual = projected.as_ref().filter(|path| fs::symlink_metadata(path).is_ok()).unwrap_or(&current);
      if fs::symlink_metadata(actual).is_ok_and(|metadata| metadata.file_type().is_symlink())
      {
        links += 1; if links > 40 { return Err("解压链接形成循环或层级过深".into()); }
        let target = fs::read_link(actual).map_err(|e| e.to_string())?;
        current.pop();
        let target = if target.is_absolute()
        {
          current = root.to_path_buf();
          target.strip_prefix(root).map_err(|_| "解压链接超出托管目录")?.to_path_buf()
        } else { target };
        for part in target.components().rev() { pending.push_front(part.as_os_str().to_owned()); }
      }
    }
    Ok(())
  }
  fn visit(directory: &Path, source: &Path, destination: &Path, root: &Path, context: &TaskContext) -> Result<(), String>
  {
    for entry in fs::read_dir(directory).map_err(|e| e.to_string())?
    {
      context.check()?; let entry = entry.map_err(|e| e.to_string())?;
      let kind = entry.file_type().map_err(|e| e.to_string())?;
      if kind.is_symlink()
      {
        let relative = entry.path().strip_prefix(source).map_err(|e| e.to_string())?.to_path_buf();
        resolve(&destination.join(relative), source, destination, root)?;
      }
      else if kind.is_dir() { visit(&entry.path(), source, destination, root, context)?; }
    }
    Ok(())
  }
  visit(source, source, destination, root, context)
}
