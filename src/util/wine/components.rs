use std::{env, fs, path::{Path, PathBuf}};

use crate::{types::GameSettings, util};

pub(super) fn data_dir(key: &str) -> Option<PathBuf>
{
  env::var_os(key).map(PathBuf::from).filter(|p| p.is_absolute())
    .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
}

// Lutris stores DLLs under <name>/<version>, other runtimes directly under
// <name>. Rubbris always adds a version, sometimes a publication timestamp.
fn installed(base: &Path, version: &str, prefer_dxvk_1: bool) -> Option<PathBuf>
{
  if !version.is_empty()
  {
    if version.contains('/') || matches!(version, "." | "..") { return None; }
    let normalized = version.strip_prefix('v').unwrap_or(version);
    if matches!(normalized, "" | "." | "..") { return None; }
    return [version, normalized, &format!("v{normalized}")].iter().map(|v| base.join(v)).find(|p| p.is_dir());
  }
  fs::read_dir(base).ok()?.take(10_000).flatten().map(|e| e.path())
    .filter(|path| path.is_dir() && !path.file_name().unwrap_or_default().as_encoded_bytes().starts_with(b"."))
    .max_by_key(|path| {
      let name = path.file_name().unwrap_or_default().to_string_lossy();
      let numbers: Vec<u64> = name.split(|c: char| !c.is_ascii_digit()).filter_map(|v| v.parse().ok()).collect();
      (prefer_dxvk_1 && numbers.first() == Some(&1), numbers, name.into_owned())
    })
}

pub fn runtime_dir(settings: &GameSettings, name: &str) -> Option<PathBuf>
{
  if name.is_empty() || name.contains('/') || matches!(name, "." | "..") { return None; }
  let options = &settings.wine_options;
  let key = name.replace('-', "_");
  let find = |values: &super::Environment| values.get(name).or_else(|| values.get(&key)).cloned().unwrap_or_default();
  let selected = find(&options.components);
  if !selected.is_empty()
  {
    let path = util::expand_home(&selected).ok()?;
    return (path.is_absolute() && path.is_dir()).then_some(path);
  }
  let version = find(&options.versions);
  if version.eq_ignore_ascii_case("manual") { return None; }
  let dll = matches!(name, "dxvk" | "vkd3d" | "dxvk-nvapi" | "d3d_extras" | "dgvoodoo2");
  let prefer_dxvk_1 = name == "dxvk" && version.is_empty() && super::capabilities::legacy_vulkan();
  if let Ok(root) = util::expand_home(&options.component_root) && root.is_absolute()
  {
    let kind = if matches!(name, "dxvk" | "vkd3d") { name } else { "runtime" };
    if let Some(path) = installed(&root.join(kind).join(name), &version, prefer_dxvk_1) { return Some(path); }
  }
  let mut roots = Vec::new();
  if let Some(path) = options.components.get("lutris-runtime").and_then(|p| util::expand_home(p).ok())
    && path.is_absolute() { roots.push(path); }
  if let Ok(path) = util::expand_home(&settings.runtime_directory) && path.is_absolute()
  {
    roots.push(path.clone());
    if let Some(parent) = path.parent() && parent.ends_with("runtime") { roots.push(parent.to_owned()); }
  }
  if settings.source == "lutris" || !version.is_empty()
  {
    if let Some(base) = data_dir("XDG_DATA_HOME") { roots.push(base.join("lutris/runtime")); }
    if let Some(home) = env::var_os("HOME") { roots.push(PathBuf::from(home).join(".var/app/net.lutris.Lutris/data/lutris/runtime")); }
  }
  for root in roots
  {
    let base = root.join(name);
    if !base.is_dir() { continue; }
    if !dll && version.is_empty() { return Some(base); }
    if let Some(path) = installed(&base, &version, prefer_dxvk_1) { return Some(path); }
  }
  None
}
