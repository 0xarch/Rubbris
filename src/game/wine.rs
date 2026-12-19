use std::{collections::BTreeMap, path::{Path, PathBuf}};
use crate::{context::TaskContext, process, types::{GameSettings, LaunchSpec}, util};

pub fn launch_environment(settings: &GameSettings) -> Result<(PathBuf, BTreeMap<String, String>), String>
{
  let mut env = super::base_environment(settings)?;
  let program = util::wine::prepare(settings, &mut env)?;
  Ok((program, env))
}

// Helper programs run on the host, outside the game's Sniper wrapper.
pub fn environment(settings: &GameSettings) -> Result<(PathBuf, BTreeMap<String, String>), String>
{
  if !settings.execution.use_sniper_runtime { return launch_environment(settings); }
  let mut host = settings.clone();
  host.execution.use_sniper_runtime = false;
  launch_environment(&host)
}

// Windows paths in Lutris configurations may use different casing or separators.
// Prefer an exact existing Unix path, and never choose between ambiguous matches.
pub fn path(value: &str) -> Result<PathBuf, String>
{
  let expanded = util::expand_home(value)?;
  if expanded.exists() { return Ok(expanded); }
  let candidate = util::expand_home(&value.replace('\\', "/"))?;
  if !candidate.is_absolute() { return Ok(candidate); }
  let mut resolved = PathBuf::new();
  for part in candidate.components()
  {
    let next = resolved.join(part);
    if next.exists() { resolved = next; continue; }
    let Ok(entries) = std::fs::read_dir(&resolved) else { return Ok(candidate); };
    let mut matches = entries.flatten().filter(|e| e.file_name().eq_ignore_ascii_case(part.as_os_str()));
    let Some(entry) = matches.next() else { return Ok(candidate); };
    if matches.next().is_some() { return Ok(candidate); }
    resolved = entry.path();
  }
  Ok(resolved)
}

pub fn arguments(target: &Path, cwd: Option<&Path>, mut args: Vec<String>) -> Vec<String>
{
  let mut name = target;
  let mut result = match target.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase().as_str()
  {
    "msi" => vec!["msiexec".into(), "/i".into()],
    "bat" | "cmd" => {
      if target.parent() == cwd && let Some(file) = target.file_name() { name = Path::new(file); }
      vec!["cmd".into(), "/C".into()]
    }
    "lnk" => vec!["start".into(), "/unix".into()],
    _ => Vec::new(),
  };
  result.push(name.to_string_lossy().into_owned());
  result.append(&mut args);
  result
}

fn winetricks(settings: &GameSettings) -> Result<PathBuf, String>
{
  if !settings.wine_options.system_winetricks
    && let Some(root) = util::wine::runtime_dir(settings, "winetricks")
    && let Ok(path) = util::executable(&root.join("winetricks").to_string_lossy())
  { return Ok(path); }
  util::executable("winetricks")
}

