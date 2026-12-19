use std::{collections::BTreeSet, fs, io::{self, Read}, os::unix::fs::symlink, path::Path};
use crate::{context::TaskContext, types::GameSettings, util::wine};
use super::{Environment, subdirectory};

// Wine stamps its generated PE files at offset 0x40. A native DLL or an
// unrecognized link might belong to the game, Winetricks or another launcher.
fn builtin(path: &Path) -> io::Result<bool>
{
  if !fs::symlink_metadata(path)?.is_file() { return Ok(false); }
  let mut header = [0u8; 80];
  match fs::File::open(path)?.read_exact(&mut header)
  {
    Ok(()) => Ok(&header[..2] == b"MZ" && &header[64..] == b"Wine builtin DLL"),
    Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
    Err(error) => Err(error),
  }
}

fn replace_link(source: &Path, destination: &Path) -> io::Result<()>
{
  let temporary = tempfile::tempdir_in(destination.parent().unwrap())?;
  let link = temporary.path().join("new");
  symlink(source, &link)?;
  fs::rename(link, destination)
}

// An indirection makes ownership recognizable even if the component itself
// is gone. Only links created by Rubbris are switched or restored on disable.
fn deploy(directory: &Path, name: &str, source: Option<&Path>) -> io::Result<bool>
{
  let target = directory.join(name);
  let marker = Path::new(".rubbris-dlls").join(name);
  let managed = fs::read_link(&target).is_ok_and(|path| path == marker);
  if !managed && source.is_none() { return Ok(false); }

  let private = directory.join(".rubbris-dlls");
  if !private.is_dir() && source.is_some() { fs::create_dir(&private)?; }
  if !fs::symlink_metadata(&private)?.is_dir()
  { return Err(io::Error::other(crate::tr!("Unsafe DLL backup directory"))); }

  let original = private.join(format!("{name}.original"));
  let link = private.join(name);
  let Some(source) = source else
  {
    if original.try_exists()?
    {
      if !builtin(&original)? { return Err(io::Error::other(crate::tr!("Invalid Wine DLL backup"))); }
      fs::rename(original, target)?;
    }
    else { fs::remove_file(target)?; }
    if link.is_symlink() { fs::remove_file(link)?; }
    return Ok(false);
  };

  if !managed && (target.try_exists()? || target.is_symlink())
  {
    if target.canonicalize().as_deref().ok() == Some(source) { return Ok(true); }
    if !builtin(&target)? { return Ok(false); }
    // If Wine upgraded its own copy since our last run, prefer that new
    // builtin on restore. Never replace a foreign backup.
    if original.try_exists()?
    {
      if !builtin(&original)? { return Err(io::Error::other(crate::tr!("Invalid Wine DLL backup"))); }
      fs::remove_file(&original)?;
    }
    fs::hard_link(&target, &original)?;
  }
  if link.try_exists()? && !link.is_symlink()
  { return Err(io::Error::other(crate::tr!("Unexpected file in DLL backup directory"))); }
  if !fs::read_link(&link).is_ok_and(|path| path == source) { replace_link(source, &link)?; }
  if !managed { replace_link(&marker, &target)?; }
  Ok(true)
}

fn dll_names(component: &str) -> Vec<String>
{
  let names: &[&str] = match component
  {
    "dxvk" => &["dxgi", "d3d11", "d3d10core", "d3d9", "d3d8"],
    "vkd3d" => &["d3d12", "d3d12core"],
    "dxvk-nvapi" => &["nvapi", "nvapi64", "nvml", "nvofapi64"],
    "dgvoodoo2" => &["d3dimm", "ddraw", "glide", "glide2x", "glide3x"],
    "d3d_extras" => {
      let mut result = vec!["d3dx10".into(), "d3dx11_42".into(), "d3dx11_43".into()];
      result.extend((24..=43).map(|i| format!("d3dx9_{i}")));
      result.extend((33..=43).map(|i| format!("d3dx10_{i}")));
      result.extend((33..=43).chain([46, 47]).map(|i| format!("d3dcompiler_{i}")));
      return result;
    }
    _ => return Vec::new(),
  };
  names.iter().map(|name| name.to_string()).collect()
}

fn enable_native(environment: &mut Environment, mut names: BTreeSet<String>)
{
  if names.is_empty() { return; }
  let overrides = environment.entry("WINEDLLOVERRIDES".into()).or_default();
  for part in overrides.split(';')
  {
    if let Some((keys, _)) = part.split_once('=')
    {
      for key in keys.split(',')
      { names.remove(key.trim().trim_start_matches('*').to_ascii_lowercase().trim_end_matches(".dll")); }
    }
  }
  if names.is_empty() { return; }
  if !overrides.is_empty() && !overrides.ends_with(';') { overrides.push(';'); }
  overrides.push_str(&names.into_iter().collect::<Vec<_>>().join(","));
  overrides.push_str("=n,b");
}

