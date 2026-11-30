//! Scoped X11 settings. Never invoked unless the game explicitly requests them.
use std::{process::{Command, Stdio}, thread, time::{Duration, Instant}};
use crate::{context::TaskContext, types::ExecutionOptions, util};

fn command(program: &str, args: &[String], context: &TaskContext) -> Result<String, String>
{
  use std::io::Read;
  let mut child = Command::new(util::executable(program)?).args(args).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
  let (send, receive) = std::sync::mpsc::channel();
  if let Some(pipe) = child.stdout.take()
  {
    thread::spawn(move || {
      let mut text = String::new(); let result = pipe.take(1024 * 1024).read_to_string(&mut text).map(|_| text).map_err(|e| e.to_string());
      let _ = send.send(result);
    });
  }
  let deadline = Instant::now() + Duration::from_secs(5);
  loop
  {
    if context.is_cancelled() || Instant::now() > deadline { let _ = child.kill(); let _ = child.wait(); return Err(crate::tr!("{program} was cancelled or timed out", program = program)); }
    if let Some(status) = child.try_wait().map_err(|e| e.to_string())?
    {
      if !status.success() { return Err(crate::tr!("{program} operation failed: {status}", program = program, status = status)); }
      return receive.recv_timeout(Duration::from_secs(1)).map_err(|e| e.to_string())?;
    }
    thread::sleep(Duration::from_millis(20));
  }
}

pub struct Session
{
  restore: Vec<(String, Vec<String>)>,
}

impl Session
{
  pub fn start(options: &ExecutionOptions, context: &TaskContext) -> Result<Self, String>
  {
    let mut session = Self { restore: vec![] };
    let display_requested = !options.display.is_empty() && options.display != "off";
    let resolution_requested = !options.resolution.is_empty() && options.resolution != "off";
    if !(display_requested || resolution_requested || options.reset_desktop || options.use_us_layout || options.disable_compositor) { return Ok(session); }
    if std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland") || std::env::var_os("WAYLAND_DISPLAY").is_some()
    { return Err(crate::tr!("Desktop display, keyboard and compositor operations require X11; use Gamescope resolution and window options on Wayland")); }
    if std::env::var_os("DISPLAY").is_none() { return Err(crate::tr!("X11 DISPLAY was not found")); }
    if display_requested || resolution_requested || options.reset_desktop
    {
      let query = command("xrandr", &[], context)?;
      let mut restore = vec![]; let mut outputs = vec![]; let mut primary = String::new();
      for line in query.lines().filter(|line| !line.starts_with(' '))
      {
        let words: Vec<_> = line.split_whitespace().collect();
        if words.len() < 2 || words[1] != "connected" { continue; }
        let name = words[0].to_string(); outputs.push(name.clone());
        if words.contains(&"primary") { primary = name.clone(); }
        restore.extend(["--output".into(), name]);
        if let Some(geometry) = words.iter().find(|word| word.contains('x') && word.contains('+'))
        {
          let values: Vec<_> = geometry.split('+').collect();
          if values.len() != 3 { return Err(crate::tr!("Cannot parse monitor layout")); }
          restore.extend(["--mode".into(), values[0].into(), "--pos".into(), format!("{}x{}", values[1], values[2])]);
          if words.contains(&"primary") { restore.push("--primary".into()); }
        }
        else { restore.push("--off".into()); }
      }
      let selected = if options.display == "primary" || !display_requested { if primary.is_empty() { outputs.first().cloned().unwrap_or_default() } else { primary } } else { options.display.clone() };
      if !outputs.contains(&selected) { return Err(crate::tr!("Selected monitor is not connected")); }
      session.restore.push(("xrandr".into(), restore));
      let mut args = vec![];
      if display_requested { for output in outputs.iter().filter(|name| **name != selected) { args.extend(["--output".into(), output.clone(), "--off".into()]); } }
      if resolution_requested { args.extend(["--output".into(), selected, "--mode".into(), options.resolution.clone()]); }
      if !args.is_empty() { command("xrandr", &args, context)?; }
    }
    if options.use_us_layout
    {
      let query = command("setxkbmap", &["-query".into()], context)?;
      let mut restore = vec!["-option".into(), String::new()];
      for line in query.lines()
      {
        if let Some((name, value)) = line.split_once(':')
          && matches!(name.trim(), "layout" | "variant" | "model" | "options")
        { restore.extend([format!("-{}", if name.trim() == "options" { "option" } else { name.trim() }), value.trim().into()]); }
      }
      session.restore.push(("setxkbmap".into(), restore)); command("setxkbmap", &["-layout".into(), "us".into()], context)?;
    }
    if options.disable_compositor
    {
      let program = if util::executable("qdbus6").is_ok() { "qdbus6" } else { "qdbus" };
      command(program, &["org.kde.KWin".into(), "/Compositor".into(), "org.kde.kwin.Compositing.suspend".into()], context)?;
      session.restore.push((program.into(), vec!["org.kde.KWin".into(), "/Compositor".into(), "org.kde.kwin.Compositing.resume".into()]));
    }
    Ok(session)
  }
}

impl Drop for Session
{
  fn drop(&mut self)
  {
    let (events, _receiver) = std::sync::mpsc::sync_channel(1);
    let context = TaskContext { events, cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)) };
    for (program, args) in self.restore.iter().rev()
    { if let Err(error) = command(program, args, &context) { eprintln!("{}", crate::tr!("Failed to restore desktop settings: {error}", error = error)); } }
  }
}
