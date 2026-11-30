use std::{process::{Command, Child, Stdio}, os::unix::process::CommandExt, thread, time::Duration};
use crate::{context::TaskContext, types::LaunchSpec, util};

pub struct Hook
{
  child: Child,
}

impl Hook
{
  pub fn start(value: &str, spec: &LaunchSpec, context: &TaskContext) -> Result<Self, String>
  {
    let mut args = util::arguments(value)?;
    if args.is_empty() { return Err(crate::tr!("Script command is empty")); }
    let program = util::executable(&args.remove(0))?;
    context.log(crate::tr!("Running command: {program} {arguments}\n", program = program.display(), arguments = format!("{:?}", args)));
    let mut command = Command::new(program);
    command.args(args).envs(&spec.environment).process_group(0).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(path) = &spec.working_directory { command.current_dir(path); }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    if let Some(output) = child.stdout.take() { super::forward(output, context.clone()); }
    if let Some(output) = child.stderr.take() { super::forward(output, context.clone()); }
    Ok(Self { child })
  }

  pub fn wait(&mut self, context: &TaskContext) -> Result<(), String>
  {
    loop
    {
      context.check()?;
      if let Some(status) = self.child.try_wait().map_err(|e| e.to_string())?
      { return if status.success() { Ok(()) } else { Err(crate::tr!("Script exited abnormally: {status}", status = status)) }; }
      thread::sleep(Duration::from_millis(50));
    }
  }
}

impl Drop for Hook
{
  fn drop(&mut self)
  {
    super::terminate_group(self.child.id() as i32, &mut self.child);
  }
}
