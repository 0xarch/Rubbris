use std::{process::{Command, Child, Stdio}, os::unix::process::CommandExt, thread, time::Duration};
use crate::{context::TaskContext, types::LaunchSpec, util};

pub struct Hook
{
  child: Child,
  session: Option<super::session::Session>,
}

impl Hook
{
  pub fn start(value: &str, spec: &LaunchSpec, context: &TaskContext) -> Result<Self, String>
  {
    let mut args = util::arguments(value)?;
    if args.is_empty() { return Err(crate::tr!("Script command is empty")); }
    let program = util::executable(&args.remove(0))?;
    context.log(crate::tr!("Running command: {program} {arguments}\n", program = program.display(), arguments = format!("{:?}", args)));
    Self::spawn(program, args, spec, context)
  }

  pub fn spawn(program: std::path::PathBuf, args: Vec<String>, spec: &LaunchSpec, context: &TaskContext) -> Result<Self, String>
  {
    let mut command = Command::new(program);
    command.args(args).envs(&spec.environment).process_group(0).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(path) = &spec.working_directory { command.current_dir(path); }
    let session = super::session::Session::tag(&mut command, spec);
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    if let Some(output) = child.stdout.take() { super::forward(output, context.clone()); }
    if let Some(output) = child.stderr.take() { super::forward(output, context.clone()); }
    Ok(Self { child, session })
  }

  pub fn finished(&mut self) -> Result<bool, String>
  {
    match self.child.try_wait().map_err(|e| e.to_string())?
    {
      None => Ok(false),
      Some(status) if status.success() => Ok(true),
      Some(status) => Err(crate::tr!("Script exited abnormally: {status}", status = status)),
    }
  }

  pub fn wait(&mut self, context: &TaskContext) -> Result<(), String>
  {
    while !self.finished()?
    {
      context.check()?;
      thread::sleep(Duration::from_millis(50));
    }
    Ok(())
  }
}

impl Drop for Hook
{
  fn drop(&mut self)
  {
    let group = self.child.id() as i32;
    super::terminate_group(group, &mut self.child);
    if let Some(session) = &self.session { session.stop(group); }
  }
}
