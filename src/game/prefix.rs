//! Prepare a validated Wine launch on the worker, before starting the game clock.
mod dll;
mod registry;
mod profile;

use std::{collections::BTreeMap, fs, os::unix::fs::{symlink, DirBuilderExt, MetadataExt},
  path::{Path, PathBuf}, thread, time::{Duration, Instant}};
use crate::{context::TaskContext, process, types::{GameSettings, LaunchSpec}, util};

type Environment = BTreeMap<String, String>;

fn create_directory(path: &Path) -> Result<(), String>
{
  if path.is_symlink() && !path.exists()
  { return Err(crate::tr!("Wine prefix is a broken symbolic link: {path}", path = path.display())); }
  if !path.exists()
  {
    fs::DirBuilder::new().mode(0o700).create(path)
      .map_err(|e| crate::tr!("Cannot create prefix {path}: {error}", path = path.display(), error = e))?;
  }
  let metadata = path.metadata().map_err(|e| e.to_string())?;
  if !metadata.is_dir() || metadata.uid() != unsafe { libc::geteuid() } || metadata.mode() & 0o700 != 0o700
  { return Err(crate::tr!("The prefix must be a directory you own with read, write and search permissions")); }
  // Test the actual mount, including FUSE and user-specific mount options.
  let probe = tempfile::tempdir_in(path).map_err(|e| e.to_string())?;
  symlink(".", probe.path().join("link")).map_err(|e|
    crate::tr!("The prefix filesystem must support symbolic links: {error}", error = e))
}

fn initialize(prefix: &Path, program: &Path, mut environment: Environment, umu: bool, context: &TaskContext) -> Result<(), String>
{
  context.log(crate::tr!("Initializing Wine prefix: {path}\n", path = prefix.display()));
  let mut executable = program.to_path_buf();
  let arguments = if umu
  {
    environment.insert("PROTON_VERB".into(), "run".into());
    vec!["createprefix".into()]
  }
  else
  {
    let sibling = program.with_file_name("wineboot");
    if let Ok(wineboot) = util::executable(&sibling.to_string_lossy())
    {
      executable = wineboot;
      vec!["-i".into()]
    }
    else { vec!["wineboot".into(), "-i".into()] }
  };
  process::run_helper(LaunchSpec { executable, arguments, environment, ..Default::default() }, context)?;
  // The server may flush Wine's registry just after wineboot returns.
  let deadline = Instant::now() + Duration::from_secs(15);
  while !["user.reg", "userdef.reg", "system.reg"].iter().all(|name| prefix.join(name).is_file())
  {
    context.check()?;
    if umu || Instant::now() >= deadline
    { return Err(crate::tr!("Prefix initialization did not create the registry in {path}", path = prefix.display())); }
    thread::sleep(Duration::from_millis(100));
  }
  Ok(())
}

// Only edit ordinary prefix subdirectories. In particular, never follow a
// drive_c/windows symlink into another installation while deploying DLLs.
fn subdirectory(parent: &Path, name: &str) -> Option<PathBuf>
{
  let path = parent.join(name);
  path.symlink_metadata().is_ok_and(|meta| meta.is_dir()).then_some(path)
}

pub fn prepare(settings: &GameSettings, context: &TaskContext, environment: &mut Environment) -> Result<(), String>
{
  if settings.runner != "wine" { return Ok(()); }
  context.check()?;
  let prefix = PathBuf::from(environment.get("WINEPREFIX").ok_or_else(|| crate::tr!("Missing Wine prefix"))?);
  if !prefix.is_absolute() { return Err(crate::tr!("Wine prefix must be an absolute directory path")); }
  let umu = util::wine::uses_umu(settings);
  let edits = registry::changes(&settings.wine_options, umu, environment, context)?;
  if !prefix.join("user.reg").is_file() || !prefix.join("system.reg").is_file() { create_directory(&prefix)?; }
  let lock = fs::File::open(&prefix).map_err(|e| e.to_string())?;
  lock.try_lock().map_err(|e| crate::tr!("Cannot lock Wine prefix for setup: {error}", error = e))?;
  if umu { dll::retire_stale_links(&prefix, context)?; }
  let new = !prefix.join("user.reg").is_file() || !prefix.join("system.reg").is_file();
  if new || !edits.is_empty()
  {
    let (program, helper_env) = super::wine::environment(settings)?;
    if new { initialize(&prefix, &program, helper_env.clone(), umu, context)?; }
    if !edits.is_empty()
    {
      let drive = subdirectory(&prefix, "drive_c").ok_or_else(|| crate::tr!("Wine prefix is missing a local drive_c directory"))?;
      registry::apply(&drive, &edits, program, helper_env, umu, context)?;
    }
  }
  context.check()?;
  if let Some(drive) = subdirectory(&prefix, "drive_c")
  {
    let integration = settings.wine_options.registry.get("desktop_integration").map(String::as_str)
      .or_else(|| new.then_some("false"));
    profile::configure(&drive, integration, context);
    dll::configure(&drive, settings, environment, umu, new, context)?;
  }
  Ok(())
}
