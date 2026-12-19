use std::{env, fs, io, os::unix::fs::symlink, path::{Path, PathBuf}};
use crate::context::TaskContext;
use super::subdirectory;

// Keep both names pointing at the same saves on a Wine/Proton switch.
// Never merge two existing profiles or follow links outside the prefix.
pub(super) fn configure(drive: &Path, integration: Option<&str>, context: &TaskContext)
{
  let Some(users) = subdirectory(drive, "users") else { return; };
  let Ok(user) = env::var("USER") else { return; };
  if Path::new(&user).file_name().is_none_or(|name| name != user.as_str()) { return; }
  for (from, to) in [(user.as_str(), "steamuser"), ("steamuser", user.as_str())]
  {
    let Some(profile) = subdirectory(&users, from) else { continue; };
    if !users.join(to).exists() && !users.join(to).is_symlink()
      && let Err(error) = symlink(from, users.join(to))
    { context.log(crate::tr!("Could not link Wine user profiles: {error}\n", error = error)); }
    if let Some(value @ ("true" | "false")) = integration
    { desktop(&profile, value == "true", context); }
    break;
  }
}

fn xdg_folder(home: &Path, config: &str, name: &str) -> PathBuf
{
  let key = format!("XDG_{}_DIR=", name.to_ascii_uppercase());
  if let Some(value) = config.lines().find_map(|line| line.strip_prefix(&key))
  {
    let value = value.trim().trim_matches('"');
    if let Some(relative) = value.strip_prefix("$HOME/") { return home.join(relative); }
    if value == "$HOME" { return home.to_owned(); }
    if Path::new(value).is_absolute() { return PathBuf::from(value); }
  }
  home.join(name)
}

fn desktop(profile: &Path, enable: bool, context: &TaskContext)
{
  let Some(home) = env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute()) else { return; };
  let Ok(real_home) = home.canonicalize() else { return; };
  let config = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"));
  let dirs = fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
  for name in ["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos", "Templates"]
  {
    let target = xdg_folder(&home, &dirs, name);
    // Desktop integration must never expose the entire home directory.
    if enable
    {
      let Ok(resolved) = target.canonicalize() else { continue; };
      if real_home.starts_with(&resolved) { continue; }
    }
    let mut parent = profile.to_owned();
    if name == "Templates"
    {
      let Some(path) = ["AppData", "Roaming", "Microsoft", "Windows"].iter()
        .try_fold(parent, |p, part| subdirectory(&p, part)) else { continue; };
      parent = path;
    }
    let folder = parent.join(name);
    if let Err(error) = switch(&folder, &target, enable)
    { context.log(crate::tr!("Preserving Wine folder {path}: {error}\n", path = folder.display(), error = error)); }
  }
}

fn switch(folder: &Path, target: &Path, enable: bool) -> io::Result<()>
{
  if enable && target.is_dir() && !folder.is_symlink()
  {
    // remove_dir can only remove an empty directory. Never move a user's
    // documents, even when desktop integration was explicitly requested.
    let existed = folder.try_exists()?;
    if existed { fs::remove_dir(folder)?; }
    if let Err(error) = symlink(target, folder)
    {
      if existed { let _ = fs::create_dir(folder); }
      return Err(error);
    }
  }
  else if !enable && fs::read_link(folder).as_deref().ok() == Some(target)
  {
    fs::remove_file(folder)?;
    if let Err(error) = fs::create_dir(folder)
    {
      let _ = symlink(target, folder);
      return Err(error);
    }
  }
  Ok(())
}
