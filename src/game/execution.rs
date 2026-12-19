use std::{collections::BTreeMap, path::PathBuf};
use crate::{types::{ExecutionOptions, LaunchSpec}, util};

pub fn environment(options: &ExecutionOptions, env: &mut BTreeMap<String, String>) -> Result<(), String>
{
  if !options.gpu.is_empty()
  {
    if options.gpu == "nvidia"
    {
      env.insert("__NV_PRIME_RENDER_OFFLOAD".into(), "1".into()); env.insert("__GLX_VENDOR_LIBRARY_NAME".into(), "nvidia".into());
      env.insert("__VK_LAYER_NV_optimus".into(), "NVIDIA_only".into());
    }
    else { env.insert("DRI_PRIME".into(), options.gpu.clone()); }
  }
  if !options.locale.is_empty() { env.insert("LANG".into(), options.locale.clone()); env.insert("LC_ALL".into(), options.locale.clone()); }
  if options.pulse_latency { env.entry("PULSE_LATENCY_MSEC".into()).or_insert("60".into()); }
  if !options.sdl_video_fullscreen.is_empty() && options.sdl_video_fullscreen != "off"
  { env.insert("SDL_VIDEO_FULLSCREEN_DISPLAY".into(), options.sdl_video_fullscreen.clone()); }
  if !options.sdl_gamecontrollerconfig.is_empty()
  {
    let path = util::expand_home(&options.sdl_gamecontrollerconfig)?;
    let value = if path.is_file() { std::fs::read_to_string(path).map_err(|e| e.to_string())? }
      else { options.sdl_gamecontrollerconfig.clone() };
    env.insert("SDL_GAMECONTROLLERCONFIG".into(), value);
  }
  for (option, variable, separator) in [(&options.ld_preload, "LD_PRELOAD", " "), (&options.ld_library_path, "LD_LIBRARY_PATH", ":")]
  {
    if !option.is_empty()
    {
      let value = util::expand_home(option)?.to_string_lossy().into_owned();
      let previous = env.get(variable).cloned().or_else(|| std::env::var(variable).ok()).unwrap_or_default();
      env.insert(variable.into(), if previous.is_empty() { value } else { format!("{value}{separator}{previous}") });
    }
  }
  Ok(())
}

pub fn command(value: &str) -> Result<(PathBuf, Vec<String>), String>
{
  let mut args = util::arguments(value)?;
  if args.is_empty() { return Err(crate::tr!("Command cannot be empty")); }
  let executable = util::executable(&args.remove(0))?;
  Ok((executable, args))
}

fn prepend(spec: &mut LaunchSpec, program: PathBuf, mut arguments: Vec<String>)
{
  arguments.push(spec.executable.to_string_lossy().into_owned()); arguments.append(&mut spec.arguments);
  spec.executable = program; spec.arguments = arguments;
}

pub fn sniper(options: &ExecutionOptions) -> Result<Option<PathBuf>, String>
{
  if !options.use_sniper_runtime { return Ok(None); }
  if !options.sniper_program.is_empty() { return util::executable(&options.sniper_program).map(Some); }
  Ok(["~/.local/share/umu/run-in-sniper", "~/.local/share/Steam/steamapps/common/SteamLinuxRuntime_sniper/run-in-sniper",
    "run-in-sniper"].into_iter().find_map(|name| util::executable(name).ok()))
}

pub fn with_sniper(mut spec: LaunchSpec, program: Option<PathBuf>) -> LaunchSpec
{
  if let Some(program) = program
  {
    // pressure-vessel rewrites library paths. The fixed script restores
    // fallbacks inside the container. User arguments stay separate argv entries.
    const LOAD_LIBS: &str = r#"export LD_LIBRARY_PATH="${LD_LIBRARY_PATH:+$LD_LIBRARY_PATH:}/usr/lib/x86_64-linux-gnu:/lib/x86_64-linux-gnu:/usr/lib/i386-linux-gnu:/lib/i386-linux-gnu:/run/host/usr/lib64:/run/host/usr/lib:/run/host/lib64:/run/host/lib"; exec "$@""#;
    prepend(&mut spec, program, vec!["--".into(), "sh".into(), "-c".into(), LOAD_LIBS.into(), "sh".into()]);
  }
  spec
}

