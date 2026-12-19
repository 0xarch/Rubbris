use std::{cell::{Cell, RefCell}, rc::Rc};
use adw::prelude::*;
use crate::types::{LocalRunner, WineOptions};

#[derive(Clone)]
pub struct WineControls
{
  pub widget: gtk::Box,
  pub scan: gtk::Button,
  mode: gtk::ComboBoxText,
  versions: gtk::ComboBoxText,
  discovered: Rc<RefCell<Vec<LocalRunner>>>,
  loading: Rc<Cell<bool>>,
  wine: gtk::Entry,
  umu: gtk::Entry,
  proton: gtk::Entry,
  game_id: gtk::Entry,
  store: gtk::Entry,
  verb: gtk::ComboBoxText,
  conversion: gtk::CheckButton,
  debug: gtk::Entry,
  esync: gtk::ComboBoxText,
  fsync: gtk::ComboBoxText,
  fsr: gtk::ComboBoxText,
  large: gtk::ComboBoxText,
  overrides: gtk::TextView,
  loaded: Rc<RefCell<WineOptions>>,
  registry: Vec<(&'static str, gtk::ComboBoxText)>,
  desktop_size: gtk::Entry,
  dpi: gtk::Entry,
  dlls: Vec<(&'static str, gtk::ComboBoxText, gtk::Entry)>,
  battleye_enabled: gtk::ComboBoxText,
  eac_enabled: gtk::ComboBoxText,
  client: gtk::Entry,
  system_winetricks: gtk::Switch,
  hdr: gtk::Switch,
  battleye: gtk::Entry,
  eac: gtk::Entry,

}

fn toggle() -> gtk::ComboBoxText
{
  let combo = gtk::ComboBoxText::new();
  for (id, text) in [("auto", crate::tr!("Inherit / Default").as_str()), ("on", crate::tr!("Enabled").as_str()), ("off", crate::tr!("Disabled").as_str())]
  { combo.append(Some(id), text); }
  combo.set_active_id(Some("auto")); combo
}

fn set_toggle(combo: &gtk::ComboBoxText, value: Option<bool>)
{
  combo.set_active_id(Some(match value { Some(true) => "on", Some(false) => "off", None => "auto" }));
}

fn get_toggle(combo: &gtk::ComboBoxText) -> Option<bool>
{
  match combo.active_id().as_deref() { Some("on") => Some(true), Some("off") => Some(false), _ => None }
}

impl WineControls
{
  pub fn new(parent: &gtk::Window, wine: &gtk::Entry) -> Self
  {
    let widget = gtk::Box::new(gtk::Orientation::Vertical, 14);
    let compatibility = super::widgets::group(crate::tr!("Compatibility tools").as_str(), crate::tr!("Select an installed version or enter an executable path.").as_str()); widget.append(&compatibility);
    let mode = gtk::ComboBoxText::new(); mode.append(Some("wine"), "Wine"); mode.append(Some("umu"), "Proton"); mode.set_active_id(Some("wine"));
    let versions = gtk::ComboBoxText::new(); versions.set_hexpand(true); versions.append(Some("manual"), crate::tr!("Manual path / Current configuration").as_str()); versions.set_active_id(Some("manual"));
    for cell in versions.cells()
    {
      if let Ok(text) = cell.downcast::<gtk::CellRendererText>() { text.set_max_width_chars(28); text.set_ellipsize(gtk::pango::EllipsizeMode::Middle); }
    }
    let scan = gtk::Button::builder().icon_name("view-refresh-symbolic").build(); scan.set_tooltip_text(Some(crate::tr!("Search Steam libraries, compatibilitytools.d, Lutris runners, Rubbris components and PATH without running discovered executables").as_str()));
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8); row.append(&versions); row.append(&scan);
    compatibility.add(&super::field(crate::tr!("Compatibility tools").as_str(), &row)); compatibility.add(&super::widgets::choice_row(crate::tr!("Launch Mode").as_str(), &mode));
    compatibility.add(&super::field(crate::tr!("Wine executable").as_str(), &super::path_input(parent, wine, false)));
    let proton = super::entry(crate::tr!("Proton directory, installed version or GE-Proton").as_str());
    let umu = super::entry(crate::tr!("Leave blank to find UMU automatically").as_str());
    let game_id = super::entry(crate::tr!("Leave blank to detect the UMU game ID").as_str()); let store = super::entry(crate::tr!("Optional: steam, etc.").as_str());
    let verb = gtk::ComboBoxText::new();
    for (id, label) in [("", crate::tr!("Default (initialize, then launch)").as_str()), ("waitforexitandrun", "waitforexitandrun"), ("run", "run"), ("runinprefix", "runinprefix")]
    { verb.append(Some(id), label); } verb.set_active_id(Some(""));
    let umu_fields = super::widgets::group(crate::tr!("Proton and UMU").as_str(), crate::tr!("A separate prefix is recommended for Proton.").as_str());
    umu_fields.add(&super::field(crate::tr!("Proton directory or version").as_str(), &super::path_input(parent, &proton, true)));
    umu_fields.add(&super::field(crate::tr!("UMU executable").as_str(), &super::path_input(parent, &umu, false)));
    umu_fields.add(&super::field(crate::tr!("UMU game ID").as_str(), &game_id)); umu_fields.add(&super::field(crate::tr!("Source store").as_str(), &store)); umu_fields.add(&super::field(crate::tr!("Proton launch method").as_str(), &verb));
    let conversion = gtk::CheckButton::with_label(crate::tr!("Allow Proton to convert an existing Wine prefix (a separate prefix is recommended)").as_str()); conversion.set_tooltip_text(Some(crate::tr!("Conversion may modify the prefix. Switching versions does not undo those changes.").as_str())); umu_fields.add(&super::widgets::check(crate::tr!("Allow conversion of an existing Wine prefix").as_str(), &conversion));
    widget.append(&umu_fields); umu_fields.set_sensitive(false);
    let wine_entry = wine.clone(); mode.connect_changed(move |mode| { let umu = mode.active_id().as_deref() == Some("umu"); umu_fields.set_sensitive(umu); wine_entry.set_sensitive(!umu); });
    let tuning = super::widgets::group(crate::tr!("Compatibility and Display").as_str(), crate::tr!("Unspecified options use runner defaults.").as_str()); widget.append(&tuning);
    let debug = super::entry(crate::tr!("Optional WINEDEBUG value, e.g. -all, +all or +seh").as_str()); tuning.add(&super::field(crate::tr!("Wine debug output").as_str(), &debug));
    let (esync, fsync, fsr, large) = (toggle(), toggle(), toggle(), toggle());
    for (label, combo) in [(crate::tr!("Esync").as_str(), &esync), (crate::tr!("Fsync").as_str(), &fsync), (crate::tr!("Wine FSR").as_str(), &fsr), (crate::tr!("Large address awareness").as_str(), &large)] { tuning.add(&super::field(label, combo)); }
    let hdr = gtk::Switch::new();
    tuning.add(&super::widgets::toggle(&crate::tr!("Proton HDR"), &hdr));
    let client = super::entry(&crate::tr!("Optional client executable"));
    tuning.add(&super::field(&crate::tr!("Start client before game"), &super::path_input(parent, &client, false)));
    let system_winetricks = gtk::Switch::new();
    tuning.add(&super::widgets::toggle(&crate::tr!("Use system Winetricks"), &system_winetricks));

    let drivers = super::widgets::group(&crate::tr!("Wine prefix settings"),
      &crate::tr!("Unset options leave the prefix unchanged. Select Auto to restore the default driver."));
    widget.append(&drivers);
    let mut registry = Vec::new();
    for (key, label, choices) in [
      ("Graphics", crate::tr!("Graphics driver"), &["auto", "wayland", "x11"][..]),
      ("Audio", crate::tr!("Audio driver"), &["auto", "pulse", "alsa", "oss"][..]),
      ("MouseWarpOverride", crate::tr!("Mouse warp override"), &["auto", "enable", "disable", "force"][..]),
      ("Desktop", crate::tr!("Virtual desktop"), &["true", "false"][..]),
      ("Dpi", crate::tr!("DPI scaling"), &["true", "false"][..]),
      ("ShowCrashDialog", crate::tr!("Show crash dialogs"), &["true", "false"][..]),
      ("desktop_integration", crate::tr!("Link desktop folders"), &["true", "false"][..]),
      ("autoconf_joypad", crate::tr!("Configure game controllers"), &["true", "false"][..]),
    ]
    {
      let combo = gtk::ComboBoxText::new();
      combo.append(Some(""), &crate::tr!("Keep existing"));
      for &choice in choices
      {
        let text = match choice {
          "true" => crate::tr!("Enabled"), "false" => crate::tr!("Disabled"), "auto" => crate::tr!("Auto"),
          "wayland" => "Wayland".into(), "x11" => "X11".into(), "pulse" => "PulseAudio".into(),
          "alsa" => "ALSA".into(), "oss" => "OSS".into(), other => other.into(),
        };
        combo.append(Some(choice), &text);
      }
      combo.set_active(Some(0));
      drivers.add(&super::widgets::choice_row(&label, &combo));
      registry.push((key, combo));
    }
    let desktop_size = super::entry("1024x768");
    let dpi = super::entry("96");
    drivers.add(&super::field(&crate::tr!("Virtual desktop size"), &desktop_size));
    drivers.add(&super::field(&crate::tr!("DPI"), &dpi));

    let components = super::widgets::group(&crate::tr!("Graphics components"),
      &crate::tr!("Specify an installed version or directory. Proton manages its own DXVK, VKD3D and NVAPI libraries."));
    widget.append(&components);
    let mut dlls = Vec::new();
    for (key, label) in [("dxvk", "DXVK"), ("vkd3d", "VKD3D-Proton"), ("dxvk-nvapi", "DXVK-NVAPI"),
      ("d3d_extras", "D3D Extras"), ("dgvoodoo2", "dgVoodoo2")]
    {
      let enabled = toggle();
      let path = super::entry(&crate::tr!("Automatic"));
      components.add(&super::widgets::choice_row(label, &enabled));
      components.add(&super::field(&crate::tr!("Version or directory"), &super::path_input(parent, &path, true)));
      dlls.push((key, enabled, path));
    }
    let overrides = gtk::TextView::builder().monospace(true).build();
    widget.append(&super::widgets::text_group(crate::tr!("DLL overrides").as_str(), crate::tr!("One DLL=load-order per line, e.g. d3d11=n,b.").as_str(), &overrides));
    let anticheat = super::widgets::group(crate::tr!("Anti-Cheat Runtimes").as_str(), crate::tr!("Use installed runtime directories.").as_str()); widget.append(&anticheat);
    let (battleye_enabled, eac_enabled) = (toggle(), toggle());
    anticheat.add(&super::widgets::choice_row("BattlEye", &battleye_enabled));
    anticheat.add(&super::widgets::choice_row("Easy Anti-Cheat", &eac_enabled));
    let battleye = super::entry(crate::tr!("Installed BattlEye runtime directory (optional)").as_str()); let eac = super::entry(crate::tr!("Installed EAC runtime directory (optional)").as_str());
    anticheat.add(&super::field(crate::tr!("BattlEye").as_str(), &super::path_input(parent, &battleye, true))); anticheat.add(&super::field(crate::tr!("EAC").as_str(), &super::path_input(parent, &eac, true)));
    let controls = Self { widget, scan, mode, versions, discovered: Rc::new(RefCell::new(vec![])), loading: Rc::new(Cell::new(false)), wine: wine.clone(),
      umu, proton, game_id, store, verb, conversion, debug, esync, fsync, fsr, large, overrides, hdr, battleye, eac,
      loaded: Rc::new(RefCell::new(WineOptions::default())), registry, desktop_size, dpi, dlls, client,
      battleye_enabled, eac_enabled, system_winetricks };
    let selection = controls.clone(); controls.versions.connect_changed(move |combo| {
      if selection.loading.get() { return; }
      if combo.active_id().as_deref() == Some("latest") {
        selection.mode.set_active_id(Some("umu")); selection.proton.set_text("GE-Proton"); return;
      }
      let Some(index) = combo.active_id().and_then(|id| id.parse::<usize>().ok()) else { return; };
      let found = selection.discovered.borrow(); let Some(runner) = found.get(index) else { return; };
      if runner.kind == "wine"
      { selection.mode.set_active_id(Some("wine")); selection.wine.set_text(&runner.path.to_string_lossy()); }
      else if runner.kind == "proton"
      { selection.mode.set_active_id(Some("umu")); selection.proton.set_text(&runner.path.to_string_lossy()); }
      else { selection.mode.set_active_id(Some("umu")); selection.umu.set_text(&runner.path.to_string_lossy()); }
      combo.set_tooltip_text(Some(&runner.path.to_string_lossy()));
    });
    controls
  }

  pub fn found(&self, runners: Vec<LocalRunner>)
  {
    self.loading.set(true); self.versions.remove_all(); self.versions.append(Some("manual"), crate::tr!("Manual path / Current configuration").as_str());
    self.versions.append(Some("latest"), &crate::tr!("GE-Proton (Latest)"));
    for (index, runner) in runners.iter().enumerate()
    { self.versions.append(Some(&index.to_string()), &crate::tr!("{kind} · {name} · {source}", kind = runner.kind, name = runner.name, source = runner.source)); }
    if self.umu.text().is_empty() && let Some(umu) = runners.iter().find(|r| r.kind == "umu") { self.umu.set_text(&umu.path.to_string_lossy()); }
    *self.discovered.borrow_mut() = runners;
    self.match_current(); self.loading.set(false);
  }

  fn match_current(&self)
  {
    let proton = self.mode.active_id().as_deref() == Some("umu");
    let path = std::path::PathBuf::from(if proton { self.proton.text().to_string() } else { self.wine.text().to_string() });
    if proton && matches!(path.to_str(), Some("" | "GE-Proton" | "ge-proton"))
    { self.versions.set_active_id(Some("latest")); return; }
    let found = self.discovered.borrow();
    let selected = found.iter().position(|runner| runner.kind == if proton { "proton" } else { "wine" } && runner.path == path);
    self.versions.set_active_id(Some(&selected.map(|i| i.to_string()).unwrap_or_else(|| "manual".into())));
  }

  pub fn load(&self, options: &WineOptions)
  {
    self.loading.set(true); self.mode.set_active_id(Some(if options.mode == "umu" { "umu" } else { "wine" }));
    self.umu.set_text(&options.umu_program); self.proton.set_text(&options.proton_path); self.game_id.set_text(&options.game_id); self.store.set_text(&options.store);
    self.verb.set_active_id(Some(&options.proton_verb)); self.conversion.set_active(options.allow_prefix_conversion); self.debug.set_text(&options.debug);
    set_toggle(&self.esync, options.esync); set_toggle(&self.fsync, options.fsync); set_toggle(&self.fsr, options.fsr); set_toggle(&self.large, options.large_address_aware);
    *self.loaded.borrow_mut() = options.clone();
    self.client.set_text(&options.client_exe);
    self.system_winetricks.set_active(options.system_winetricks);
    let value = |key: &str| options.registry.get(key).map(String::as_str).unwrap_or_default();
    for &(key, ref combo) in &self.registry
    {
      let selection = if key == "Graphics" && options.wayland { "wayland" } else { value(key) };
      if !combo.set_active_id(Some(selection)) { combo.set_active(Some(0)); }
    }
    self.desktop_size.set_text(value("WineDesktop"));
    self.dpi.set_text(value("ExplicitDpi"));
    for (key, enabled, path) in &self.dlls
    {
      let setting = match *key {
        "dxvk" => options.dxvk, "vkd3d" => options.vkd3d, "dxvk-nvapi" => options.dxvk_nvapi,
        "d3d_extras" => options.d3d_extras, _ => options.dgvoodoo2,
      };
      set_toggle(enabled, setting);
      path.set_text(options.components.get(*key).or_else(|| options.versions.get(*key)).map(String::as_str).unwrap_or_default());
    }
    set_toggle(&self.battleye_enabled, options.battleye);
    set_toggle(&self.eac_enabled, options.eac);
    self.hdr.set_active(options.hdr); self.battleye.set_text(&options.battleye_runtime); self.eac.set_text(&options.eac_runtime);
    self.overrides.buffer().set_text(&options.dll_overrides.iter().map(|(k,v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n"));
    self.match_current(); self.loading.set(false);
  }

  pub fn read(&self) -> Result<WineOptions, String>
  {
    let buffer = self.overrides.buffer();
    let dll_overrides = crate::game::parse_environment(&buffer.text(&buffer.start_iter(), &buffer.end_iter(), false))?;
    let mut result = WineOptions { mode: self.mode.active_id().map(|s| s.to_string()).unwrap_or_else(|| "wine".into()),
      umu_program: self.umu.text().into(), proton_path: self.proton.text().into(), game_id: self.game_id.text().into(), store: self.store.text().into(),
      proton_verb: self.verb.active_id().map(|s| s.to_string()).unwrap_or_default(), allow_prefix_conversion: self.conversion.is_active(), debug: self.debug.text().into(),
      esync: get_toggle(&self.esync), fsync: get_toggle(&self.fsync), fsr: get_toggle(&self.fsr), large_address_aware: get_toggle(&self.large),
      dll_overrides, hdr: self.hdr.is_active(), battleye_runtime: self.battleye.text().into(), eac_runtime: self.eac.text().into(),
      client_exe: self.client.text().into(), system_winetricks: self.system_winetricks.is_active(),
      battleye: get_toggle(&self.battleye_enabled), eac: get_toggle(&self.eac_enabled),
      ..self.loaded.borrow().clone()
    };
    for (key, combo) in &self.registry
    {
      let value = combo.active_id().unwrap_or_default();
      if value.is_empty() { result.registry.remove(*key); }
      else { result.registry.insert((*key).into(), value.into()); }
    }
    result.wayland = result.registry.get("Graphics").is_some_and(|value| value == "wayland");
    for (key, field) in [("WineDesktop", &self.desktop_size), ("ExplicitDpi", &self.dpi)]
    {
      if field.text().is_empty() { result.registry.remove(key); }
      else { result.registry.insert(key.into(), field.text().into()); }
    }
    for (key, enabled, entry) in &self.dlls
    {
      let setting = match *key {
        "dxvk" => &mut result.dxvk, "vkd3d" => &mut result.vkd3d, "dxvk-nvapi" => &mut result.dxvk_nvapi,
        "d3d_extras" => &mut result.d3d_extras, _ => &mut result.dgvoodoo2,
      };
      *setting = get_toggle(enabled);
      result.components.remove(*key);
      result.versions.remove(*key);
      let text = entry.text();
      if text.is_empty() { continue; }
      let path = crate::util::expand_home(&text)?;
      if path.is_absolute() { result.components.insert((*key).into(), text.into()); }
      else if !text.contains('/') && !matches!(text.as_str(), "." | "..") { result.versions.insert((*key).into(), text.into()); }
      else { return Err(crate::tr!("Specify an installed version or an absolute component directory")); }
    }
    Ok(result)
  }
}
