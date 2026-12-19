pub mod script;
pub mod managed;
pub mod persistence;
mod enhancements;
pub mod execution;
pub mod wine;
mod prefix;
use std::{collections::BTreeMap, path::PathBuf};
use crate::{process, storage, task::{self, TaskHandle}, types::{GameSettings, LaunchSpec, TaskEvent}, util};

pub fn launch(settings: GameSettings) -> TaskHandle
{
  task::spawn(move |context|
  {
    if settings.provider.is_some() { return crate::plugin::launch(&settings, &context); }
    let mut spec = prepare(&settings, &context)?;
    let _client = if settings.runner == "wine" { wine::start_client(&settings, &mut spec, &context)? } else { None };
    for note in &settings.notes { context.log(crate::tr!("Note: {note}\n", note = note)); }
    context.log(crate::tr!("Launching: {program} {arguments}\n", program = spec.executable.display(), arguments = format!("{:?}", spec.arguments)));
    process::run(spec, context)
  })
}

pub fn read_library(database: PathBuf, config: PathBuf, runners: PathBuf, components: String) -> TaskHandle
{
  task::spawn(move |context|
  {
    let mut games = storage::read_library(&database, &config, &context)?;
    if games.iter().any(|g| g.settings.runner == "wine")
    {
      let locations = storage::discovery::locations(&runners.to_string_lossy(), &components)?;
      let installed = storage::discovery::RunnerDirectories::new(locations, Some(&config), Some(&context))?;
      for game in games.iter_mut().filter(|g| g.settings.runner == "wine" && g.error.is_none())
      {
        context.check()?;
        if let Err(error) = crate::runtime::resolve_installed(&mut game.settings, &installed)
        { game.settings.notes.push(error); }
      }
    }
    let count = games.len();
    context.events.send(TaskEvent::Library(games)).map_err(|e| e.to_string())?;
    Ok(crate::tr!("Loaded {count} installed games; select an entry to load its configuration", count = count))
  })
}

fn base_environment(settings: &GameSettings) -> Result<BTreeMap<String, String>, String>
{
  let mut environment = settings.environment.clone();
  if !settings.execution.disable_runtime && !settings.execution.use_sniper_runtime
  {
    crate::runtime::apply_environment(&settings.runtime_directory, &mut environment)?;
    if settings.execution.prefer_system_libs { execution::prefer_system_libraries(&mut environment)?; }
  }
  execution::environment(&settings.execution, &mut environment)?;
  for (key, value) in &environment
  {
    if key.is_empty() || key.contains(['=', '\0']) || value.contains('\0')
    {
      return Err(crate::tr!("Invalid environment variable: {key}", key = format!("{:?}", key)));
    }
  }
  Ok(environment)
}

pub fn prepare(settings: &GameSettings, context: &crate::context::TaskContext) -> Result<LaunchSpec, String>
{
  if !crate::types::supports_runner(&settings.runner)
  {
    return Err(crate::tr!("Unsupported runner: {runner}; select a native application or standard Wine", runner = settings.runner));
  }
  let sniper = execution::sniper(&settings.execution)?;
  let mut fallback;
  let settings = if settings.execution.use_sniper_runtime && sniper.is_none()
  {
    context.log(crate::tr!("Sniper is unavailable. Using the regular runtime.\n"));
    fallback = settings.clone();
    fallback.execution.use_sniper_runtime = false;
    &fallback
  }
  else { settings };
  let wine_game = settings.runner == "wine";
  let resolve = if wine_game { wine::path } else { util::expand_home };
  let target = resolve(&settings.executable)?;
  if !target.is_absolute() || !target.is_file()
  { return Err(crate::tr!("Game executable must be a valid absolute file path")); }
  let working_directory = if settings.working_directory.is_empty() { target.parent().map(PathBuf::from) }
    else { Some(resolve(&settings.working_directory)?) };
  if let Some(path) = &working_directory && (!path.is_absolute() || !path.is_dir())
  { return Err(crate::tr!("Working directory must be a valid absolute path")); }
  let mut arguments = util::arguments(&settings.arguments)?;
  let (executable, environment) = if wine_game
  {
    arguments = wine::arguments(&target, working_directory.as_deref(), arguments);
    wine::launch_environment(settings)?
  }
  else { (util::executable(&target.to_string_lossy())?, base_environment(settings)?) };
  let spec = LaunchSpec { executable, arguments, working_directory, environment, execution: settings.execution.clone() };
  let spec = enhancements::apply(execution::with_sniper(spec, sniper), &settings.tools)?;
  let mut spec = execution::wrap(spec)?;
  if wine_game { prefix::prepare(settings, context, &mut spec.environment)?; }
  Ok(spec)
}

pub fn parse_environment(text: &str) -> Result<BTreeMap<String, String>, String>
{
  text.lines().filter(|line| !line.trim().is_empty()).map(|line|
  {
    let (key, value) = line.split_once('=').ok_or_else(|| crate::tr!("Enter one KEY=VALUE environment variable per line"))?;
    if key.is_empty() || key.contains('\0') || value.contains('\0') { return Err(crate::tr!("Invalid environment variable name or value")); }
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
    Ok(crate::tr!("Found {count} local Wine, Proton or UMU launchers", count = count))
  })
}


pub fn categories(text: &str) -> Vec<String>
{
  let mut names = std::collections::BTreeMap::new();
  for name in text.split([',', '，', '\n']).map(str::trim).filter(|name| !name.is_empty())
  { names.entry(name.to_lowercase()).or_insert_with(|| name.to_string()); }
  names.into_values().collect()
}

// Plugin managed sessions use the same host tools and process lifecycle.
pub fn prepare_plugin(mut spec: LaunchSpec, settings: &GameSettings) -> Result<LaunchSpec, String>
{
  let mut environment=settings.environment.clone();environment.extend(spec.environment);
  let sniper = execution::sniper(&settings.execution)?;
  if !settings.execution.disable_runtime && sniper.is_none() {crate::runtime::apply_environment(&settings.runtime_directory,&mut environment)?;}
  spec.environment=environment;
  execution::wrap(enhancements::apply(execution::with_sniper(spec, sniper),&settings.tools)?)
}

/// Move to a stable target position. The persisted library vector is the order;
/// filtered views only choose the two endpoints and never rewrite hidden items.
pub fn reorder(games:&mut Vec<crate::types::LibraryGame>,source:&str,target:&str)->Option<(usize,usize)>
{
  if source==target {return None;}
  let from=games.iter().position(|game|game.settings.game_id==source)?;
  let to=games.iter().position(|game|game.settings.game_id==target)?;
  let game=games.remove(from);
  games.insert(to,game);Some((from,to))
}