pub fn wrap(mut spec: LaunchSpec) -> Result<LaunchSpec, String>
{
  let options = spec.execution.clone();
  for value in [&options.prelaunch_command, &options.postexit_command]
  {
    if !value.is_empty() { command(value)?; }
  }
  crate::util::arguments(&options.include_processes)?;
  crate::util::arguments(&options.exclude_processes)?;
  if !options.killswitch.is_empty()
  {
    let path = util::expand_home(&options.killswitch)?;
    if !path.is_absolute() || !path.exists() { return Err(crate::tr!("The killswitch must be an existing absolute path")); }
    spec.execution.killswitch = path.to_string_lossy().into_owned();
  }
  if !options.prefix_command.is_empty()
  {
    let (program, args) = command(&options.prefix_command)?; prepend(&mut spec, program, args);
  }
  if options.single_cpu
  {
    let count = if options.limit_cpu_count.is_empty() { 1 } else { options.limit_cpu_count.parse::<usize>().map_err(|_| crate::tr!("CPU count must be a positive integer"))? };
    if count == 0 { return Err(crate::tr!("CPU count must be a positive integer")); }
    // Respect the launcher's actual cpuset rather than assuming CPU 0 is available.
    let status = std::fs::read_to_string("/proc/self/status").map_err(|e| e.to_string())?;
    let list = status.lines().find_map(|line| line.strip_prefix("Cpus_allowed_list:\t")).ok_or_else(|| crate::tr!("Cannot read available CPUs"))?;
    let mut available = vec![];
    for part in list.split(',')
    {
      let (start, end) = part.split_once('-').unwrap_or((part, part));
      let start = start.parse::<u32>().map_err(|e| e.to_string())?;
      let end = end.parse::<u32>().map_err(|e| e.to_string())?;
      available.extend(start..=end);
    }
    if count > available.len() { return Err(crate::tr!("CPU count exceeds the {count} available CPUs", count = available.len())); }
    let cpus = available[..count].iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    prepend(&mut spec, util::executable("taskset")?, vec!["-c".into(), cpus]);
  }
  if options.terminal
  {
    let (terminal, mut args) = command(if options.terminal_app.is_empty() { "xterm" } else { &options.terminal_app })?;
    let name = terminal.file_name().and_then(|n| n.to_str()).unwrap_or("");
    args.push(if matches!(name, "gnome-terminal" | "kgx" | "ptyxis") { "--" } else { "-e" }.into());
    // A separate terminal process is required for reliable process-group tracking.
    if matches!(name, "gnome-terminal" | "kgx" | "ptyxis")
    { return Err(crate::tr!("This terminal launches through a background service and cannot be reliably monitored; use xterm, foot, kitty or konsole --separate")); }
    if name == "konsole" { args.insert(0, "--separate".into()); }
    prepend(&mut spec, terminal, args);
  }
  Ok(spec)
}

pub fn prefer_system_libraries(env: &mut BTreeMap<String, String>) -> Result<(), String>
{
  let mut paths: Vec<PathBuf> = ["/usr/lib/x86_64-linux-gnu", "/usr/lib/i386-linux-gnu", "/usr/lib64", "/usr/lib", "/lib64", "/lib"]
    .into_iter().map(PathBuf::from).filter(|p| p.is_dir()).collect();
  if let Some(current) = env.get("LD_LIBRARY_PATH").cloned().or_else(|| std::env::var("LD_LIBRARY_PATH").ok())
  { paths.extend(std::env::split_paths(&current)); }
  env.insert("LD_LIBRARY_PATH".into(), std::env::join_paths(paths).map_err(|e| e.to_string())?.to_string_lossy().into_owned());
  Ok(())
}
