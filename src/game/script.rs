use std::{collections::BTreeMap, fs, io::Read, path::{Component, Path, PathBuf}};
use serde_yaml::Value;
use crate::{context::TaskContext, storage, task::{self, TaskHandle}, types::{GameSettings, LibraryGame, TaskEvent}};

fn get<'a>(value: &'a Value, key: &str) -> &'a Value { value.get(key).unwrap_or(&Value::Null) }
fn text(value: &Value) -> Result<&str, String> { value.as_str().ok_or_else(|| crate::tr!("Script field must be text")) }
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
  if value.contains('$') { return Err(crate::tr!("Unsupported script variable: {value}", value = value)); }
  let candidate = PathBuf::from(value); let candidate = if candidate.is_absolute() { candidate } else { root.join(candidate) };
  if candidate.components().any(|part| matches!(part, Component::ParentDir)) || !candidate.starts_with(root) { return Err(crate::tr!("Script path escapes the managed directory")); }
  let mut ancestor = Some(candidate.as_path());
  while let Some(part) = ancestor { if part == root { break; }
    if fs::symlink_metadata(part).is_ok_and(|m| m.file_type().is_symlink()) { return Err(crate::tr!("Script path traverses a symbolic link")); } ancestor = part.parent(); }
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
  if bytes.len() > 8 * 1024 * 1024 { return Err(crate::tr!("Installation script exceeds 8 MiB")); }
  let document: Value = serde_yaml::from_slice(&bytes).map_err(|e| e.to_string())?;
  let document = document.get("results").unwrap_or(&document);
  let document = if let Some(items) = document.as_sequence() { if items.len() != 1 { return Err(crate::tr!("Provide a script containing exactly one installation version")); } &items[0] } else { document };
  let body = document.get("script").unwrap_or(document);
  let runner = get(document, "runner").as_str().or_else(|| get(body, "runner").as_str()).unwrap_or("wine");
  if !matches!(runner, "wine" | "linux") { return Err(crate::tr!("Unsupported script runner: {runner}", runner = runner)); }
  let name = get(document, "name").as_str().or_else(|| get(body, "name").as_str()).map(str::to_string).unwrap_or_else(|| crate::tr!("Script game"));
  let steps = get(body, "installer").as_sequence().ok_or_else(|| crate::tr!("Script is missing the installer list"))?;
  if steps.len() > 1000 { return Err(crate::tr!("Script exceeds the step limit")); }
  // Preflight every command before creating or downloading anything.
  for step in steps {
    let map = step.as_mapping().ok_or_else(|| crate::tr!("Installation steps must be single-command mappings"))?;
    if map.len() != 1 { return Err(crate::tr!("Each step must contain exactly one command")); }
    let (command, data) = map.iter().next().ok_or_else(|| crate::tr!("Empty step"))?;
    match text(command)? {
      "mkdir" | "copy" | "extract" | "execute" | "chmodx" => {},
      "task" if matches!(get(data,"name").as_str(), Some("wineexec" | "wine.wineexec" | "create_prefix" | "wine.create_prefix" | "winetricks" | "wine.winetricks" | "winecfg" | "wine.winecfg")) => {},
      other => return Err(crate::tr!("Unsupported command {other}; the script was not executed", other = other)),
    }
  }
  if runner == "wine"
  {
    let empty = serde_yaml::Mapping::new();
    let options = get(body, "wine").as_mapping().unwrap_or(&empty);
    let game = get(body, "game").as_mapping().unwrap_or(&empty);
    storage::apply_wine_options(&mut settings.wine_options, options, game)?;
    if let Some(version) = options.get("version").and_then(Value::as_str).filter(|v| !v.is_empty())
    {
      settings.wine = version.into();
      settings.custom_wine = options.get("custom_wine_path").and_then(Value::as_str).unwrap_or_default().into();
      settings.wine_options.mode.clear();
      settings.wine_options.proton_path.clear();
      crate::runtime::resolve_wine(&mut settings, Path::new(""), context)?;
    }
  }
  let root = storage::managed::create(context)?.canonicalize().map_err(|e| e.to_string())?;
  let cache = root.join("cache"); fs::create_dir(&cache).map_err(|e| e.to_string())?; fs::write(root.join("installer.yaml"), &bytes).map_err(|e| e.to_string())?;
  let mut vars = BTreeMap::from([("GAMEDIR".into(), root.to_string_lossy().into_owned()), ("CACHE".into(), cache.to_string_lossy().into_owned())]);
  settings.runner = runner.into(); settings.source = "rubbris".into(); settings.managed_directory = root.to_string_lossy().into_owned(); settings.prefix = root.join("prefix").to_string_lossy().into_owned(); settings.working_directory = root.to_string_lossy().into_owned();
  let result = (|| -> Result<(), String> {
    if let Some(files) = get(body,"files").as_sequence() {
      for entry in files {
        context.check()?; let map = entry.as_mapping().ok_or_else(|| crate::tr!("Each files entry must be a mapping"))?;
        for (id, source) in map {
          let id = text(id)?; if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { return Err(crate::tr!("Invalid resource identifier")); }
          let url = source.as_str().or_else(|| get(source,"url").as_str()).ok_or_else(|| crate::tr!("Resource is missing a URL"))?;
          let fallback = if url.starts_with("http") { url.split('?').next().and_then(|url| url.rsplit('/').next()).filter(|name| !name.is_empty()).unwrap_or(id) } else { Path::new(url).file_name().and_then(|name| name.to_str()).unwrap_or(id) };
          let filename = get(source,"filename").as_str().unwrap_or(fallback); let target = path(filename, &cache, &BTreeMap::new())?;
          if let Some(parent) = target.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
          if url.starts_with("https://") || url.starts_with("http://") { crate::net::download(url, &target, get(source,"sha256").as_str(), context)?; }
          else {
            let source = url.strip_prefix("file://").unwrap_or(url); let source = PathBuf::from(source);
            let source = if source.is_absolute() { source } else { file.parent().ok_or_else(|| crate::tr!("Missing script directory"))?.join(source) };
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
      context.check()?; context.progress(&crate::tr!("Running installation script"), index as u64, Some(steps.len() as u64));
      let (command,data) = step.as_mapping().and_then(|m| m.iter().next()).ok_or_else(|| crate::tr!("Invalid step"))?;
      context.log(crate::tr!("Step {number}: {command}\n", number = index + 1, command = text(command)?));
      match text(command)? {
        "mkdir" => fs::create_dir_all(path(text(data)?, &root, &vars)?).map_err(|e| e.to_string())?,
        "copy" => {
          let src = path(text(get(data,"src"))?, &root, &vars)?; let dst = path(text(get(data,"dst"))?, &root, &vars)?;
          let dst = if dst.is_dir() { dst.join(src.file_name().ok_or_else(|| crate::tr!("The source file has no name"))?) } else { dst };
          let dst = path(dst.to_str().ok_or_else(|| crate::tr!("Invalid destination path encoding"))?, &root, &vars)?;
          if let Some(parent) = dst.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; } fs::copy(src,dst).map_err(|e| e.to_string())?;
        }
        "chmodx" => {
          use std::os::unix::fs::PermissionsExt;
          let file = path(text(data)?, &root, &vars)?; let mut mode = fs::metadata(&file).map_err(|e| e.to_string())?.permissions(); mode.set_mode(mode.mode() | 0o100); fs::set_permissions(file, mode).map_err(|e| e.to_string())?;
        }
        "extract" => {
          if get(data,"nested").as_bool() == Some(true) { return Err(crate::tr!("The extract nested option is unsupported")); }
          let src = path(text(data.get("file").or_else(|| data.get("src")).ok_or_else(|| crate::tr!("The extract command is missing file/src"))?)?, &root, &vars)?;
          let dst = path(get(data,"dst").as_str().unwrap_or("$GAMEDIR"), &root, &vars)?;
          fs::create_dir_all(&dst).map_err(|e| e.to_string())?;
          let staging = root.join(format!(".extract-{index}")); fs::create_dir(&staging).map_err(|e| e.to_string())?;
          let format = get(data,"format").as_str();
          let suffix = match format { Some("tgz" | "tar.gz") => "archive.tar.gz", Some("txz" | "tar.xz") => "archive.tar.xz", Some("tar") => "archive.tar", Some("zip") => "archive.zip", Some(other) => return Err(crate::tr!("Unsupported extract format: {other}", other = other)), None => src.to_str().ok_or_else(|| crate::tr!("Invalid archive name"))? };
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
            let (program,args) = values.split_first().ok_or_else(|| crate::tr!("The execute command is empty"))?;
            (substitute(program,&vars)?, args.iter().map(|arg| substitute(arg,&vars)).collect::<Result<Vec<_>,_>>()?)
          } else {
            let program = path(text(get(data,"file"))?,&root,&vars)?.to_string_lossy().into_owned();
            let args = crate::util::arguments(get(data,"args").as_str().unwrap_or(""))?.iter().map(|arg| substitute(arg,&vars)).collect::<Result<Vec<_>,_>>()?; (program,args)
          };
          if data.get("return_code").is_some_and(|value| value.as_str() != Some("0") && value.as_u64() != Some(0)) { return Err(crate::tr!("The execute command only supports successful exit code 0")); }
          if get(data,"terminal").as_bool() == Some(true) { return Err(crate::tr!("The execute terminal option is unsupported")); }
          let working = path(get(data,"working_dir").as_str().unwrap_or("$GAMEDIR"), &root,&vars)?;
          let mut environment = settings.environment.clone();
          if let Some(env) = get(data,"env").as_mapping() { for (key,value) in env { environment.insert(text(key)?.into(),substitute(text(value)?,&vars)?); } }
          crate::process::run(crate::types::LaunchSpec { executable: crate::util::executable(&program)?, arguments: args, working_directory: Some(working), environment, ..Default::default() },context.clone())?;
        }
        "task" => {
          if let Some(prefix) = get(data,"prefix").as_str() { settings.prefix = path(prefix,&root,&vars)?.to_string_lossy().into_owned(); }
          let task = text(get(data, "name"))?.trim_start_matches("wine.");
          let mut step = settings.clone();
          step.runner = "wine".into();
          if let Some(arch) = get(data, "arch").as_str() { step.arch = arch.into(); }
          if let Some(verb) = get(data, "proton_verb").as_str() { step.wine_options.proton_verb = verb.into(); }
          if let Some(env) = get(data, "env").as_mapping()
          {
            for (key, value) in env { step.environment.insert(text(key)?.into(), substitute(text(value)?, &vars)?); }
          }
          let arguments = |key: &str| -> Result<Vec<String>, String> {
            crate::util::arguments(get(data, key).as_str().unwrap_or(""))?.iter()
              .map(|arg| substitute(arg, &vars)).collect()
          };
          match task
          {
            "create_prefix" => {
              let (_, mut env) = super::wine::environment(&step)?;
              super::prefix::prepare(&step, context, &mut env)?;
              settings.arch = step.arch;
            }
            "winetricks" | "winecfg" => {
              let mut args = arguments("app")?;
              args.extend(arguments("args")?);
              if task == "winetricks" && args.is_empty() { return Err(crate::tr!("Winetricks requires a verb in an installation script")); }
              let spec = super::wine::tool_spec(&step, task, args, false, context)?;
              crate::process::run(spec, context.clone())?;
            }
            _ => {
              step.executable = path(text(get(data,"executable"))?, &root, &vars)?.to_string_lossy().into_owned();
              step.arguments = shlex::try_join(arguments("args")?.iter().map(String::as_str)).map_err(|e| e.to_string())?;
              if let Some(cwd) = get(data, "working_dir").as_str() { step.working_directory = path(cwd, &root, &vars)?.to_string_lossy().into_owned(); }
              crate::process::run(super::prepare(&step, context)?, context.clone())?;
            }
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
  result.map(|_| crate::tr!("Script finished; check the game launch configuration"))
}


fn move_contents(source: &Path, destination: &Path, context: &TaskContext) -> Result<(), String>
{
  for entry in fs::read_dir(source).map_err(|e| e.to_string())? {
    context.check()?; let entry = entry.map_err(|e| e.to_string())?; let target = destination.join(entry.file_name());
    if fs::symlink_metadata(&target).is_ok() { return Err(crate::tr!("Extraction destination already exists: {path}", path = target.display())); }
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
    let mut pending: VecDeque<OsString> = candidate.strip_prefix(root).map_err(|_| crate::tr!("Extracted link escapes the managed directory"))?
      .components().map(|part| part.as_os_str().to_owned()).collect();
    let mut current = root.to_path_buf(); let mut links = 0;
    while let Some(part) = pending.pop_front()
    {
      if part == "." { continue; }
      if part == ".."
      {
        if current == root { return Err(crate::tr!("Extracted link escapes the managed directory")); }
        current.pop(); continue;
      }
      current.push(&part);
      let projected = current.strip_prefix(destination).ok().map(|relative| source.join(relative));
      let actual = projected.as_ref().filter(|path| fs::symlink_metadata(path).is_ok()).unwrap_or(&current);
      if fs::symlink_metadata(actual).is_ok_and(|metadata| metadata.file_type().is_symlink())
      {
        links += 1; if links > 40 { return Err(crate::tr!("Extracted link is cyclic or exceeds the depth limit")); }
        let target = fs::read_link(actual).map_err(|e| e.to_string())?;
        current.pop();
        let target = if target.is_absolute()
        {
          current = root.to_path_buf();
          target.strip_prefix(root).map_err(|_| crate::tr!("Extracted link escapes the managed directory"))?.to_path_buf()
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
