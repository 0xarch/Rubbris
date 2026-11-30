mod add_game;
mod running;
mod categories;
mod appearance;
mod enhancements;
mod widgets;
mod tray;
mod config;
mod wine_options;
mod execution_options;
mod components;
mod preferences;
mod library;
mod details;
mod tasks;
use std::{cell::{Cell, RefCell}, rc::Rc, sync::Arc, time::Duration};
use gtk::{glib, prelude::*};
use crate::{runtime, game, task::TaskHandle, types::{AppData, AppEvent, GameSettings, LibraryGame, TaskEvent}};

fn entry(placeholder: &str) -> gtk::Entry
{
  gtk::Entry::builder().placeholder_text(placeholder).hexpand(true).build()
}

fn margins(widget: &impl IsA<gtk::Widget>, size: i32)
{
  widget.set_margin_top(size); widget.set_margin_bottom(size); widget.set_margin_start(size); widget.set_margin_end(size);
}

fn field(label: &str, widget: &impl IsA<gtk::Widget>) -> adw::ActionRow
{
  use adw::prelude::*;
  let row = adw::ActionRow::builder().title(label).title_lines(2).build();
  widget.set_valign(gtk::Align::Center); widget.set_hexpand(true);
  if !widget.is::<gtk::ScrolledWindow>() { widget.set_size_request(230, -1); }
  row.add_suffix(widget);
  row.set_activatable_widget(Some(widget));
  row
}

fn path_input(parent: &gtk::Window, entry: &gtk::Entry, folder: bool) -> gtk::Box
{
  let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
  let browse = gtk::Button::builder().icon_name("folder-open-symbolic").tooltip_text(if folder { crate::tr!("Select directory") } else { crate::tr!("Select file") }).build();
  row.append(entry); row.append(&browse);
  let (parent, entry) = (parent.downgrade(), entry.clone());
  browse.connect_clicked(move |_| {
    let Some(parent) = parent.upgrade() else { return; };
    let chooser = gtk::FileChooserNative::builder().title(if folder { crate::tr!("Select directory") } else { crate::tr!("Select file") })
      .transient_for(&parent).modal(true).action(if folder { gtk::FileChooserAction::SelectFolder } else { gtk::FileChooserAction::Open })
      .accept_label(crate::tr!("Select")).cancel_label(crate::tr!("Cancel")).build();
    let entry = entry.clone();
    chooser.connect_response(move |chooser, response| {
      if response == gtk::ResponseType::Accept && let Some(path) = chooser.file().and_then(|file| file.path())
      { entry.set_text(&path.to_string_lossy()); }
      chooser.destroy();
    });
    chooser.show();
  });
  row
}

fn request_exit(quitting: &Cell<bool>, active: &RefCell<Option<TaskHandle>>, status: &gtk::Label, window: &gtk::ApplicationWindow, dialogs: &[gtk::Window])
{
  if quitting.replace(true) { return; }
  window.set_sensitive(false); for dialog in dialogs { dialog.set_sensitive(false); }
  status.set_text(&crate::tr!("Quitting; waiting for task cleanup…"));
  if let Some(handle) = active.borrow().as_ref() { handle.cancel(); }
}

