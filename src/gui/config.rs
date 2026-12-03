use std::{cell::{Cell, RefCell}, rc::Rc, time::{Duration, Instant}};
use adw::prelude::*;
use crate::types::{GameSettings, LibraryGame};
use super::{enhancements::ToolControls, wine_options::WineControls, execution_options::ExecutionControls};

#[derive(Clone)]
pub struct GameForm
{
  pub window: gtk::Window,
  pub apply: gtk::Button,
  pub remove: gtk::Button,
  source: Rc<RefCell<String>>,
  favorite: gtk::CheckButton,
  categories: super::categories::Picker,
  remove_data_row: adw::ActionRow,
  pub remove_data: gtk::Button,
  pub create_data: gtk::Button,
  managed_directory: gtk::Entry,
  saved: Rc<RefCell<String>>,
  pending: Rc<RefCell<Option<(String, Instant)>>>,
  closing: Rc<Cell<bool>>,
  pub wine: gtk::Entry,
  pub runtime: gtk::Entry,
  name: gtk::Entry,
  icon: gtk::Entry,
  banner: gtk::Entry,
  steam_app_id: Rc<RefCell<String>>,
  game_id: Rc<RefCell<String>>,
  loading: Rc<std::cell::Cell<bool>>,
  provider: Rc<RefCell<Option<crate::plugin_api::ProviderGame>>>,
  plugin_fields: adw::PreferencesGroup,
  plugin_rows:Rc<RefCell<Vec<adw::PreferencesRow>>>,
  shared_fields:adw::PreferencesGroup,
  shared_rows:Rc<RefCell<Vec<adw::PreferencesRow>>>,
  override_shared:gtk::Switch,
  override_launch:gtk::Switch,
  overrides_group:adw::PreferencesGroup,
  launch_fields:gtk::Box,
  pub resources: gtk::Button,
  resource_row: adw::ActionRow,
  core_rows:Vec<adw::ActionRow>,
  pub configure_emulator: gtk::Button,
  plugin_inputs: Rc<RefCell<Vec<(String, super::plugin_ui::Input)>>>,
  full_icon_card: Rc<std::cell::Cell<bool>>,
  playtime: Rc<std::cell::Cell<u64>>,
  runner: gtk::ComboBoxText,
  executable: gtk::Entry,
  arguments: gtk::Entry,
  directory: gtk::Entry,
  prefix: gtk::Entry,
  arch: gtk::ComboBoxText,
  environment: gtk::TextView,
  execution: ExecutionControls,
  pub wine_options: WineControls,
  tools: ToolControls,
  error: gtk::Label,
  notes: Rc<RefCell<Vec<String>>>,
}