pub(super) fn configure(drive: &Path, settings: &GameSettings, environment: &mut Environment, umu: bool, new: bool, context: &TaskContext) -> Result<(), String>
{
  let Some(windows) = subdirectory(drive, "windows") else { return Ok(()); };
  let options = &settings.wine_options;
  let win64 = environment.get("WINEARCH").is_some_and(|arch| arch == "win64");
  let mut targets = vec![("system32", if win64 { "x64" } else { "x32" })];
  if win64 { targets.push(("syswow64", "x32")); }
  let mut native = BTreeSet::new();
  for (component, enabled, proton_compatible) in [
    ("dxvk", options.dxvk, false),
    ("vkd3d", options.vkd3d, false),
    ("dxvk-nvapi", options.dxvk_nvapi, false),
    ("d3d_extras", options.d3d_extras, true),
    ("dgvoodoo2", options.dgvoodoo2, true),
  ]
  {
    context.check()?;
    let selected = options.components.contains_key(component) || options.versions.contains_key(component);
    let enable = enabled.unwrap_or(component != "dgvoodoo2" || selected)
      && (proton_compatible || (!umu && wine::vulkan_supported()));
    let manual = options.versions.get(component).is_some_and(|v| v.eq_ignore_ascii_case("manual"));
    let preserve = !new && !selected && enabled.is_none() && settings.source != "lutris";
    let root = if enable && !manual && !preserve { wine::runtime_dir(settings, component).and_then(|p| p.canonicalize().ok()) } else { None };
    if enable && !manual && root.is_none() && (enabled == Some(true) || selected)
    { context.log(crate::tr!("Missing {component} installation, keeping the existing prefix DLLs.\n", component = component)); }
    let names = dll_names(component);
    for &(system, arch) in &targets
    {
      let Some(directory) = subdirectory(&windows, system) else { continue; };
      let source_dir = root.as_ref().map(|root| root.join(arch));
      let installed = directory.join(".rubbris-dlls").is_dir();
      if !installed && !manual && source_dir.is_none() { continue; }
      for name in &names
      {
        let file = format!("{name}.dll");
        let target = directory.join(&file);
        if enable && root.is_none()
        {
          let managed = fs::read_link(&target).is_ok_and(|path| path == Path::new(".rubbris-dlls").join(&file));
          if managed && !target.try_exists().map_err(|e| e.to_string())?
          { deploy(&directory, &file, None).map_err(|e| e.to_string())?; }
          else if (manual || managed) && target.is_file() && !builtin(&target).unwrap_or(true)
          { native.insert(name.clone()); }
          continue;
        }
        let source = source_dir.as_ref().and_then(|dir| dir.join(&file).canonicalize().ok())
          .filter(|path| path.is_file() && root.as_ref().is_some_and(|root| path.starts_with(root)));
        if source.is_none() && !installed { continue; }
        let active = deploy(&directory, &file, source.as_deref()).map_err(|e|
          crate::tr!("Unable to configure {path}: {error}", path = target.display(), error = e))?;
        if active { native.insert(name.clone()); }
        else if source.is_some() { context.log(crate::tr!("Preserving existing DLL: {path}\n", path = target.display())); }
      }
    }
  }
  enable_native(environment, native);
  Ok(())
}

// Proton's prefix upgrade can fail on a dangling link from a removed build.
// Keep a recoverable copy and leave untracked links and real files untouched.
pub(super) fn retire_stale_links(prefix: &Path, context: &TaskContext) -> Result<(), String>
{
  let tracked = prefix.join("tracked_files");
  if !tracked.symlink_metadata().is_ok_and(|m| m.is_file() && m.len() <= 8 * 1024 * 1024) { return Ok(()); }
  let Ok(manifest) = fs::read_to_string(tracked) else { return Ok(()); };
  let Some(windows) = subdirectory(prefix, "drive_c").and_then(|p| subdirectory(&p, "windows")) else { return Ok(()); };
  for system in ["system32", "syswow64"]
  {
    let Some(directory) = subdirectory(&windows, system) else { continue; };
    let mut backup = None;
    let parent = Path::new("drive_c/windows").join(system);
    for path in manifest.lines().map(Path::new).filter(|path| path.parent() == Some(&parent))
    {
      context.check()?;
      let Some(name) = path.file_name() else { continue; };
      let link = directory.join(name);
      let Ok(target) = fs::read_link(&link) else { continue; };
      if !target.components().any(|part| matches!(part.as_os_str().to_str(), Some("files" | "dist")))
        || !matches!(link.try_exists(), Ok(false)) { continue; }
      if backup.is_none()
      {
        let temp = tempfile::Builder::new().prefix(".rubbris-stale-").tempdir_in(&directory).map_err(|e| e.to_string())?;
        backup = Some(temp.keep());
      }
      if let Some(root) = &backup
      { fs::rename(&link, root.join(name)).map_err(|e| crate::tr!("Unable to configure {path}: {error}", path = link.display(), error = e))?; }
    }
  }
  Ok(())
}