pub fn build(application: &gtk::Application)
{
  if let Some(window) = application.windows().into_iter().find(|window| window.is::<gtk::ApplicationWindow>())
  { window.present(); return; }
  adw::init().expect(&crate::tr!("Initialize libadwaita"));
  let resource = gtk::gio::Resource::from_data(&glib::Bytes::from_static(include_bytes!(concat!(env!("OUT_DIR"), "/icons.gresource")))).expect("icon resources");
  gtk::gio::resources_register(&resource);
  if let Some(display) = gtk::gdk::Display::default() { gtk::IconTheme::for_display(&display).add_resource_path("/io/github/rubbris/icons"); }
  let adw_window = adw::ApplicationWindow::builder().application(application).title(crate::tr!("Rubbris"))
    .default_width(1120).default_height(760).build();
  let window: gtk::ApplicationWindow = adw_window.clone().upcast();
  window.set_size_request(library::MIN_LIBRARY_WIDTH, 420); window.set_icon_name(Some("rubbris")); window.add_css_class("rubbris-window");
  let provider = gtk::CssProvider::new(); provider.load_from_data(include_str!("style.css"));
  gtk::style_context_add_provider_for_display(&gtk::prelude::WidgetExt::display(&window), &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
  let header = adw::HeaderBar::new();

  let add = gtk::Button::builder().icon_name("list-add-symbolic").tooltip_text(crate::tr!("Add game")).build();
  let logs_button = gtk::Button::builder().icon_name("utilities-terminal-symbolic").tooltip_text(crate::tr!("View logs")).build();
  let exit = gtk::Button::builder().icon_name("application-exit-symbolic").tooltip_text(crate::tr!("Quit Rubbris (Ctrl+Q)")).build(); let menu = gtk::MenuButton::builder().icon_name("open-menu-symbolic").tooltip_text(crate::tr!("Main menu")).build();
  let manage_categories = gtk::Button::with_label(&crate::tr!("Manage categories"));
  let popover = widgets::command_menu(&[(&crate::tr!("Manage categories"), &manage_categories), (&crate::tr!("View logs"), &logs_button), (&crate::tr!("Quit Rubbris"), &exit)]);
  menu.set_popover(Some(&popover)); header.pack_end(&menu);
  for button in [&manage_categories, &logs_button, &exit] { let popover = popover.clone(); button.connect_clicked(move |_| popover.popdown()); }

  let layout = gtk::Box::new(gtk::Orientation::Vertical, 0);
  let view = library::LibraryView::new(); view.widget.set_vexpand(true); layout.append(&view.widget);
  header.set_title_widget(Some(&view.header_controls));
  header.set_centering_policy(adw::CenteringPolicy::Loose);
  let sidebar_toggle = gtk::ToggleButton::builder().icon_name("sidebar-show-symbolic").tooltip_text(crate::tr!("Show or hide sidebar")).active(true).build();
  view.widget.bind_property("show-sidebar", &sidebar_toggle, "active").bidirectional().sync_create().build();
  header.pack_start(&sidebar_toggle);
  header.pack_start(&add);
  view.content_toolbar.add_top_bar(&header);
  let sidebar_header = adw::HeaderBar::new();
  sidebar_header.set_title_widget(Some(&gtk::Label::new(Some(&crate::tr!("Rubbris")))));
  view.sidebar_toolbar.add_top_bar(&sidebar_header);
  let storage_warning = gtk::Label::new(None); storage_warning.set_wrap(true); storage_warning.add_css_class("error"); storage_warning.set_visible(false); view.content.prepend(&storage_warning);
  let detail = details::GameDetails::new(); view.add_details(&detail.widget);
  let launch = detail.launch.clone(); let stop = detail.stop.clone(); let edit = detail.edit.clone();
  let wine_button = detail.wine_button.clone();
  let wine_actions = detail.wine_actions.clone();
  { let view = view.clone(); detail.back.connect_clicked(move |_| view.show_library()); }
  let task_panel = tasks::TaskPanel::new(&window);
  view.tasks_slot.append(&task_panel.button);
  let status = task_panel.status.clone();
  let progress = task_panel.progress.clone();
  adw::prelude::AdwApplicationWindowExt::set_content(&adw_window, Some(&layout));
  let narrow = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 760px").expect("valid breakpoint"));
  narrow.add_setter(&view.widget, "collapsed", Some(&true.to_value()));
  let split = view.widget.clone(); narrow.connect_apply(move |_| split.set_show_sidebar(false));
  adw::prelude::AdwApplicationWindowExt::add_breakpoint(&adw_window, narrow);
  let appearance = appearance::Appearance::new(&window);
  let add_game = add_game::AddGame::new(&window);
  let form = config::GameForm::new(&window);
  let components = components::Components::new(&window);
  let preferences = preferences::Preferences::new(&window);
  let log_shell = widgets::WindowShell::new(&window, &crate::tr!("Runtime logs"), 860, 560);
  let logs_window = log_shell.window.clone();
  let logs = gtk::TextView::builder().editable(false).monospace(true).wrap_mode(gtk::WrapMode::WordChar).build();
  logs.set_top_margin(16); logs.set_bottom_margin(16); logs.set_left_margin(16); logs.set_right_margin(16);
  let log_scroll = gtk::ScrolledWindow::builder().child(&logs).vexpand(true).build(); log_shell.content(&log_scroll);
  let copy_log = gtk::Button::builder().icon_name("edit-copy-symbolic").tooltip_text(crate::tr!("Copy all logs")).build();
  let clear_log = gtk::Button::builder().icon_name("edit-clear-all-symbolic").tooltip_text(crate::tr!("Clear displayed logs")).build();
  log_shell.header.pack_end(&copy_log); log_shell.header.pack_end(&clear_log);
  { let logs = logs.clone(); copy_log.connect_clicked(move |_| { let buffer = logs.buffer(); logs.clipboard().set_text(&buffer.text(&buffer.start_iter(), &buffer.end_iter(), false)); }); }
  { let logs = logs.clone(); clear_log.connect_clicked(move |_| logs.buffer().set_text("")); }
  let dialogs = vec![add_game.window.clone(),task_panel.window.clone(), task_panel.history_window.clone(), task_panel.log_window.clone(), appearance.window.clone(), form.window.clone(), components.window.clone(), preferences.window.clone(), logs_window.clone()];
  let category_names = Rc::new(RefCell::new(Vec::<String>::new()));
  let running = running::Games::default();
  let games: Rc<RefCell<Vec<LibraryGame>>> = Rc::new(RefCell::new(vec![]));
  {
    let (appearance, games, view) = (appearance.clone(), games.clone(), view.clone());
    detail.appearance.connect_clicked(move |_| {
      if let Some(game) = view.selected().and_then(|i| games.borrow().get(i).cloned()) { appearance.load(&game.settings); appearance.window.present(); }
    });
  }
  {
    let (appearance, games, view, detail) = (appearance.clone(), games.clone(), view.clone(), detail.clone());
    let button = appearance.save.clone(); button.connect_clicked(move |_| {
      let Some(index) = view.selected() else { return; };
      let updated = {
        let mut library = games.borrow_mut();
        let Some(game) = library.get_mut(index) else { return; };
        if !appearance.apply(&mut game.settings) { return; }
        game.clone()
      };
      // Model changes synchronously emit selection signals which read the library.
      // Release the mutable borrow before invoking GTK or refreshing the model.
      detail.load(&updated);
      view.refresh(&games.borrow());
      appearance.window.close();
    });
  }
  {
    let view = view.clone(); preferences.show_game_type.connect_toggled(move |toggle| view.set_show_game_type(toggle.is_active()));
  }
  let available: Rc<RefCell<Vec<crate::types::ComponentRelease>>> = Rc::new(RefCell::new(vec![]));
  let defaults = Rc::new(RefCell::new(GameSettings { source: "rubbris".into(), runner: "linux".into(), wine: "wine".into(), arch: "auto".into(), ..Default::default() }));
  let active: Rc<RefCell<Option<TaskHandle>>> = Rc::new(RefCell::new(None));
  let capture = {
    let (games, defaults, preferences, components, category_names) = (games.clone(), defaults.clone(), preferences.clone(), components.clone(), category_names.clone());
    move || AppData {
      categories: category_names.borrow().clone(),
      games: games.borrow().clone(), defaults: defaults.borrow().clone(), database: preferences.database.text().into(),
      config: preferences.config.text().into(), runners: preferences.runners.text().into(), component_root: components.root.text().into(),
      steam_root: preferences.steam_root.text().into(),
      close_to_tray: preferences.close_to_tray.is_active(),
      show_game_type: preferences.show_game_type.is_active(),
      double_click_launch: preferences.double_click.active_id().as_deref() == Some("launch"),
    }
  };
  let store = crate::storage::state::Store::default_path().map(|path| Arc::new(crate::storage::state::Store::new(path)));
  let mut persisted = String::new();
  let mut persistence_ready = false;
  let mut persistence_task = true;
  let mut save_failed = false;
  let mut save_tick = 0u32;
  match &store
  {
    Ok(store) => *active.borrow_mut() = Some(game::persistence::load(store.clone(), capture())),
    Err(error) => { status.set_text(error); task_panel.finished(false); storage_warning.set_text(error); storage_warning.set_visible(true); save_failed = true; }
  }
  let editing = Rc::new(Cell::new(None::<usize>)); let install_target = Rc::new(Cell::new(None::<usize>));
  {
    let active = active.clone();
    task_panel.stop.connect_clicked(move |_| { if let Some(handle) = active.borrow().as_ref() { handle.cancel(); } });
  }
  {
    let window = task_panel.window.clone();
    components.tasks.connect_clicked(move |_| window.present());
  }
  let quitting = Rc::new(Cell::new(false));
  let (tray, tray_events) = tray::TrayController::start(); let mut application_hold = Some(application.hold());
  for (button, dialog) in [(&view.components, &components.window), (&view.preferences, &preferences.window), (&logs_button, &logs_window)]
  {
    let dialog = dialog.clone(); button.connect_clicked(move |_| dialog.present());
  }
  {
    let (games, detail) = (games.clone(), detail.clone());
    view.connect_selected(move |index| {
      if let Some(game) = index.and_then(|index| games.borrow().get(index).cloned()) { detail.load(&game); }
    });
  }
  {
    let (view, detail, games, parent, names) = (view.clone(), detail.clone(), games.clone(), window.clone(), category_names.clone());
    let context_view = view.clone();
    view.connect_context(move |index, action| {
      if action == "favorite"
      {
        if let Some(game) = games.borrow_mut().get_mut(index) { game.settings.favorite = !game.settings.favorite; }
        context_view.refresh(&games.borrow()); return;
      }
      if action == "categories"
      {
        let Some(game) = games.borrow().get(index).cloned() else { return; };
        let (library, view) = (games.clone(), context_view.clone());
        let registry = names.clone(); let all = names.borrow().clone();
        categories::assign(&parent, &all, &game.settings.categories, Rc::new(move |selected| {
          if let Some(game) = library.borrow_mut().get_mut(index) { game.settings.categories = selected; }
          view.refresh(&library.borrow());
        }), Rc::new(move |name| { registry.borrow_mut().push(name); })); return;
      }
      context_view.select(index);
      if let Some(game) = games.borrow().get(index) { detail.load(game); }
      context_view.show_details();
    });
  }
  {
    let (parent, names, games, view, form) = (window.clone(), category_names.clone(), games.clone(), view.clone(), form.clone());
    manage_categories.connect_clicked(move |_| {
      let all = names.borrow().clone();
      let (names, games, view, form) = (names.clone(), games.clone(), view.clone(), form.clone());
      categories::manager(&parent, &all, Rc::new(move |old, new| {
        {
          let mut names = names.borrow_mut(); names.retain(|name| name != old);
          if !new.is_empty() { names.push(new.into()); } *names = game::categories(&names.join(","));
        }
        {
          let mut library = games.borrow_mut();
          for game in library.iter_mut() {
            let belonged = game.settings.categories.iter().any(|name| name == old);
            game.settings.categories.retain(|name| name != old);
            if belonged && !new.is_empty() { game.settings.categories.push(new.into()); }
            game.settings.categories = game::categories(&game.settings.categories.join(","));
          }
        }
        view.refresh(&games.borrow()); view.category_choices(&names.borrow()); form.rename_category(old, new, &names.borrow());
      }));
    });
  }
  {
    let dialog = add_game.window.clone(); add.connect_clicked(move |_| dialog.present());
    let dialog = add_game.window.clone(); add_game.local.connect_clicked(move |_| dialog.close());
    let (dialog, preferences) = (add_game.window.clone(), preferences.clone());
    add_game.import.connect_clicked(move |_| { dialog.close(); preferences.library(); preferences.window.present(); });
    let (active, dialog, status) = (active.clone(), add_game.clone(), status.clone());
    add_game.install.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      if let Some((name, setup, settings)) = dialog.request() {
        *active.borrow_mut() = Some(game::managed::install(name, setup, settings)); dialog.window.close(); status.set_text(&crate::tr!("Running Windows installer…"));
      }
    });
  }
  {
    let (active, dialog, status) = (active.clone(), add_game.clone(), status.clone());
    add_game.script_install.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      if let Some(settings) = dialog.settings() { *active.borrow_mut() = Some(game::script::install(dialog.script_path(), settings)); dialog.window.close(); status.set_text(&crate::tr!("Installing from Lutris script…")); }
    });
  }
  {
    let (active, form, editing, defaults, names) = (active.clone(), form.clone(), editing.clone(), defaults.clone(), category_names.clone());
    add_game.local.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      editing.set(None); form.load_draft(&LibraryGame { name: String::new(), settings: defaults.borrow().clone(), error: None });
      form.category_choices(&names.borrow()); form.window.set_title(Some(&crate::tr!("Add game"))); form.window.present(); form.wine_options.scan.emit_clicked();
    });
  }
  {
    let (active, view, games, form, editing, names) = (active.clone(), view.clone(), games.clone(), form.clone(), editing.clone(), category_names.clone());
    edit.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      if let Some(index) = view.selected() && let Some(game) = games.borrow().get(index)
      { editing.set(Some(index)); form.load(game); form.category_choices(&names.borrow()); form.window.set_title(Some(&crate::tr!("Game configuration"))); form.window.present(); form.wine_options.scan.emit_clicked(); }
    });
  }
  {
    let (active, form, status) = (active.clone(), form.clone(), status.clone());
    let button = form.create_data.clone(); button.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      form.create_data.set_sensitive(false); *active.borrow_mut() = Some(game::managed::create()); status.set_text(&crate::tr!("Creating game data directory…"));
    });
  }
  {
    let (active, form, games, editing, running) = (active.clone(), form.clone(), games.clone(), editing.clone(), running.clone());
    let button = form.remove_data.clone(); button.connect_clicked(move |_| {
      use adw::prelude::*;
      if active.borrow().is_some() || running.busy() { return; }
      let Some(index) = editing.get() else { return; };
      let Some(game) = games.borrow().get(index).cloned() else { return; };
      if game.settings.source != "rubbris" || game.settings.managed_directory.is_empty() { return; }
      let dialog = adw::MessageDialog::builder().transient_for(&form.window).modal(true)
        .heading(crate::tr!("Delete data and record?")).body(crate::tr!("Move the data directory for “{name}” to Trash and delete its record:\n{directory}\nGame files, the prefix, and saves in this directory will all be moved.", name = game.name, directory = game.settings.managed_directory)).build();
      dialog.add_responses(&[("cancel", &crate::tr!("Cancel")), ("remove", &crate::tr!("Move to Trash and delete record"))]); dialog.set_close_response("cancel"); dialog.set_default_response(Some("cancel")); dialog.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
      form.window.set_sensitive(false);
      let (active, form, running) = (active.clone(), form.clone(), running.clone());
      dialog.connect_response(None, move |dialog, response| {
        dialog.destroy(); form.window.set_sensitive(true);
        if response == "remove" && active.borrow().is_none() && !running.busy() {
          form.dismiss(); *active.borrow_mut() = Some(game::managed::remove(index, game.settings.managed_directory.clone().into()));
        }
      }); dialog.present();
    });
  }
  {
    let (active, games, view, form, editing, status) = (active.clone(), games.clone(), view.clone(), form.clone(), editing.clone(), status.clone());
    let button = form.remove.clone(); button.connect_clicked(move |_| {
      use adw::prelude::*;
      if active.borrow().is_some() { return; }
      let Some(index) = editing.get() else { return; };
      let Some(expected) = games.borrow().get(index).cloned() else { return; };
      let dialog = adw::MessageDialog::builder().transient_for(&form.window).modal(true).destroy_with_parent(true)
        .heading(crate::tr!("Remove from library?")).body(crate::tr!("Remove the Rubbris record for “{name}”, keeping game files and platform installation records. Import the game again to add it back.", name = expected.name)).build();
      dialog.set_application(form.window.application().as_ref());
      dialog.add_responses(&[("cancel", &crate::tr!("Cancel")), ("remove", &crate::tr!("Remove"))]); dialog.set_close_response("cancel"); dialog.set_default_response(Some("cancel"));
      dialog.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
      form.window.set_sensitive(false);
      let (active, games, view, form, editing, status) = (active.clone(), games.clone(), view.clone(), form.clone(), editing.clone(), status.clone());
      dialog.connect_response(None, move |dialog, response| {
        form.window.set_sensitive(true); dialog.destroy();
        if response != "remove" || active.borrow().is_some() { return; }
        {
          let mut library = games.borrow_mut();
          if !library.get(index).is_some_and(|game| game.name == expected.name && game.settings.steam_app_id == expected.settings.steam_app_id && game.settings.executable == expected.settings.executable) { return; }
          library.remove(index);
        }
        editing.set(None); form.dismiss();
        view.clear_selection(); view.refresh(&games.borrow()); view.show_library(); status.set_text(&crate::tr!("Game removed from library; waiting for autosave"));
      });
      dialog.present();
    });
  }
  {
    let (active, games, view, form, editing, status) = (active.clone(), games.clone(), view.clone(), form.clone(), editing.clone(), status.clone());
    let apply = form.apply.clone(); apply.connect_clicked(move |_| {
      if active.borrow().is_some() { form.error(&crate::tr!("Wait for the current task to finish")); return; }
      let game = match form.read() { Ok(game) => game, Err(error) => { form.error(&error); return; } };
      let index;
      {
        let mut games = games.borrow_mut();
        if let Some(current) = editing.get().filter(|index| *index < games.len()) { games[current] = game; index = current; }
        else { index = games.len(); games.push(game); }
      }
      editing.set(Some(index));
      view.refresh(&games.borrow()); view.reveal(index); view.show_details(); status.set_text(&crate::tr!("Configuration applied; waiting for autosave"));
    });
  }
  {
    let (running, games, view, status, parent, list, quitting) = (running.clone(), games.clone(), view.clone(), status.clone(), window.clone(), task_panel.list.clone(), quitting.clone());
    launch.connect_clicked(move |_| {
      if quitting.get() { return; }
      let Some(index) = view.selected() else { return; };
      let Some(game) = games.borrow().get(index).cloned() else { return; };
      if let Some(error) = &game.error { status.set_text(error); return; }
      if let Err(error) = running.start(index, game, &parent, &list) { status.set_text(&error); }
    });
  }
  {
    let scan = form.wine_options.scan.clone(); add_game.tools.scan.connect_clicked(move |_| scan.emit_clicked());
  }
  let mut wine_commands = Vec::new();
  for (id, label) in [("winecfg", crate::tr!("Wine configuration")), ("regedit", crate::tr!("Registry Editor")), ("wineconsole", crate::tr!("Wine console")), ("control", crate::tr!("Control Panel")), ("taskmgr", crate::tr!("Task Manager")), ("winetricks", crate::tr!("Winetricks"))]
  {
    let button = gtk::Button::with_label(&label); wine_actions.append(&button); wine_commands.push((label, button.clone()));
    let (active, games, view, status, menu) = (active.clone(), games.clone(), view.clone(), status.clone(), wine_button.clone());
    button.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      if let Some(game) = view.selected().and_then(|index| games.borrow().get(index).cloned())
      {
        menu.popdown(); status.set_text(&crate::tr!("Running Wine tool…")); *active.borrow_mut() = Some(game::wine::utility(game.settings, id.to_string()));
      }
    });
  }
  let wine_menu = widgets::command_menu(&wine_commands.iter().map(|(label, button)| (label.as_str(), button)).collect::<Vec<_>>());
  wine_button.set_popover(Some(&wine_menu));
  {
    let (active, preferences, components, status) = (active.clone(), preferences.clone(), components.clone(), status.clone());
    form.wine_options.scan.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      *active.borrow_mut() = Some(game::scan_runners(preferences.runners.text().to_string(), components.root.text().to_string()));
      status.set_text(&crate::tr!("Scanning local Wine and Proton installations…"));
    });
  }
  {
    let (launch, view, detail, games, preferences) = (launch.clone(), view.clone(), detail.clone(), games.clone(), preferences.clone());
    let library = view.clone();
    view.connect_activate(move || {
      if preferences.double_click.active_id().as_deref() == Some("launch") { launch.emit_clicked(); }
      else { if let Some(game) = library.selected().and_then(|index| games.borrow().get(index).cloned()) { detail.load(&game); } library.show_details(); }
    });
  }
  {
    let (active, preferences, status) = (active.clone(), preferences.clone(), status.clone());
    let read = preferences.read.clone(); read.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      let db = std::path::PathBuf::from(preferences.database.text().as_str()); let cfg = std::path::PathBuf::from(preferences.config.text().as_str()); let runners = std::path::PathBuf::from(preferences.runners.text().as_str());
      if !db.is_absolute() || !cfg.is_absolute() || (!preferences.runners.text().is_empty() && !runners.is_absolute())
      { preferences.error.set_text(&crate::tr!("Database and configuration directories must use absolute paths")); preferences.error.set_visible(true); return; }
      preferences.error.set_visible(false); *active.borrow_mut() = Some(game::read_library(db, cfg, runners)); preferences.window.set_visible(false); status.set_text(&crate::tr!("Reading Lutris library…"));
    });
  }
  {
    let (active, preferences, status) = (active.clone(), preferences.clone(), status.clone());
    let button = preferences.steam_import.clone(); button.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      *active.borrow_mut() = Some(crate::service::import_steam(preferences.steam_root.text().into()));
      preferences.window.close(); status.set_text(&crate::tr!("Reading local Steam games…"));
    });
  }
  {
    let (active, available, components, status) = (active.clone(), available.clone(), components.clone(), status.clone());
    let refresh = components.refresh.clone(); refresh.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      available.borrow_mut().clear(); components.releases.remove_all(); components.install.set_sensitive(false);
      *active.borrow_mut() = Some(runtime::refresh(components.source.active_id().map(|s| s.to_string()).unwrap_or_default()));
      components.progress.set_fraction(0.0); components.progress.set_text(Some(&crate::tr!("Fetching component catalog"))); status.set_text(&crate::tr!("Fetching component catalog…"));
    });
  }
  {
    let (active, available, components, view, install_target, status) = (active.clone(), available.clone(), components.clone(), view.clone(), install_target.clone(), status.clone());
    let install = components.install.clone(); install.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      let Some(release) = components.releases.active().and_then(|index| available.borrow().get(index as usize).cloned()) else { components.progress.set_text(Some(&crate::tr!("Fetch and select a component version first"))); return; };
      let root = std::path::PathBuf::from(components.root.text().as_str()); if !root.is_absolute() { components.progress.set_text(Some(&crate::tr!("Enter an absolute path for the component installation root"))); return; }
      install_target.set(view.selected()); *active.borrow_mut() = Some(runtime::install(release, root)); components.progress.set_fraction(0.0); components.progress.set_text(Some(&crate::tr!("Preparing download"))); status.set_text(&crate::tr!("Downloading and installing component…"));
    });
  }
  { let (running, view) = (running.clone(), view.clone()); stop.connect_clicked(move |_| running.cancel(view.selected())); }
  for action in [None, Some("quit")]
  {
    let (quitting, active, status, window, dialogs) = (quitting.clone(), active.clone(), status.clone(), window.clone(), dialogs.clone());
    if let Some(name) = action
    {
      let action = gtk::gio::SimpleAction::new(name, None); action.connect_activate(move |_, _| request_exit(&quitting, &active, &status, &window, &dialogs)); application.add_action(&action);
    }
    else { exit.connect_clicked(move |_| request_exit(&quitting, &active, &status, &window, &dialogs)); }
  }
  application.set_accels_for_action("app.quit", &["<Primary>q"]);
  {
    let view = view.clone(); let search = gtk::gio::SimpleAction::new("search", None);
    search.connect_activate(move |_, _| view.focus_search()); application.add_action(&search); application.set_accels_for_action("app.search", &["<Primary>f"]);
  }
  {
    let add = add.clone(); let action = gtk::gio::SimpleAction::new("add-game", None);
    action.connect_activate(move |_, _| { if add.is_sensitive() { add.emit_clicked(); } }); application.add_action(&action); application.set_accels_for_action("app.add-game", &["<Primary>n"]);
  }
  {
    let (active, quitting, status, close_to_tray, context, dialogs) = (active.clone(), quitting.clone(), status.clone(), preferences.close_to_tray.clone(), tray.context.clone(), dialogs.clone());
    window.connect_close_request(move |window| {
      if !quitting.get() && close_to_tray.is_active() && context.tray_available() { for dialog in &dialogs { dialog.set_visible(false); } window.set_visible(false); }
      else { request_exit(&quitting, &active, &status, window, &dialogs); }
      glib::Propagation::Stop
    });
  }
  let mut shown_categories = Vec::<String>::new();
  let (app, main_window) = (application.clone(), window.clone()); let mut last_busy = false; let mut last_online = false; let mut tray_enabled = false;
  glib::timeout_add_local(Duration::from_millis(50), move || {
    for _ in 0..32
    {
      match tray_events.try_recv()
      {
        Ok(AppEvent::ShowWindow(token)) if !quitting.get() => { if let Some(token) = token { main_window.set_startup_id(&token); } main_window.present(); }
        Ok(AppEvent::StopTask) if !quitting.get() => { running.cancel(None); if let Some(handle) = active.borrow().as_ref() { handle.cancel(); status.set_text(&crate::tr!("Stopping current task…")); } }
        Ok(AppEvent::Quit) => request_exit(&quitting, &active, &status, &main_window, &dialogs),
        Ok(AppEvent::TrayChanged(reason)) => {
          let online = tray.context.tray_available();
          preferences.tray_status.set_text(&if online { crate::tr!("Tray connected") } else if !tray_enabled { crate::tr!("Tray disabled; closing the window quits") } else { crate::tr!("Tray unavailable; closing the window quits") });
          preferences.tray_status.set_tooltip_text(if reason.is_empty() { None } else { Some(&reason) });
          if !online && !quitting.get() && !main_window.is_visible() { main_window.present(); }
        }
        Ok(_) => {}, Err(_) => break,
      }
    }
    let desired_tray = persistence_ready && preferences.close_to_tray.is_active();
    if desired_tray != tray_enabled { tray.set_enabled(desired_tray); tray_enabled = desired_tray; }
    if !desired_tray { preferences.tray_status.set_text(&crate::tr!("Tray disabled; closing the window quits")); }
    let online = tray.context.tray_available();
    if online != last_online
    {
      preferences.tray_status.set_text(&if online { crate::tr!("Tray connected") } else if !tray_enabled { crate::tr!("Tray disabled; closing the window quits") } else { crate::tr!("Tray unavailable; closing the window quits") });
      if !online && !quitting.get() && !main_window.is_visible() { main_window.present(); } last_online = online;
    }
    if quitting.get() { running.cancel(None); }
    running.poll(&games, &task_panel.list, &app, |message| task_panel.record(message), |success| task_panel.game_finished(success));
    let mut finished = false;
    if let Some(handle) = active.borrow().as_ref()
    {
      task_panel.begin();
      for _ in 0..64
      {
        match handle.events.try_recv()
        {
          Ok(TaskEvent::GameDraft(game)) => {
            editing.set(None); form.load_draft(&game); form.category_choices(&category_names.borrow());
            form.window.set_title(Some(&crate::tr!("Complete installation · Select executable"))); form.window.present();
          }
          Ok(TaskEvent::ManagedCreated(path)) => { form.managed_created(&path); }
          Ok(TaskEvent::ManagedRemoved(index)) => {
            { let mut library = games.borrow_mut(); if index < library.len() { library.remove(index); } }
            editing.set(None); view.clear_selection(); view.refresh(&games.borrow()); view.show_library();
          }
          Ok(TaskEvent::ProcessStopped | TaskEvent::ProcessStarted) => {},
          Ok(TaskEvent::Log(message)) => { task_panel.record(&message); let buffer = logs.buffer(); buffer.insert(&mut buffer.end_iter(), &message); if buffer.char_count() > 100_000 { buffer.delete(&mut buffer.start_iter(), &mut buffer.iter_at_offset(buffer.char_count() - 80_000)); } }
          Ok(TaskEvent::Loaded(data)) => {
            persisted = serde_json::to_string(&data).unwrap_or_default();
            *category_names.borrow_mut() = data.categories.clone();
            *games.borrow_mut() = data.games.clone(); *defaults.borrow_mut() = data.defaults.clone();
            preferences.steam_root.set_text(&data.steam_root); preferences.database.set_text(&data.database); preferences.config.set_text(&data.config); preferences.runners.set_text(&data.runners);
            preferences.show_game_type.set_active(data.show_game_type); preferences.close_to_tray.set_active(data.close_to_tray); preferences.double_click.set_active_id(Some(if data.double_click_launch { "launch" } else { "details" })); components.root.set_text(&data.component_root);
            view.refresh(&games.borrow()); persistence_ready = true;
          }
          Ok(TaskEvent::Saved(fingerprint)) => { persisted = fingerprint; save_failed = false; }
          Ok(TaskEvent::Library(result)) => {
            view.clear_selection();
            {
              let mut games = games.borrow_mut();
              for incoming in result
              {
                if let Some(existing) = games.iter_mut().find(|game| if !incoming.settings.steam_app_id.is_empty() { game.settings.steam_app_id == incoming.settings.steam_app_id } else { game.settings.steam_app_id.is_empty() && game.name == incoming.name && game.settings.runner == incoming.settings.runner && game.settings.executable == incoming.settings.executable })
                {
                  existing.settings.source = incoming.settings.source.clone();
                  if existing.settings.icon_path.is_empty() { existing.settings.icon_path = incoming.settings.icon_path; }
                  if existing.settings.banner_path.is_empty() { existing.settings.banner_path = incoming.settings.banner_path; }
                  existing.settings.playtime_seconds = existing.settings.playtime_seconds.max(incoming.settings.playtime_seconds);
                }
                else { games.push(incoming); }
              }
            }
            view.refresh(&games.borrow());
          }
          Ok(TaskEvent::LocalRunners(result)) => { add_game.tools.found(result.clone()); form.wine_options.found(result); }
          Ok(TaskEvent::Catalog(result)) => { components.releases.remove_all(); for release in &result { components.releases.append_text(&crate::tr!("{name} {version} · {checksum}", name = release.name, version = release.version, checksum = if release.sha256.is_some() { crate::tr!("SHA-256") } else { crate::tr!("No upstream checksum") })); } *available.borrow_mut() = result; if !available.borrow().is_empty() { components.releases.set_active(Some(0)); } }
          Ok(TaskEvent::Installed { kind, path }) => {
            let wine = kind == "wine"; let runtime = kind == "runtime" && path.components().any(|part| part.as_os_str().to_string_lossy().starts_with("Ubuntu-"));
            if kind == "umu"
            {
              let program = path.join("umu-run");
              if program.is_file() { defaults.borrow_mut().wine_options.umu_program = program.to_string_lossy().into_owned(); }
            }
            if kind == "proton" { defaults.borrow_mut().wine_options.mode = "umu".into(); defaults.borrow_mut().wine_options.proton_path = path.to_string_lossy().into_owned(); }
            if wine { defaults.borrow_mut().wine = path.join("bin/wine").to_string_lossy().into_owned(); form.wine.set_text(&defaults.borrow().wine); }
            if runtime { defaults.borrow_mut().runtime_directory = path.to_string_lossy().into_owned(); form.runtime.set_text(&defaults.borrow().runtime_directory); }
            {
              let mut games = games.borrow_mut();
              if let Some(game) = install_target.get().and_then(|index| games.get_mut(index))
              {
                if wine && game.settings.runner == "wine" { game.settings.wine = defaults.borrow().wine.clone(); }
                if kind == "umu" && game.settings.runner == "wine" { game.settings.wine_options.umu_program = defaults.borrow().wine_options.umu_program.clone(); }
                if kind == "proton" && game.settings.runner == "wine" { game.settings.wine_options.mode = "umu".into(); game.settings.wine_options.proton_path = path.to_string_lossy().into_owned(); }
                if runtime { game.settings.runtime_directory = defaults.borrow().runtime_directory.clone(); }
              }
            }
            view.refresh(&games.borrow()); logs.buffer().insert(&mut logs.buffer().end_iter(), &crate::tr!("Installation directory: {directory}\n", directory = path.display()));
          }
          Ok(TaskEvent::Progress { label, current, total }) => {
            task_panel.determinate.set(total.is_some_and(|size| size > 0));
            progress.set_visible(true);
            if let Some(total) = total.filter(|n| *n > 0) { let fraction = (current as f64 / total as f64).clamp(0.0, 1.0); let text = crate::tr!("{label} · {current} / {total} MiB", label = label, current = format!("{:.1}", current as f64 / 1048576.0), total = format!("{:.1}", total as f64 / 1048576.0)); for bar in [&progress, &components.progress] { bar.set_fraction(fraction); bar.set_text(Some(&text)); } }
            else { for bar in [&progress, &components.progress] { bar.pulse(); bar.set_text(Some(&crate::tr!("{label} · {current}", label = label, current = current))); } }
          }
          Ok(TaskEvent::Finished(result)) => { components.progress.set_text(Some(&if result.is_ok() { crate::tr!("Operation completed") } else { crate::tr!("Operation not completed") })); if persistence_task && let Err(error) = &result
            {
              save_failed = true;
              storage_warning.set_text(&crate::tr!("Autosave unavailable: {error}. Changes have not been saved. Fix the configuration file and restart.", error = error));
              storage_warning.set_visible(true);
              if quitting.replace(false)
              {
                main_window.set_sensitive(true); for dialog in &dialogs { dialog.set_sensitive(true); } main_window.present();
              }
            } let success = result.is_ok(); let message = result.unwrap_or_else(|error| error); status.set_text(&message); task_panel.finished(success); status.set_tooltip_text(Some(&message)); logs.buffer().insert(&mut logs.buffer().end_iter(), &format!("{message}\n")); finished = true; break; }
          Err(std::sync::mpsc::TryRecvError::Disconnected) => { status.set_text(&crate::tr!("Background task disconnected")); task_panel.finished(false); finished = true; break; }
          Err(std::sync::mpsc::TryRecvError::Empty) => break,
        }
      }
    }
    if let Some(index) = view.selected() && let Some(game) = games.borrow().get(index)
    { detail.update_time(game.settings.playtime_seconds.saturating_add(running.elapsed(index))); }
    if finished { active.borrow_mut().take(); progress.set_visible(false); persistence_task = false; }
    {
      let mut all = category_names.borrow().clone();
      for game in games.borrow().iter() { all.extend(game.settings.categories.clone()); }
      all = game::categories(&all.join(","));
      if all != *category_names.borrow() { *category_names.borrow_mut() = all.clone(); form.category_choices(&all); }
      if shown_categories != all { view.category_choices(&all); form.category_choices(&all); shown_categories = all; }
    }
    form.apply.set_sensitive(active.borrow().is_none() && !quitting.get());
    form.autosave();
    if quitting.get() && active.borrow().is_none() && !running.busy() && persistence_ready
      && let Some(mut game) = form.flush()
    {
      let mut library = games.borrow_mut();
      if let Some(index) = editing.get().filter(|index| *index < library.len())
      {
        // The editor snapshot predates any running session's final playtime.
        game.settings.playtime_seconds = game.settings.playtime_seconds.max(library[index].settings.playtime_seconds);
        library[index] = game;
      }
      else { editing.set(Some(library.len())); library.push(game); }
    }
    save_tick += 1;
    if active.borrow().is_none() && persistence_ready && !save_failed && (save_tick.is_multiple_of(10) || quitting.get())
    {
      let data = capture();
      match serde_json::to_string(&data)
      {
        Ok(fingerprint) if fingerprint != persisted =>
        {
          if let Ok(store) = &store
          {
            *active.borrow_mut() = Some(game::persistence::save(store.clone(), data, fingerprint));
            persistence_task = true; status.set_text(&crate::tr!("Saving library and settings…"));
          }
        }
        Err(error) => { save_failed = true; status.set_text(&crate::tr!("Failed to serialize configuration: {error}", error = error)); task_panel.finished(false); }
        _ => {},
      }
    }
    let busy = active.borrow().is_some(); let enabled = !busy && !quitting.get(); let selected = view.selected().is_some();
    for button in [&add, &components.refresh] { button.set_sensitive(enabled); }
    for button in [&preferences.read, &preferences.steam_import] { button.set_sensitive(enabled && !running.busy()); }
    add_game.local.set_sensitive(enabled); add_game.install.set_sensitive(enabled); add_game.script_install.set_sensitive(enabled); add_game.import.set_sensitive(enabled);
    components.source.set_sensitive(enabled); components.releases.set_sensitive(enabled && !available.borrow().is_empty());
    form.remove_data.set_sensitive(enabled && !running.busy() && editing.get().and_then(|index| games.borrow().get(index).map(|game| !game.settings.managed_directory.is_empty())).unwrap_or(false));
    form.remove.set_sensitive(enabled && !running.busy() && editing.get().is_some()); form.apply.set_sensitive(enabled); form.wine_options.scan.set_sensitive(enabled);
    detail.appearance.set_sensitive(enabled && selected); appearance.save.set_sensitive(enabled); edit.set_sensitive(enabled && selected && view.selected().is_none_or(|index| !running.contains(index))); launch.set_sensitive(!quitting.get() && persistence_ready && selected && view.selected().is_none_or(|index| !running.contains(index))); components.install.set_sensitive(enabled && !available.borrow().is_empty()); stop.set_sensitive(!quitting.get() && view.selected().is_some_and(|index| running.contains(index)));
    let selected_game = view.selected().and_then(|index| games.borrow().get(index).cloned());
    wine_button.set_visible(selected_game.as_ref().is_some_and(|game| game.settings.runner == "wine" && game.settings.steam_app_id.is_empty())); wine_button.set_sensitive(enabled);
    task_panel.update(busy, running.busy());
    if (busy || running.busy()) != last_busy { tray.set_busy(busy || running.busy()); last_busy = busy || running.busy(); }
    if quitting.get() && !busy && !running.busy() { application_hold.take(); main_window.destroy(); app.quit(); return glib::ControlFlow::Break; }
    glib::ControlFlow::Continue
  });
  window.present();
}