fn shell(settings: &GameSettings, program: &Path, mut env: BTreeMap<String, String>, umu: bool) -> Result<LaunchSpec, String>
{
  let app = &settings.execution.terminal_app;
  let (terminal, mut args) = if app.is_empty()
  {
    let terminal = ["x-terminal-emulator", "foot", "kitty", "konsole", "alacritty", "xterm"]
      .into_iter().find_map(|app| util::executable(app).ok()).ok_or_else(|| crate::tr!("Configure a terminal application first"))?;
    (terminal, Vec::new())
  }
  else { super::execution::command(app)? };
  let name = terminal.file_name().and_then(|s| s.to_str()).unwrap_or("");
  if name == "konsole" { args.push("--separate".into()); }
  args.push(if matches!(name, "gnome-terminal" | "kgx" | "ptyxis") { "--" } else { "-e" }.into());
  args.extend(["bash".into(), "-i".into()]);
  if let Some(bin) = program.parent()
  {
    let inherited = env.get("PATH").cloned().or_else(|| std::env::var("PATH").ok()).unwrap_or_default();
    let paths = std::iter::once(bin.to_owned()).chain(std::env::split_paths(&inherited));
    env.insert("PATH".into(), std::env::join_paths(paths).map_err(|e| e.to_string())?.to_string_lossy().into_owned());
  }
  if umu
  {
    // Use the selected launcher even if another umu-run is on PATH.
    env.insert("RUBBRIS_UMU".into(), program.to_string_lossy().into_owned());
    for tool in ["wine", "winecfg", "regedit", "wineboot", "wineserver", "winetricks"]
    {
      let verb = if tool == "wine" { "" } else { tool };
      env.insert(format!("BASH_FUNC_{tool}%%"), format!(r#"() {{ "$RUBBRIS_UMU" {verb} "$@"; }}"#));
    }
  }
  let cwd = PathBuf::from(&env["WINEPREFIX"]);
  Ok(LaunchSpec { executable: terminal, arguments: args, working_directory: Some(cwd), environment: env, ..Default::default() })
}

pub fn tool_spec(settings: &GameSettings, tool: &str, mut extra: Vec<String>, shared: bool, context: &TaskContext) -> Result<LaunchSpec, String>
{
  let (wine, mut env) = environment(settings)?;
  let umu = util::wine::uses_umu(settings);
  if !shared { super::prefix::prepare(settings, context, &mut env)?; }
  else if umu { env.insert("PROTON_VERB".into(), "runinprefix".into()); }
  if tool == "wineshell" { return shell(settings, &wine, env, umu); }
  let mut arguments = Vec::new();
  let executable = match tool
  {
    "winetricks" if !umu => winetricks(settings)?,
    "winecfg" | "regedit" | "wineconsole" | "control" | "taskmgr" | "winetricks" => {
      arguments.push(tool.into());
      wine
    }
    _ => return Err(crate::tr!("Unknown Wine tool")),
  };
  arguments.append(&mut extra);
  Ok(LaunchSpec { executable, arguments, environment: env, ..Default::default() })
}

pub fn utility(settings: GameSettings, tool: String, shared: bool) -> crate::task::TaskHandle
{
  crate::task::spawn(move |context| {
    let extra = if tool == "winetricks" { vec!["--gui".into()] } else { Vec::new() };
    let spec = tool_spec(&settings, &tool, extra, shared, &context)?;
    process::run(spec, context)
  })
}

// A client may remain open for the lifetime of the game. Keep its guard alive
// through the game session so cancellation also cleans up the client we started.
pub fn start_client(settings: &GameSettings, spec: &mut LaunchSpec, context: &TaskContext) -> Result<Option<process::Hook>, String>
{
  let value = &settings.wine_options.client_exe;
  if value.is_empty() { return Ok(None); }
  let prefix = Path::new(&spec.environment["WINEPREFIX"]);
  let client = path(&prefix.join(util::expand_home(value)?).to_string_lossy())?;
  if !client.is_file()
  {
    context.log(crate::tr!("Wine client not found: {path}\n", path = client.display()));
    return Ok(None);
  }
  if client.canonicalize().ok() == path(&settings.executable)?.canonicalize().ok() { return Ok(None); }
  let umu = util::wine::uses_umu(settings);
  let mut guard = None;
  if !process::client_running(&client)
  {
    let (wine, _) = environment(settings)?;
    context.log(crate::tr!("Starting Wine client: {path}\n", path = client.display()));
    let mut client_spec = spec.clone();
    client_spec.working_directory = client.parent().map(Path::to_owned);
    let mut hook = process::Hook::spawn(wine, vec![client.to_string_lossy().into_owned()], &client_spec, context)?;
    for _ in 0..150
    {
      context.check()?;
      if hook.finished()? { break; }
      std::thread::sleep(std::time::Duration::from_millis(100));
    }
    guard = Some(hook);
  }
  if umu && settings.wine_options.proton_verb.is_empty() && !settings.environment.contains_key("PROTON_VERB")
  { spec.environment.insert("PROTON_VERB".into(), "runinprefix".into()); }
  Ok(guard)
}
