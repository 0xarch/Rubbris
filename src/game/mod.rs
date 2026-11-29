pub mod script;
pub mod managed;
pub mod persistence;
mod enhancements;
pub mod execution;
pub mod wine;
use std::{collections::BTreeMap, path::PathBuf};
use crate::{process, storage, task::{self, TaskHandle}, types::{GameSettings, LaunchSpec, TaskEvent}, util};

pub fn launch(settings: GameSettings) -> TaskHandle
{
  task::spawn(move |context|
  {
    if !settings.steam_app_id.is_empty()
    {
      let id = settings.steam_app_id.parse::<u32>().ok().filter(|id| *id > 0).ok_or("Steam App ID 无效")?;
      context.log(format!("请求 Steam 启动 App {id}；游戏生命周期由 Steam 管理。\n"));
      context.check()?;
      use std::os::unix::process::CommandExt;
      let mut child = std::process::Command::new(util::executable("steam")?).args(["-applaunch", &id.to_string()])
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .process_group(0).spawn().map_err(|e| format!("Steam 启动请求失败：{e}"))?;
      // Steam may keep the launcher alive for the entire client session.
      // Reap it independently; cancelling Rubbris must not terminate the client.
      std::thread::spawn(move || { let _ = child.wait(); });
      return Ok(format!("已向 Steam 发送 App {id} 启动请求"));
    }
    let spec = prepare(&settings)?;
    for note in &settings.notes { context.log(format!("提示：{note}\n")); }
    context.log(format!("启动：{} {:?}\n", spec.executable.display(), spec.arguments));
    process::run(spec, context)
  })
}

pub fn read_library(database: PathBuf, config: PathBuf, runners: PathBuf) -> TaskHandle
{
  task::spawn(move |context|
  {
    let mut games = storage::read_library(&database, &config, &context)?;
    for game in &mut games
    {
      if game.settings.runner == "wine"
      {
        if game.settings.wine.to_ascii_lowercase().contains("proton") || game.settings.wine == "ge-proton"
        {
          game.settings.wine_options.mode = "umu".into();
          game.settings.wine_options.proton_path = if game.settings.wine == "ge-proton" { "GE-Proton".into() }
            else { game.settings.wine.clone() };
          game.settings.notes.push("Proton 条目已选择 UMU；具体版本须填写 Proton 安装目录，禁止静默切换为最新版本".into());
          continue;
        }
        match crate::runtime::wine_path(&game.settings.wine, &game.settings.custom_wine, &runners)
        {
          Ok(path) => {
            if std::path::Path::new(&path).file_name().is_some_and(|name| name == "umu-run" || name == "umu_run.py")
            {
              game.settings.wine_options.mode = "umu".into(); game.settings.wine_options.umu_program = path.clone();
            }
            game.settings.wine = path;
          },
          Err(error) => game.settings.notes.push(error),
        }
      }
    }
    let count = games.len();
    context.events.send(TaskEvent::Library(games)).map_err(|e| e.to_string())?;
    Ok(format!("已读取 {count} 个已安装游戏；选择条目可载入配置"))
  })
}

pub fn prepare(settings: &GameSettings) -> Result<LaunchSpec, String>
{
  if !crate::types::supports_runner(&settings.runner)
  {
    return Err(format!("不支持 runner：{}；请选择原生程序或标准 Wine", settings.runner));
  }
  let mut environment = settings.environment.clone();
  if !settings.execution.disable_runtime { crate::runtime::apply_environment(&settings.runtime_directory, &mut environment)?;
    if settings.execution.prefer_system_libs { execution::prefer_system_libraries(&mut environment)?; } }
  execution::environment(&settings.execution, &mut environment)?;
  for (key, value) in &environment
  {
    if key.is_empty() || key.contains(['=', '\0']) || value.contains('\0')
    {
      return Err(format!("环境变量无效：{key:?}"));
    }
  }
  let target = util::expand_home(&settings.executable)?;
  if !target.is_absolute() || !target.is_file()
  {
    return Err("游戏程序须为有效的文件绝对路径".into());
  }
  let working_directory = if settings.working_directory.is_empty()
  {
    target.parent().map(PathBuf::from)
  }
  else { Some(util::expand_home(&settings.working_directory)?) };
  if let Some(path) = &working_directory
    && (!path.is_absolute() || !path.is_dir())
  { return Err("工作目录须为有效的绝对路径".into()); }
  let mut arguments = util::arguments(&settings.arguments)?;
  let executable = match settings.runner.as_str()
  {
    "linux" => util::executable(&target.to_string_lossy())?,
    "wine" =>
    {
      let program = wine::prepare(settings, &mut environment)?;
      arguments.insert(0, target.to_string_lossy().into_owned());
      if target.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("msi"))
      { arguments.insert(0, "/i".into()); arguments.insert(0, "msiexec".into()); }
      program
    }
    other => return Err(format!("尚未支持 runner：{other}")),
  };
  let spec = enhancements::apply(LaunchSpec { executable, arguments, working_directory, environment, execution: settings.execution.clone() }, &settings.tools)?;
  execution::wrap(spec)
}

pub fn parse_environment(text: &str) -> Result<BTreeMap<String, String>, String>
{
  text.lines().filter(|line| !line.trim().is_empty()).map(|line|
  {
    let (key, value) = line.split_once('=').ok_or("环境变量请每行填写 KEY=VALUE")?;
    if key.is_empty() || key.contains('\0') || value.contains('\0') { return Err("环境变量名称或值无效".into()); }
    Ok((key.to_string(), value.to_string()))
  }).collect()
}

pub fn scan_runners(runners: String, components: String) -> TaskHandle
{
  task::spawn(move |context| {
    let locations = storage::discovery::locations(&runners, &components)?;
    let found = storage::discovery::scan(locations, &context)?;
    let count = found.len();
    context.events.send(TaskEvent::LocalRunners(found)).map_err(|e| e.to_string())?;
    Ok(format!("发现 {count} 个本机 Wine、Proton 或 UMU 入口"))
  })
}


pub fn categories(text: &str) -> Vec<String>
{
  let mut names = std::collections::BTreeMap::new();
  for name in text.split([',', '，', '\n']).map(str::trim).filter(|name| !name.is_empty())
  { names.entry(name.to_lowercase()).or_insert_with(|| name.to_string()); }
  names.into_values().collect()
}