impl GameForm
{
  pub fn new(parent: &gtk::ApplicationWindow) -> Self
  {
    let shell = super::widgets::WindowShell::new(parent, &crate::tr!("Game Settings"), 900, 700);
    let window = shell.window.clone();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let stack = adw::ViewStack::new(); stack.set_vexpand(true); stack.set_hexpand(true);
    super::widgets::view_switcher(&shell,&stack,&crate::tr!("Game Settings")); root.append(&stack);
    let info = gtk::Box::new(gtk::Orientation::Vertical, 16);
    let name = super::entry(&crate::tr!("Game name"));
    let runner = gtk::ComboBoxText::new(); for (id, label) in crate::types::RUNNERS { runner.append(Some(id), &crate::tr!(label)); } runner.set_active_id(Some("linux"));
    let executable = super::entry(&crate::tr!("Select game executable"));
    let arguments = super::entry(&crate::tr!("Supports quotes; shell expansion is not performed"));
    let directory = super::entry(&crate::tr!("Leave blank to use the executable's directory"));
    let icon = super::entry(&crate::tr!("Game icon (optional)")); let banner = super::entry(&crate::tr!("Details banner (optional)"));
    info.append(&super::field(&crate::tr!("Name"), &name)); info.append(&super::field(&crate::tr!("Runner"), &runner));
    let core_rows=vec![super::field(&crate::tr!("Executable"), &super::path_input(&window, &executable, false)),super::field(&crate::tr!("Launch arguments"), &arguments),super::field(&crate::tr!("Working directory"), &super::path_input(&window, &directory, true))];
    for row in &core_rows {info.append(row);}
    let resources = gtk::Button::builder().icon_name("folder-download-symbolic").tooltip_text(crate::tr!("Emulators and cores")).build();
    let configure_emulator=gtk::Button::builder().icon_name("preferences-system-symbolic").tooltip_text(crate::tr!("Open emulator for this game")).build();
    let resource_row=super::widgets::action(&crate::tr!("Emulators and cores"), &crate::tr!("Download tools or configure this game’s emulator profile"), &resources);
    resource_row.add_suffix(&configure_emulator); info.append(&resource_row);
    let plugin_fields = super::widgets::group("",""); plugin_fields.set_visible(false); info.append(&plugin_fields);
    let collection = super::widgets::group(&crate::tr!("Favorites and Categories"), &crate::tr!("Separate category names with commas or newlines. A game can belong to multiple categories."));
    let favorite = gtk::CheckButton::new(); collection.add(&super::widgets::check(&crate::tr!("Favorite game"), &favorite));
    let categories = super::categories::Picker::new(); collection.add(&super::field(&crate::tr!("Categories"), &categories.button)); info.append(&collection);
    let management = super::widgets::group(&crate::tr!("Library Management"), "");
    let remove = gtk::Button::with_label(&crate::tr!("Delete Record…"));  remove.set_valign(gtk::Align::Center);
    let row = adw::ActionRow::builder().title(crate::tr!("Remove Game")).subtitle(crate::tr!("Keep game files and platform installation records")).build(); row.add_suffix(&remove); management.add(&row);
    let managed_directory = super::entry(&crate::tr!("No managed directory created")); managed_directory.set_editable(false);
    let create_data = gtk::Button::builder().icon_name("folder-new-symbolic").tooltip_text(crate::tr!("Create a Rubbris game data directory")).valign(gtk::Align::Center).build();
    let location = super::field(&crate::tr!("Game data directory"), &managed_directory); location.add_suffix(&create_data); management.add(&location);
    let remove_data = gtk::Button::with_label(&crate::tr!("Delete Data and Record…")); remove_data.add_css_class("destructive-action"); remove_data.set_valign(gtk::Align::Center);
    let remove_data_row = adw::ActionRow::builder().title(crate::tr!("Remove Managed Game")).subtitle(crate::tr!("Move only data directories created by Rubbris to Trash")).build(); remove_data_row.add_suffix(&remove_data); management.add(&remove_data_row); info.append(&management);
    let runtime_page = gtk::Box::new(gtk::Orientation::Vertical, 16);
    let wine = super::entry(&crate::tr!("Absolute Wine executable path or command in PATH")); wine.set_text("wine");
    let prefix = super::entry(&crate::tr!("Absolute Wine prefix path"));
    let arch = gtk::ComboBoxText::new(); for id in ["auto", "win32", "win64"] { arch.append(Some(id), id); } arch.set_active_id(Some("auto"));
    let wine_fields = super::widgets::group(&crate::tr!("Wine Prefix"), "");

    wine_fields.add(&super::field(&crate::tr!("Wine Prefix"), &super::path_input(&window, &prefix, true)));
    wine_fields.add(&super::field(&crate::tr!("Prefix architecture"), &arch));
    runtime_page.append(&wine_fields);
    let runtime = super::entry(&crate::tr!("Optional: a shared-library directory or a directory containing lib / lib64"));
    let runtime_group = super::widgets::group(&crate::tr!("Library Runtime"), &crate::tr!("Native applications and Wine can both use a shared-library runtime."));
    runtime_group.add(&super::field(&crate::tr!("Runtime directory"), &super::path_input(&window, &runtime, true)));
    let wine_options = WineControls::new(&window, &wine);
    while let Some(section) = wine_options.widget.first_child()
    { wine_options.widget.remove(&section); runtime_page.append(&section); }

    let tools = ToolControls::new();
    let advanced = gtk::Box::new(gtk::Orientation::Vertical, 16);
    let override_shared=gtk::Switch::new();let shared_override_row=super::widgets::toggle(&crate::tr!("Override Shared Emulator Settings"),&override_shared);
    let override_launch=gtk::Switch::new();let launch_override_row=super::widgets::toggle(&crate::tr!("Override Plugin Launch Settings"),&override_launch);
    let overrides=super::widgets::group(&crate::tr!("Per-Game Overrides"),&crate::tr!("Shared emulator and launch settings are managed in plugin preferences"));overrides.add(&shared_override_row);overrides.add(&launch_override_row);advanced.append(&overrides);
    let shared_fields=super::widgets::group(&crate::tr!("Emulator Overrides"),"");shared_fields.set_visible(false);advanced.append(&shared_fields);
    override_shared.bind_property("active",&shared_fields,"sensitive").sync_create().build();
    let launch_fields=gtk::Box::new(gtk::Orientation::Vertical,16);launch_fields.append(&runtime_group);
    let environment = gtk::TextView::builder().monospace(true).wrap_mode(gtk::WrapMode::None).build();
    let execution = ExecutionControls::new(&window);
    while let Some(section)=execution.widget.first_child() {execution.widget.remove(&section);launch_fields.append(&section);}
    while let Some(section)=tools.widget.first_child() {tools.widget.remove(&section);launch_fields.append(&section);}
    launch_fields.append(&super::widgets::text_group(&crate::tr!("Environment Variables"),&crate::tr!("One KEY=VALUE per line. Applies only to this game and its child processes."),&environment));
    // Put groups directly in the page; an unparented controller preserves
    // collective sensitivity without flattening row styling.
    while let Some(section)=launch_fields.first_child() {launch_fields.remove(&section);launch_fields.bind_property("sensitive",&section,"sensitive").sync_create().build();advanced.append(&section);}
    for (id, label, child) in [("info", crate::tr!("Game Information"), info), ("runtime", crate::tr!("Wine"), runtime_page), ("advanced",crate::tr!("Advanced"),advanced)]
    {
      let page = adw::PreferencesPage::new();
      let mut pending: Option<adw::PreferencesGroup> = None;
      // Preserve section ordering and keep dynamic containers intact.
      while let Some(widget) = child.first_child()
      {
        child.remove(&widget);
        if let Ok(existing) = widget.clone().downcast::<adw::PreferencesGroup>()
        {
          if let Some(group) = pending.take() { page.add(&group); }
          page.add(&existing);
        }
        else
        {
          let group = pending.get_or_insert_with(|| super::widgets::group(&if id == "info" { crate::tr!("Game Properties") } else { label.clone() }, ""));
          group.add(&widget);
        }
      }
      if let Some(group) = pending { page.add(&group); }
      let tab = stack.add_titled(&page, Some(id), &label);
      tab.set_icon_name(Some(match id { "info" => "applications-games-symbolic", "runtime" => "application-x-executable-symbolic", "execution" => "system-run-symbolic", "display" => "video-display-symbolic", _ => "utilities-terminal-symbolic" }));
      if id == "runtime"
      {
        tab.set_visible(false);
        let stack = stack.clone();
        runner.connect_changed(move |selection| {
          let wine = selection.active_id().as_deref() == Some("wine");
          if !wine && stack.visible_child_name().as_deref() == Some("runtime") { stack.set_visible_child_name("info"); }
          tab.set_visible(wine);
        });
      }
    }
    let error = gtk::Label::new(None); error.set_wrap(true); error.set_xalign(0.0); error.add_css_class("error"); error.set_visible(false); super::margins(&error, 12); root.append(&error);
    let apply = gtk::Button::new();
    shell.content(&root);
    let closing = Rc::new(Cell::new(false));
    let close_pending = closing.clone(); window.connect_close_request(move |_| { close_pending.set(true); gtk::glib::Propagation::Proceed });
    let initial = name.downgrade(); window.connect_map(move |_| { if let Some(name) = initial.upgrade() { name.grab_focus(); } });
    let form = Self { loading: Rc::new(std::cell::Cell::new(false)), game_id: Rc::new(RefCell::new(String::new())), provider: Rc::new(RefCell::new(None)), plugin_fields, plugin_rows:Rc::new(RefCell::new(vec![])), shared_fields,shared_rows:Rc::new(RefCell::new(vec![])),override_shared,override_launch,overrides_group:overrides,launch_fields, resources, resource_row, core_rows, configure_emulator, plugin_inputs: Rc::new(RefCell::new(vec![])), source: Rc::new(RefCell::new(String::new())), favorite, categories, remove_data_row, remove_data, create_data, managed_directory, steam_app_id: Rc::new(RefCell::new(String::new())), window, apply, remove, saved: Rc::new(RefCell::new(String::new())), pending: Rc::new(RefCell::new(None)), closing, wine, runtime, name, icon, banner, full_icon_card: Rc::new(std::cell::Cell::new(false)), playtime: Rc::new(std::cell::Cell::new(0)), runner, executable, arguments, directory, prefix, arch, environment, execution, wine_options, tools, error, notes: Rc::new(RefCell::new(vec![])) };
    let fields=form.launch_fields.clone();let provider=form.provider.clone();form.override_launch.connect_active_notify(move |toggle|fields.set_sensitive(provider.borrow().is_none() || toggle.is_active()));
    let changed=form.clone();form.runner.connect_changed(move |_| {
      if changed.loading.get() {return;}
      let Some(id)=changed.runner.active_id() else {return;};
      if crate::plugin::game_types().iter().any(|kind|kind.id==id) {
        if changed.provider.borrow().as_ref().is_none_or(|p|p.type_id!=id) {
          *changed.provider.borrow_mut()=Some(crate::plugin_api::ProviderGame {plugin_id:id.split(':').next().unwrap_or("").into(),type_id:id.to_string(),schema:1,data:serde_json::json!({}),..Default::default()});
        }
      } else {*changed.provider.borrow_mut()=None;}
      changed.render_provider_fields();
    });
    form
  }

