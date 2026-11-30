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
    let shell = super::widgets::WindowShell::new(parent, &crate::tr!("Game configuration"), 900, 700);
    let window = shell.window.clone();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let stack = adw::ViewStack::new(); stack.set_vexpand(true); stack.set_hexpand(true);
    let navigation = adw::ViewSwitcher::builder().stack(&stack).policy(adw::ViewSwitcherPolicy::Wide).build();
    navigation.set_halign(gtk::Align::Center); shell.header.set_title_widget(Some(&navigation)); root.append(&stack);
    let info = gtk::Box::new(gtk::Orientation::Vertical, 16);
    let name = super::entry(&crate::tr!("Game name"));
    let runner = gtk::ComboBoxText::new(); for (id, label) in crate::types::RUNNERS { runner.append(Some(id), &crate::tr!(label)); } runner.set_active_id(Some("linux"));
    let executable = super::entry(&crate::tr!("Select game executable"));
    let arguments = super::entry(&crate::tr!("Supports quotes; shell expansion is not performed"));
    let directory = super::entry(&crate::tr!("Leave blank to use the executable's directory"));
    let icon = super::entry(&crate::tr!("Game icon (optional)")); let banner = super::entry(&crate::tr!("Details banner (optional)"));
    info.append(&super::field(&crate::tr!("Name"), &name)); info.append(&super::field(&crate::tr!("Runner"), &runner));
    info.append(&super::field(&crate::tr!("Executable"), &super::path_input(&window, &executable, false)));
    info.append(&super::field(&crate::tr!("Launch arguments"), &arguments));
    info.append(&super::field(&crate::tr!("Working directory"), &super::path_input(&window, &directory, true)));
    let collection = super::widgets::group(&crate::tr!("Favorites and categories"), &crate::tr!("Separate category names with commas or newlines. A game can belong to multiple categories."));
    let favorite = gtk::CheckButton::new(); collection.add(&super::widgets::toggle(&crate::tr!("Favorite game"), &favorite));
    let categories = super::categories::Picker::new(); collection.add(&super::field(&crate::tr!("Categories"), &categories.button)); info.append(&collection);
    let management = super::widgets::group(&crate::tr!("Library management"), "");
    let remove = gtk::Button::with_label(&crate::tr!("Delete record")); remove.add_css_class("destructive-action"); remove.set_valign(gtk::Align::Center);
    let row = adw::ActionRow::builder().title(crate::tr!("Remove game")).subtitle(crate::tr!("Keep game files and platform installation records")).build(); row.add_suffix(&remove); management.add(&row);
    let managed_directory = super::entry(&crate::tr!("No managed directory created")); managed_directory.set_editable(false);
    let create_data = gtk::Button::builder().icon_name("folder-new-symbolic").tooltip_text(crate::tr!("Create a Rubbris game data directory")).valign(gtk::Align::Center).build();
    let location = super::field(&crate::tr!("Game data directory"), &managed_directory); location.add_suffix(&create_data); management.add(&location);
    let remove_data = gtk::Button::with_label(&crate::tr!("Delete data and record")); remove_data.add_css_class("destructive-action"); remove_data.set_valign(gtk::Align::Center);
    let remove_data_row = adw::ActionRow::builder().title(crate::tr!("Remove managed game")).subtitle(crate::tr!("Move only data directories created by Rubbris to Trash")).build(); remove_data_row.add_suffix(&remove_data); management.add(&remove_data_row); info.append(&management);
    let runtime_page = gtk::Box::new(gtk::Orientation::Vertical, 16);
    let wine = super::entry(&crate::tr!("Absolute Wine executable path or command in PATH")); wine.set_text("wine");
    let prefix = super::entry(&crate::tr!("Absolute Wine prefix path"));
    let arch = gtk::ComboBoxText::new(); for id in ["auto", "win32", "win64"] { arch.append(Some(id), id); } arch.set_active_id(Some("auto"));
    let wine_fields = super::widgets::group(&crate::tr!("Wine prefix"), "");

    wine_fields.add(&super::field(&crate::tr!("Wine prefix"), &super::path_input(&window, &prefix, true)));
    wine_fields.add(&super::field(&crate::tr!("Prefix architecture"), &arch));
    runtime_page.append(&wine_fields);
    let runtime = super::entry(&crate::tr!("Optional: a shared-library directory or a directory containing lib / lib64"));
    let runtime_group = super::widgets::group(&crate::tr!("Library runtime"), &crate::tr!("Native applications and Wine can both use a shared-library runtime."));
    runtime_group.add(&super::field(&crate::tr!("Runtime directory"), &super::path_input(&window, &runtime, true))); info.append(&runtime_group);
    let wine_options = WineControls::new(&window, &wine);
    while let Some(section) = wine_options.widget.first_child()
    { wine_options.widget.remove(&section); runtime_page.append(&section); }

    let tools = ToolControls::new();
    let advanced = gtk::Box::new(gtk::Orientation::Vertical, 16);
    let environment = gtk::TextView::builder().monospace(true).wrap_mode(gtk::WrapMode::None).build();
    advanced.append(&super::widgets::text_group(&crate::tr!("Environment variables"), &crate::tr!("One KEY=VALUE per line. Applies only to this game and its child processes."), &environment));
    let execution = ExecutionControls::new();
    for (id, label, child) in [("info", crate::tr!("Game information"), info), ("runtime", crate::tr!("Wine"), runtime_page),
      ("execution", crate::tr!("Launch options"), execution.widget.clone()),
      ("display", crate::tr!("Display and performance"), tools.widget.clone()), ("advanced", crate::tr!("Environment variables"), advanced)]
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
          let group = pending.get_or_insert_with(|| super::widgets::group(&if id == "info" { crate::tr!("Game properties") } else { label.clone() }, ""));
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
    Self { source: Rc::new(RefCell::new(String::new())), favorite, categories, remove_data_row, remove_data, create_data, managed_directory, steam_app_id: Rc::new(RefCell::new(String::new())), window, apply, remove, saved: Rc::new(RefCell::new(String::new())), pending: Rc::new(RefCell::new(None)), closing, wine, runtime, name, icon, banner, full_icon_card: Rc::new(std::cell::Cell::new(false)), playtime: Rc::new(std::cell::Cell::new(0)), runner, executable, arguments, directory, prefix, arch, environment, execution, wine_options, tools, error, notes: Rc::new(RefCell::new(vec![])) }
  }

  pub fn load(&self, game: &LibraryGame)
  {
    let s = &game.settings;
    *self.source.borrow_mut() = s.source.clone();
    self.favorite.set_active(s.favorite); self.categories.load(&s.categories, &s.categories);
    self.remove_data_row.set_visible(s.source == "rubbris" && s.steam_app_id.is_empty());
    self.managed_directory.set_text(&s.managed_directory);
    self.remove_data.set_sensitive(!s.managed_directory.is_empty());
    self.create_data.set_sensitive(s.source == "rubbris" && s.managed_directory.is_empty());
    *self.steam_app_id.borrow_mut() = s.steam_app_id.clone();
    self.full_icon_card.set(s.full_icon_card);
    self.name.set_text(&game.name); self.icon.set_text(&s.icon_path); self.banner.set_text(&s.banner_path); self.playtime.set(s.playtime_seconds);
    if !self.runner.set_active_id(Some(&s.runner)) { self.runner.set_active(None); }
    self.executable.set_text(&s.executable); self.arguments.set_text(&s.arguments); self.directory.set_text(&s.working_directory);
    self.runner.set_sensitive(s.steam_app_id.is_empty());
    self.executable.set_sensitive(s.steam_app_id.is_empty()); self.arguments.set_sensitive(s.steam_app_id.is_empty());
    let resolved = s.wine_options.mode == "umu" || s.wine.starts_with('/') || matches!(s.wine.as_str(), "wine" | "wine64");
    self.wine.set_text(if resolved { &s.wine } else { "" }); self.prefix.set_text(&s.prefix);
    self.arch.set_active_id(Some(if s.arch.is_empty() { "auto" } else { &s.arch })); self.runtime.set_text(&s.runtime_directory);
    self.environment.buffer().set_text(&s.environment.iter().map(|(k,v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n"));
    self.wine_options.load(&s.wine_options);
    self.execution.load(&s.execution);
    self.tools.load(&s.tools); *self.notes.borrow_mut() = s.notes.clone();
    self.error.set_visible(false);
    *self.saved.borrow_mut() = self.read().ok().and_then(|game| serde_json::to_string(&game).ok()).unwrap_or_default();
    self.pending.borrow_mut().take(); self.closing.set(false);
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
    let runner = self.runner.active_id().ok_or(crate::tr!("Select a native application or Wine"))?;
    let name = self.name.text().trim().to_string();
    if name.is_empty() { return Err(crate::tr!("Enter a game name")); }
    if self.executable.text().is_empty() { return Err(crate::tr!("Select the game executable")); }
    let buffer = self.environment.buffer();
    let environment = crate::game::parse_environment(&buffer.text(&buffer.start_iter(), &buffer.end_iter(), false))?;
    let execution = self.execution.read()?;
    let wine_options = self.wine_options.read()?;
    Ok(LibraryGame { name, settings: GameSettings {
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
