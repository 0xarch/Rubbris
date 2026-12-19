use std::sync::Arc;
use crate::{storage::state::Store, task::{self, TaskHandle}, types::{AppData, TaskEvent}};

pub fn load(store: Arc<Store>, fallback: AppData) -> TaskHandle
{
  task::spawn(move |context| {
    let mut data = store.load()?.unwrap_or(fallback);
    for game in &mut data.games {crate::plugin::ensure_id(&mut game.settings);}
    restore_runners(&mut data, &context);
    crate::plugin::discover(&data, &context)?;
    context.events.send(TaskEvent::Loaded(Box::new(data))).map_err(|e| e.to_string())?;
    Ok(crate::tr!("Library and settings loaded"))
  })
}

pub fn save(store: Arc<Store>, data: AppData, fingerprint: String) -> TaskHandle
{
  task::spawn(move |context| {
    context.check()?;
    store.save(data)?;
    context.events.send(TaskEvent::Saved(fingerprint)).map_err(|e| e.to_string())?;
    Ok(crate::tr!("Library and settings saved"))
  })
}

// A legacy import stored unresolved version labels and sometimes interpreted
// wine-lutris-GE-Proton as a Proton build. Keep explicit runner overrides.
fn restore_runners(data: &mut AppData, context: &crate::context::TaskContext)
{
  use crate::storage::discovery::{self, RunnerDirectories};
  let directories = std::cell::OnceCell::new();
  let config = crate::util::expand_home(&data.config).ok().filter(|p| p.is_absolute());
  for game in &mut data.games
  {
    let s = &mut game.settings;
    if s.source != "lutris" || s.runner != "wine" || s.provider.is_some() || game.error.is_some() { continue; }
    // These generated tips were serialized in the interface language.
    s.notes.retain(|note| !["Launch uses existing prefix components without automatically installing",
      "启动使用 prefix 已有组件，", "UMU selected for this Proton entry;", "Proton 条目已选择 UMU；",
      "This entry uses Proton/UMU; version ", "此条目使用 Proton/UMU；",
      "Lutris did not specify a Wine version;", "Lutris 未显式指定 Wine 版本，"]
      .iter().any(|prefix| note.starts_with(prefix)));
    let options = &s.wine_options;
    let path = std::path::Path::new(&s.wine);
    let version = if options.mode == "umu" && !path.is_absolute() && !s.wine.is_empty()
      && s.wine == options.proton_path && !s.wine.contains('/') { s.wine.clone() }
    else if options.mode.is_empty() && matches!(s.wine.as_str(), "" | "umu-run" | "umu_run.py") { s.wine.clone() }
    else if options.mode.is_empty() && path.is_absolute() && path.ends_with("bin/wine") && !path.exists()
      && let Some(dir) = path.parent().and_then(std::path::Path::parent)
      && dir.parent().is_some_and(|p| p.ends_with("wine"))
      && let Some(version) = dir.file_name().and_then(|v| v.to_str())
      && (discovery::system_wine(version).is_some() || version.starts_with("wine-"))
    { version.to_string() }
    else { continue; };
    let installed = directories.get_or_init(|| {
      let locations = discovery::locations(&data.runners, &data.component_root)?;
      RunnerDirectories::new(locations, config.as_deref(), Some(context))
    });
    let Ok(installed) = installed else { continue; };
    let mut resolved = s.clone();
    resolved.wine = version;
    if crate::runtime::resolve_installed(&mut resolved, installed).is_ok()
    {
      if resolved.wine_options.mode == "wine" { resolved.wine_options.proton_path.clear(); }
      *s = resolved;
    }
  }
}
