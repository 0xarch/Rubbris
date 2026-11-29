use std::{collections::BTreeMap, path::{Path, PathBuf}};
use crate::{types::GameSettings, util};

pub fn prepare(settings: &GameSettings, environment: &mut BTreeMap<String, String>) -> Result<PathBuf, String>
{
  let options = &settings.wine_options;
  let umu = options.mode == "umu";
  if !matches!(options.mode.as_str(), "" | "wine" | "umu") { return Err("Wine 模式须为 wine 或 umu".into()); }
  if settings.prefix.is_empty() { return Err("请显式指定 Wine prefix".into()); }
  let prefix = util::expand_home(&settings.prefix)?;
  if !prefix.is_absolute() || (prefix.exists() && !prefix.is_dir()) { return Err("Wine prefix 须为目录绝对路径".into()); }
  let registry = std::fs::read_to_string(prefix.join("system.reg")).ok();
  let existing_arch = registry.as_ref().and_then(|r| r.lines().find_map(|l| l.strip_prefix("#arch="))).map(str::trim);
  let arch = match settings.arch.as_str()
  {
    "" | "auto" => existing_arch.unwrap_or("win64"),
    "win32" | "win64" => &settings.arch,
    _ => return Err("Wine 架构须为 auto、win32 或 win64".into()),
  };
  if existing_arch.is_some_and(|existing| existing != arch) { return Err("所选架构与已有 prefix 不符".into()); }
  if umu && arch == "win32" { return Err("Proton/UMU 不支持 win32 prefix".into()); }
  environment.insert("WINEPREFIX".into(), prefix.to_string_lossy().into_owned());
  environment.insert("WINEARCH".into(), arch.into());
  if !options.debug.is_empty() { environment.insert("WINEDEBUG".into(), options.debug.clone()); }
  for (value, key) in [(options.esync, "WINEESYNC"), (options.fsync, "WINEFSYNC"), (options.fsr, "WINE_FULLSCREEN_FSR"), (options.large_address_aware, "WINE_LARGE_ADDRESS_AWARE")]
  {
    if let Some(value) = value { environment.insert(key.into(), if value { "1" } else { "0" }.into()); }
  }
  if !options.dll_overrides.is_empty()
  {
    let mut overrides = environment.get("WINEDLLOVERRIDES").cloned().unwrap_or_default();
    for (name, value) in &options.dll_overrides
    {
      if name.is_empty() || name.contains(['=', ';', '\0']) || value.contains([';', '\0']) { return Err("DLL overrides 格式无效".into()); }
      if !overrides.is_empty() { overrides.push(';'); }
      overrides.push_str(&format!("{name}={value}"));
    }
    environment.insert("WINEDLLOVERRIDES".into(), overrides);
  }
  for (value, key) in [(&options.battleye_runtime, "PROTON_BATTLEYE_RUNTIME"), (&options.eac_runtime, "PROTON_EAC_RUNTIME")]
  {
    if !value.is_empty()
    {
      let path = util::expand_home(value)?;
      if !path.is_absolute() || !path.is_dir() { return Err(format!("{key} 须为已安装运行时目录")); }
      environment.insert(key.into(), path.to_string_lossy().into_owned());
    }
  }
  if !umu
  {
    if options.wayland || options.hdr { return Err("Proton Wayland/HDR 选项需要 UMU 模式".into()); }
    let program = util::executable(&settings.wine)?;
    if program.file_name().is_some_and(|name| name == "umu-run" || name == "proton")
    { return Err("请在 Wine 选项中选择 umu 模式".into()); }
    environment.insert("WINE".into(), program.to_string_lossy().into_owned());
    return Ok(program);
  }
  if prefix.join("user.reg").exists() && !prefix.join("tracked_files").exists() && !prefix.join("version").exists() && !options.allow_prefix_conversion
  { return Err("此 prefix 可能属于普通 Wine。请使用新 prefix，或显式设置 allow_prefix_conversion=true 允许 Proton 转换".into()); }
  let program = util::executable(if options.umu_program.is_empty() { "umu-run" } else { &options.umu_program })?;
  let proton = if options.proton_path.is_empty() { "GE-Proton".to_string() } else { options.proton_path.clone() };
  let path = util::expand_home(&proton)?;
  if Path::new(&proton).is_absolute() || proton.starts_with('~')
  {
    if !path.join("proton").is_file() { return Err("Proton 目录缺少 proton 启动文件".into()); }
    environment.insert("PROTONPATH".into(), path.to_string_lossy().into_owned());
  }
  else if proton == "GE-Proton" { environment.insert("PROTONPATH".into(), proton); }
  else { return Err("PROTONPATH 须为 Proton 目录绝对路径，或 GE-Proton 自动选择器".into()); }
  environment.remove("WINE");
  environment.insert("GAMEID".into(), if options.game_id.is_empty() { "umu-default".into() } else { options.game_id.clone() });
  if !options.store.is_empty() { environment.insert("STORE".into(), options.store.clone()); }
  let verb = if options.proton_verb.is_empty() { "waitforexitandrun" } else { &options.proton_verb };
  if !matches!(verb, "waitforexitandrun" | "run" | "runinprefix") { return Err("Proton verb 无效".into()); }
  environment.insert("PROTON_VERB".into(), verb.into());
  for (wine, proton) in [("WINEESYNC", "PROTON_NO_ESYNC"), ("WINEFSYNC", "PROTON_NO_FSYNC")]
  { if let Some(value) = environment.get(wine) { environment.insert(proton.into(), if value == "0" { "1" } else { "0" }.into()); } }
  if options.wayland { environment.insert("PROTON_ENABLE_WAYLAND".into(), "1".into()); }
  if options.hdr { environment.insert("PROTON_ENABLE_HDR".into(), "1".into()); }
  if let Some(locale) = environment.get("LC_ALL").cloned() { environment.entry("HOST_LC_ALL".into()).or_insert(locale); }
  Ok(program)
}

pub fn utility(settings: GameSettings, tool: String) -> crate::task::TaskHandle
{
  crate::task::spawn(move |context| {
    if !["winecfg", "regedit", "wineconsole", "control", "taskmgr", "winetricks"].contains(&tool.as_str())
    { return Err("未知 Wine 工具".into()); }
    let mut environment = settings.environment.clone();
    let wine = prepare(&settings, &mut environment)?;
    let (executable, arguments) = if tool == "winetricks"
    {
      if settings.wine_options.mode == "umu" { return Err("UMU 的 Winetricks 需使用其支持的外部入口，暂不自动调用".into()); }
      (util::executable("winetricks")?, vec![])
    }
    else if settings.wine_options.mode == "umu" { (wine, vec![tool]) }
    else
    {
      let sibling = wine.parent().unwrap_or(Path::new("/")).join(&tool);
      if sibling.is_file() && tool != "control" && tool != "taskmgr" { (util::executable(&sibling.to_string_lossy())?, vec![]) }
      else { (wine, vec![tool]) }
    };
    crate::process::run(crate::types::LaunchSpec { executable, arguments, working_directory: None, environment, ..Default::default() }, context)
  })
}