  pub fn load(&self, game: &LibraryGame)
  {
    self.loading.set(true);
    let resolved=crate::plugin::launch_settings(&game.settings).unwrap_or_else(|_|game.settings.clone());
    let s = &resolved;
    *self.game_id.borrow_mut() = s.game_id.clone();
    *self.provider.borrow_mut() = s.provider.clone();
    self.runner.remove_all();
    for (id,label) in crate::types::RUNNERS { self.runner.append(Some(id), &crate::tr!(label)); }
    for kind in crate::plugin::game_types() { self.runner.append(Some(&kind.id), &crate::plugin::type_name(&kind.id)); }
    if s.provider.is_some() && !crate::plugin::game_types().iter().any(|kind| kind.id==s.runner) { self.runner.append(Some(&s.runner), &s.runner); }
    *self.source.borrow_mut() = s.source.clone();
    self.render_provider_fields();
    self.favorite.set_active(s.favorite); self.categories.load(&s.categories, &s.categories);
    self.remove_data_row.set_visible(s.source == "rubbris" && s.provider.is_none());
    self.managed_directory.set_text(&s.managed_directory);
    self.remove_data.set_sensitive(!s.managed_directory.is_empty());
    self.create_data.set_sensitive(s.source == "rubbris" && s.managed_directory.is_empty());
    *self.steam_app_id.borrow_mut() = s.steam_app_id.clone();
    self.full_icon_card.set(s.full_icon_card);
    self.name.set_text(&game.name); self.icon.set_text(&s.icon_path); self.banner.set_text(&s.banner_path); self.playtime.set(s.playtime_seconds);
    if !self.runner.set_active_id(Some(&s.runner)) { self.runner.set_active(None); }
    self.executable.set_text(&s.executable); self.arguments.set_text(&s.arguments); self.directory.set_text(&s.working_directory);
    self.runner.set_sensitive(s.provider.is_none());
    self.executable.set_sensitive(s.provider.is_none()); self.arguments.set_sensitive(s.provider.is_none());
    let resolved = s.wine_options.mode == "umu" || s.wine.starts_with('/') || matches!(s.wine.as_str(), "wine" | "wine64");
    self.wine.set_text(if resolved { &s.wine } else { "" }); self.prefix.set_text(&s.prefix);
    self.arch.set_active_id(Some(if s.arch.is_empty() { "auto" } else { &s.arch })); self.runtime.set_text(&s.runtime_directory);
    self.environment.buffer().set_text(&s.environment.iter().map(|(k,v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n"));
    self.wine_options.load(&s.wine_options);
    self.execution.load(&s.execution);
    self.tools.load(&s.tools); *self.notes.borrow_mut() = s.notes.clone();
    self.error.set_visible(false);
    *self.saved.borrow_mut() = self.read().ok().and_then(|game| serde_json::to_string(&game).ok()).unwrap_or_default();
    self.pending.borrow_mut().take(); self.closing.set(false); self.loading.set(false);
  }

  pub fn suspend(&self) {self.closing.set(true);}

  pub fn resource_target(&self)->Option<(String,Option<String>)>
  {
    let provider=self.provider.borrow();let provider=provider.as_ref()?;
    if provider.type_id.starts_with("org.rubbris.atari:libretro_") {return Some(("org.rubbris.retroarch".into(),Some("retroarch".into())));}
    let suffix=provider.type_id.split_once(':')?.1;
    let resource=crate::plugin::registrations().into_iter().find(|registration|registration.manifest.id==provider.plugin_id).and_then(|registration|registration.manifest.resources.into_iter().find(|resource|resource.field=="emulator" && resource.types.iter().any(|kind|kind==suffix)));
    Some((provider.plugin_id.clone(),resource.map(|resource|resource.id)))
  }

  pub fn select_console(&self)
  {
    if let Some(kind)=crate::plugin::game_types().into_iter().find(|kind|kind.id!=crate::plugin_api::STEAM_TYPE) {self.runner.set_active_id(Some(&kind.id));}
  }

  fn render_provider_fields(&self)
  {
    let rows=std::mem::take(&mut *self.plugin_rows.borrow_mut());
    for row in rows {self.plugin_fields.remove(&row);}
    self.plugin_fields.set_visible(false);
    let rows=std::mem::take(&mut *self.shared_rows.borrow_mut());for row in rows {self.shared_fields.remove(&row);}self.shared_fields.set_visible(false);
    let plugin=self.provider.borrow().is_some();self.overrides_group.set_visible(plugin);
    self.override_shared.set_active(self.provider.borrow().as_ref().is_some_and(|provider|provider.override_shared));
    self.override_launch.set_active(self.provider.borrow().as_ref().is_some_and(|provider|provider.override_launch));
    self.launch_fields.set_sensitive(!plugin || self.override_launch.is_active());
    self.plugin_inputs.borrow_mut().clear();
    let resources=self.provider.borrow().as_ref().is_some_and(|provider|crate::plugin::registrations().iter().any(|registration|registration.manifest.id==provider.plugin_id && !registration.manifest.resources.is_empty()));
    self.resource_row.set_visible(resources);
    for row in &self.core_rows {row.set_visible(self.provider.borrow().is_none());}
    self.resources.set_visible(resources);
    self.configure_emulator.set_visible(resources);
    if let Some(provider)=self.provider.borrow().as_ref() && let Some(kind)=crate::plugin::game_types().into_iter().find(|kind|kind.id==provider.type_id) {
      self.plugin_fields.set_title(&crate::plugin::type_name(&provider.type_id));
      self.plugin_fields.set_visible(kind.fields.iter().any(|field|field.scope=="game"));
      self.shared_fields.set_visible(kind.fields.iter().any(|field|field.scope=="shared"));
      let shared=crate::plugin::shared_settings(&provider.type_id);
      for field in kind.fields {
        let external=serde_json::Value::String(provider.external_id.clone());
        let value=if field.id=="external_id" {Some(&external)} else {provider.data.get(&field.id).or_else(||if field.scope=="shared" {shared.get(&field.id)}else{None})};
        let (input,row)=super::plugin_ui::Input::new(&self.window,&provider.plugin_id,&field,value);
        input.set_sensitive(field.id!="external_id" || self.source.borrow().as_str()=="rubbris");
        if field.scope=="shared" {self.shared_fields.add(&row);self.shared_rows.borrow_mut().push(row);}else{self.plugin_fields.add(&row);self.plugin_rows.borrow_mut().push(row);}
        self.plugin_inputs.borrow_mut().push((field.id,input));
      }
    }
  }

  pub fn load_draft(&self, game: &LibraryGame)
  {
    self.load(game);
    // A valid installation draft is not an existing persisted record.
    // Keep it dirty so autosave inserts it without requiring another edit.
    self.saved.borrow_mut().clear();
  }

  pub fn dismiss(&self)
  {
    self.closing.set(false); self.pending.borrow_mut().take();
    self.window.set_visible(false);
  }

  pub fn managed_created(&self, path: &std::path::Path)
  {
    self.managed_directory.set_text(&path.to_string_lossy());
    self.create_data.set_sensitive(false); self.remove_data.set_sensitive(true);
    if self.directory.text().is_empty() { self.directory.set_text(&path.join("files").to_string_lossy()); }
    if self.prefix.text().is_empty() { self.prefix.set_text(&path.join("prefix").to_string_lossy()); }
  }

  pub fn rename_category(&self, old: &str, new: &str, names: &[String])
  {
    let mut selected = self.categories.selected(); let had = selected.iter().any(|name| name == old);
    selected.retain(|name| name != old);
    if had && !new.is_empty() { selected.push(new.into()); }
    self.categories.load(names, &selected);
  }

  pub fn category_choices(&self, names: &[String]) { let selected = self.categories.selected(); self.categories.load(names, &selected); }

  // Shutdown bypasses debounce and insensitive widgets, but only flushes an
  // active editor. Hidden, previously saved forms must not restore stale data.
  pub fn flush(&self) -> Option<LibraryGame>
  {
    if !self.window.is_visible() && !self.closing.get() { return None; }
    let game = match self.read() { Ok(game) => game, Err(error) => { self.error(&error); return None; } };
    let fingerprint = serde_json::to_string(&game).ok()?;
    if *self.saved.borrow() == fingerprint { return None; }
    *self.saved.borrow_mut() = fingerprint;
    self.pending.borrow_mut().take(); self.closing.set(false);
    Some(game)
  }

  pub fn autosave(&self)
  {
    if !self.window.is_sensitive() || (!self.window.is_visible() && !self.closing.get()) { return; }
    let game = match self.read()
    {
      Ok(game) => game,
      Err(error) => { self.error(&error); if !self.window.is_visible() { self.closing.set(false); } return; }
    };
    self.error.set_visible(false);
    let Ok(fingerprint) = serde_json::to_string(&game) else { return; };
    if *self.saved.borrow() == fingerprint { self.closing.set(false); return; }
    if !self.apply.is_sensitive() { return; }
    let ready = {
      let mut pending = self.pending.borrow_mut();
      match pending.as_ref()
      {
        Some((value, since)) if value == &fingerprint => self.closing.get() || since.elapsed() >= Duration::from_millis(500),
        _ => { *pending = Some((fingerprint.clone(), Instant::now())); self.closing.get() }
      }
    };
    if ready
    {
      self.apply.emit_clicked();
      *self.saved.borrow_mut() = fingerprint; self.pending.borrow_mut().take(); self.closing.set(false);
    }
  }

  pub fn read(&self) -> Result<LibraryGame, String>
  {
    if self.game_id.borrow().is_empty() {let mut settings=crate::types::GameSettings::default();crate::plugin::ensure_id(&mut settings);*self.game_id.borrow_mut()=settings.game_id;}
    let runner = self.runner.active_id().ok_or(crate::tr!("Select a native application or Wine"))?;
    let name = self.name.text().trim().to_string();
    if name.is_empty() { return Err(crate::tr!("Enter a game name")); }
    if self.provider.borrow().is_none() && self.executable.text().is_empty() { return Err(crate::tr!("Select the game executable")); }
    let buffer = self.environment.buffer();
    let environment = crate::game::parse_environment(&buffer.text(&buffer.start_iter(), &buffer.end_iter(), false))?;
    let execution = self.execution.read()?;
    let wine_options = self.wine_options.read()?;
    let mut provider=self.provider.borrow().clone();
    if let Some(provider)=&mut provider { provider.override_shared=self.override_shared.is_active();provider.override_launch=self.override_launch.is_active();if !provider.data.is_object() && !self.plugin_inputs.borrow().is_empty() {return Err(crate::tr!("Invalid plugin game data"));} let kind=crate::plugin::game_types().into_iter().find(|kind|kind.id==provider.type_id);
      let mut data=serde_json::Map::new();for (key,input) in self.plugin_inputs.borrow().iter() {
        if key=="external_id" {provider.external_id=input.value().as_str().unwrap_or("").into();}
        else if provider.override_shared || kind.as_ref().is_some_and(|kind|kind.fields.iter().any(|field|field.id==*key && field.scope=="game")) {data.insert(key.clone(),input.value());}
      }
      if !self.plugin_inputs.borrow().is_empty() {provider.data=data.into();} }
    Ok(LibraryGame { name, settings: GameSettings {
      game_id: self.game_id.borrow().clone(), provider,
      managed_directory: self.managed_directory.text().into(), source: self.source.borrow().clone(), favorite: self.favorite.is_active(), categories: self.categories.selected(),
      steam_app_id: self.steam_app_id.borrow().clone(), runner: runner.to_string(), executable: self.executable.text().to_string(), arguments: self.arguments.text().to_string(),
      working_directory: self.directory.text().to_string(), wine: self.wine.text().to_string(), custom_wine: String::new(),
      runtime_directory: self.runtime.text().to_string(), prefix: self.prefix.text().to_string(),
      icon_path: if self.icon.text().is_empty() { String::new() } else { crate::util::expand_home(&self.icon.text())?.to_string_lossy().into_owned() },
      banner_path: if self.banner.text().is_empty() { String::new() } else { crate::util::expand_home(&self.banner.text())?.to_string_lossy().into_owned() }, playtime_seconds: self.playtime.get(), full_icon_card: self.full_icon_card.get(),
      arch: self.arch.active_id().map(|s| s.to_string()).unwrap_or_default(), environment, notes: self.notes.borrow().clone(), tools: self.tools.settings(), execution, wine_options,
    }, error: None })
  }

  pub fn error(&self, message: &str)
  {
    self.error.set_text(message); self.error.set_visible(true);
  }
}
