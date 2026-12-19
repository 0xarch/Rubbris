mod desktop;
mod hooks;
mod session;
pub use hooks::Hook;

pub fn client_running(client: &std::path::Path) -> bool
{
  let Ok(entries) = std::fs::read_dir("/proc") else { return false; };
  entries.flatten().filter(|entry| entry.file_name().to_string_lossy().parse::<u32>().is_ok())
    .any(|entry| std::fs::read(entry.path().join("cmdline")).is_ok_and(|cmd|
      cmd.split(|byte| *byte == 0).any(|arg| arg == client.as_os_str().as_encoded_bytes())))
}

use std::{os::unix::process::CommandExt, time::Instant};
use std::{io::{BufReader, Read}, process::{Command, Stdio}, thread, time::Duration};
use crate::{context::TaskContext, types::LaunchSpec};

fn forward(output: impl Read + Send + 'static, context: TaskContext)
{
  thread::spawn(move ||
  {
    let mut reader = BufReader::new(output);
    let mut buffer = [0; 4096];
    let mut pending = String::new();
    loop
    {
      match reader.read(&mut buffer)
      {
        Ok(0) | Err(_) => break,
        Ok(count) => {
          let chunk = String::from_utf8_lossy(&buffer[..count]);
          pending.push_str(&chunk);
          if let Some(end) = pending.rfind('\n')
          {
            for line in pending[..end].lines().filter(|line| line.contains("[umu."))
            {
              let Some((_, message)) = line.split_once("INFO: ") else { continue; };
              if ["Downloading ", "Extracting ", "Checking updates"].iter().any(|prefix| message.starts_with(prefix))
              { context.progress(&message.chars().take(180).collect::<String>(), 0, None); }
              else if message.starts_with("Using ") { context.progress("", 0, None); }
            }
            pending.drain(..=end);
          }
          if pending.len() > 8192 { pending.clear(); }
          context.log(chunk.into_owned());
        }
      }
    }
  });
}

// Prefix initialization and registry imports must finish before starting the
// game clock. A persistent wineserver may keep the output pipes open.
pub fn run_helper(spec: LaunchSpec, context: &TaskContext) -> Result<(), String>
{
  context.check()?;
  let mut command = Command::new(&spec.executable);
  command.process_group(0).envs(&spec.environment).args(&spec.arguments)
    .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
  if let Some(path) = &spec.working_directory { command.current_dir(path); }
  let session = session::Session::tag(&mut command, &spec);
  let mut child = command.spawn().map_err(|e| format!("{}: {e}", spec.executable.display()))?;
  if let Some(output) = child.stdout.take() { forward(output, context.clone()); }
  if let Some(output) = child.stderr.take() { forward(output, context.clone()); }
  let deadline = Instant::now() + Duration::from_secs(600);
  loop
  {
    let result = child.try_wait();
    if result.is_err() || context.is_cancelled() || Instant::now() >= deadline
    {
      let group = child.id() as i32;
      terminate_group(group, &mut child);
      if let Some(session) = &session { session.stop(group); }
      context.check()?;
      result.map_err(|e| e.to_string())?;
      return Err(crate::tr!("Wine setup timed out"));
    }
    if let Ok(Some(status)) = result
    {
      if status.success() { return Ok(()); }
      return Err(crate::tr!("{program} failed during Wine setup ({status})", program = spec.executable.display(), status = status));
    }
    thread::sleep(Duration::from_millis(50));
  }
}

pub fn run(spec: LaunchSpec, context: TaskContext) -> Result<String, String>
{
  context.check()?;
  let _desktop = desktop::Session::start(&spec.execution, &context)?;
  let _controller = if spec.execution.antimicro_config.is_empty() { None } else {
    let profile = crate::util::expand_home(&spec.execution.antimicro_config)?;
    if !profile.is_file() { return Err(crate::tr!("AntiMicroX configuration file does not exist")); }
    let args = shlex::try_join(["antimicrox", "--hidden", "--profile", profile.to_str().ok_or_else(|| crate::tr!("Invalid configuration path encoding"))?]).map_err(|e| e.to_string())?;
    Some(hooks::Hook::start(&args, &spec, &context)?)
  };
  let mut prelaunch = if spec.execution.prelaunch_command.is_empty() { None }
    else { Some(hooks::Hook::start(&spec.execution.prelaunch_command, &spec, &context)?) };
  if spec.execution.prelaunch_wait && let Some(hook) = &mut prelaunch { hook.wait(&context)?; }
  let result = run_game(&spec, context.clone());
  let _ = context.events.send(crate::types::TaskEvent::ProcessStopped);
  drop(prelaunch);
  if !context.is_cancelled() && !spec.execution.postexit_command.is_empty()
  {
    hooks::Hook::start(&spec.execution.postexit_command, &spec, &context)?.wait(&context)?;
  }
  result
}

fn run_game(spec: &LaunchSpec, context: TaskContext) -> Result<String, String>
{
  if context.is_cancelled() { return Ok(crate::tr!("Cancelled")); }
  let mut command = Command::new(&spec.executable);
  command.process_group(0).envs(&spec.environment);
  command.args(&spec.arguments).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
  if let Some(directory) = &spec.working_directory { command.current_dir(directory); }
  let session = session::Session::tag(&mut command, spec);
  let mut child = command.spawn().map_err(|error| crate::tr!("Launch failed: {error}", error = error))?;
  let _ = context.events.send(crate::types::TaskEvent::ProcessStarted);
  if let Some(output) = child.stdout.take() { forward(output, context.clone()); }
  if let Some(output) = child.stderr.take() { forward(output, context.clone()); }
  let group = child.id() as i32;
  let mut exit_status = None;
  loop
  {
    if context.is_cancelled() || (!spec.execution.killswitch.is_empty() && !std::path::Path::new(&spec.execution.killswitch).exists())
    {
      terminate_group(group, &mut child);
      if let Some(session) = &session { session.stop(group); }
      let _ = child.wait();
      return Ok(crate::tr!("Process group stopped"));
    }
    if exit_status.is_none()
    {
      match child.try_wait()
      {
        Ok(status) => exit_status = status,
        Err(error) =>
        {
          signal_group(group, libc::SIGKILL);
          let _ = child.wait();
          return Err(error.to_string());
        }
      }
    }
    if let Some(status) = exit_status
      && !group_monitored(group, &spec.execution)
      && !session.as_ref().is_some_and(|session| session.active(group))
    {
        terminate_group(group, &mut child);
        return if status.success() { Ok(crate::tr!("Process group exited: {status}", status = status)) }
          else { Err(crate::tr!("Process exited abnormally: {status}", status = status)) };
    }
    thread::sleep(Duration::from_millis(if exit_status.is_some() { 400 } else { 100 }));
  }
}

fn terminate_group(group: i32, child: &mut std::process::Child)
{
  if !group_alive(group) { let _ = child.try_wait(); return; }
  signal_group(group, libc::SIGTERM);
  let deadline = Instant::now() + Duration::from_secs(2);
  while Instant::now() < deadline && group_alive(group)
  {
    let _ = child.try_wait();
    thread::sleep(Duration::from_millis(50));
  }
  if group_alive(group) { signal_group(group, libc::SIGKILL); }
  let _ = child.wait();
}

fn signal_group(group: i32, signal: i32)
{
  // The child creates its own process group before exec; never signal the UI group.
  if group > 0 { unsafe { libc::kill(-group, signal); } }
}

fn group_alive(group: i32) -> bool
{
  // Ignore zombies, which cannot execute and may await reaping by another parent.
  let Ok(entries) = std::fs::read_dir("/proc") else { return true; };
  entries.flatten().any(|entry|
  {
    if entry.file_name().to_string_lossy().parse::<u32>().is_err() { return false; }
    let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else { return false; };
    let Some((_, fields)) = stat.rsplit_once(") ") else { return false; };
    let fields: Vec<_> = fields.split_whitespace().collect();
    fields.len() > 2 && fields[0] != "Z" && fields[2].parse::<i32>() == Ok(group)
  })
}

fn group_monitored(group: i32, options: &crate::types::ExecutionOptions) -> bool
{
  if options.exclude_processes.is_empty() { return group_alive(group); }
  let include = crate::util::arguments(&options.include_processes).unwrap_or_default();
  let exclude = crate::util::arguments(&options.exclude_processes).unwrap_or_default();
  let Ok(entries) = std::fs::read_dir("/proc") else { return true; };
  entries.flatten().any(|entry| {
    let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else { return false; };
    let Some((head, fields)) = stat.rsplit_once(") ") else { return false; };
    let Some((_, name)) = head.split_once('(') else { return false; };
    let fields: Vec<_> = fields.split_whitespace().collect();
    let named = |value: &String| value.chars().take(15).collect::<String>() == name;
    fields.len() > 2 && fields[0] != "Z" && fields[2].parse::<i32>() == Ok(group)
      && (include.iter().any(named) || !exclude.iter().any(named))
  })
}
