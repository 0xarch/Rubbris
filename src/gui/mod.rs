mod add_game;
mod running;
mod categories;
mod appearance;
mod enhancements;
mod widgets;
mod toggle_group;
mod tray;
mod config;
mod wine_options;
mod execution_options;
mod components;
mod preferences;
mod plugin_ui;
mod plugin_resources;
mod images;
mod library;
mod details;
mod tasks;
use std::{cell::{Cell, RefCell}, rc::Rc, sync::Arc, time::Duration};
use gtk::glib;
use adw::prelude::*;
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
  widgets::accessible_label(widget,label);
  row.add_suffix(widget);
  row.set_activatable_widget(Some(widget));
  row
}

fn append_file_button(parent:&gtk::Window,row:&adw::EntryRow,entry:&gtk::Entry,folder:bool)
{
  use adw::prelude::*;
  let browse=gtk::Button::builder().icon_name("folder-open-symbolic").tooltip_text(if folder {crate::tr!("Select Directory")}else{crate::tr!("Select File")}).valign(gtk::Align::Center).build();
  browse.add_css_class("flat");row.add_suffix(&browse);
  let (parent,entry)=(parent.downgrade(),entry.clone());browse.connect_clicked(move |_| {
    let Some(parent)=parent.upgrade() else {return;};
    let chooser=gtk::FileChooserNative::builder().transient_for(&parent).modal(true).action(if folder {gtk::FileChooserAction::SelectFolder}else{gtk::FileChooserAction::Open}).accept_label(crate::tr!("Select")).cancel_label(crate::tr!("Cancel")).build();
    let entry=entry.clone();chooser.connect_response(move |chooser,response| {if response==gtk::ResponseType::Accept && let Some(path)=chooser.file().and_then(|file|file.path()) {entry.set_text(&path.to_string_lossy());}chooser.destroy();});chooser.show();
  });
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
  let style=adw::StyleManager::default();
  if style.is_high_contrast() {window.add_css_class("high-contrast");}
  let styled=window.downgrade();style.connect_high_contrast_notify(move |style| {if let Some(window)=styled.upgrade(){if style.is_high_contrast(){window.add_css_class("high-contrast");}else{window.remove_css_class("high-contrast");}}});
  let header = adw::HeaderBar::new();

  let add = gtk::Button::builder().icon_name("list-add-symbolic").tooltip_text(crate::tr!("Add Game")).build();
  let logs_button = gtk::Button::builder().icon_name("utilities-terminal-symbolic").tooltip_text(crate::tr!("View Logs")).build();
  let exit = gtk::Button::builder().icon_name("application-exit-symbolic").tooltip_text(crate::tr!("Quit Rubbris (Ctrl+Q)")).build(); let menu = gtk::MenuButton::builder().icon_name("open-menu-symbolic").tooltip_text(crate::tr!("Main Menu")).build();
  let preferences_command=gtk::Button::with_label(&crate::tr!("Preferences"));
  let about_command=gtk::Button::with_label(&crate::tr!("About Rubbris"));
  let shortcuts_command=gtk::Button::with_label(&crate::tr!("Keyboard Shortcuts"));
  let manage_categories = gtk::Button::with_label(&crate::tr!("Manage Categories…"));
  let popover = widgets::command_menu(&[(&crate::tr!("Manage Categories…"), &manage_categories), (&crate::tr!("View Logs"), &logs_button), (&crate::tr!("Preferences"), &preferences_command), (&crate::tr!("Keyboard Shortcuts"), &shortcuts_command), (&crate::tr!("About Rubbris"), &about_command), (&crate::tr!("Quit Rubbris"), &exit)]);
  menu.set_popover(Some(&popover)); header.pack_end(&menu);
  for button in [&manage_categories, &logs_button, &preferences_command, &shortcuts_command, &about_command, &exit] { let popover = popover.clone(); button.connect_clicked(move |_| popover.popdown()); }

  let layout = gtk::Box::new(gtk::Orientation::Vertical, 0);
  let view = library::LibraryView::new(); view.widget.set_vexpand(true); layout.append(&view.widget);
  header.set_title_widget(Some(&view.header_controls));
  header.set_centering_policy(adw::CenteringPolicy::Loose);
  let sidebar_toggle = gtk::ToggleButton::builder().icon_name("sidebar-show-symbolic").tooltip_text(crate::tr!("Show or Hide Sidebar")).active(true).build();
  view.widget.bind_property("show-sidebar", &sidebar_toggle, "active").bidirectional().sync_create().build();
  header.pack_start(&sidebar_toggle);
  header.pack_start(&add);
  view.content_toolbar.add_top_bar(&header);
  let sidebar_header = adw::HeaderBar::new();
  sidebar_header.set_title_widget(Some(&gtk::Label::new(Some(&crate::tr!("Rubbris")))));
  view.sidebar_toolbar.add_top_bar(&sidebar_header);
  let storage_warning = gtk::Label::new(None); storage_warning.set_wrap(true); storage_warning.add_css_class("error"); storage_warning.set_visible(false); view.content.prepend(&storage_warning);
  let detail = details::GameDetails::new(); view.add_details(&detail.widget);
  if let Some(parent)=detail.back.parent().and_downcast::<gtk::Box>() {parent.remove(&detail.back);}
  header.pack_start(&detail.back);detail.back.set_visible(false);
  let detail_title=adw::WindowTitle::new("","");detail.title.bind_property("label",&detail_title,"title").sync_create().build();
  {
    let (header,controls,back,add)=(header.clone(),view.header_controls.clone(),detail.back.clone(),add.clone());
    view.connect_details(move |details| {back.set_visible(details);add.set_visible(!details);header.set_title_widget(Some(if details {detail_title.upcast_ref::<gtk::Widget>()}else{controls.upcast_ref::<gtk::Widget>()}));});
  }
  {
    let library=view.clone();let keys=gtk::EventControllerKey::new();keys.connect_key_pressed(move |_,key,_,modifiers| {if key==gtk::gdk::Key::Left && modifiers.contains(gtk::gdk::ModifierType::ALT_MASK) {library.show_library();gtk::glib::Propagation::Stop}else{gtk::glib::Propagation::Proceed}});window.add_controller(keys);
  }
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
  let components = components::Components::new(&window,task_panel.indicator_button());
  let preferences = preferences::Preferences::new(&window);
  {
    let settings=preferences.window.clone();preferences_command.connect_clicked(move |_|settings.present());
    let parent=window.clone();about_command.connect_clicked(move |_| {
      let about=adw::AboutWindow::builder().transient_for(&parent).modal(true).application_name("Rubbris").application_icon("rubbris").version(env!("CARGO_PKG_VERSION")).developer_name("Rubbris Contributors").website("https://github.com/0xarch/Rubbris").license_type(gtk::License::Gpl30).build();about.set_application(parent.application().as_ref());about.present();
    });
    let parent=window.clone();shortcuts_command.connect_clicked(move |_| {
      let shell=widgets::WindowShell::new(&parent,&crate::tr!("Keyboard Shortcuts"),520,440);let page=adw::PreferencesPage::new();let group=widgets::group(&crate::tr!("General"),"");
      for (title,shortcut) in [(crate::tr!("Add Game"),"<Primary>n"),(crate::tr!("Search"),"<Primary>f"),(crate::tr!("Close Window"),"<Primary>w"),(crate::tr!("Back"),"<Alt>Left"),(crate::tr!("Context Menu"),"<Shift>F10"),(crate::tr!("Quit"),"<Primary>q")] {let row=adw::ActionRow::builder().title(title).build();row.add_suffix(&gtk::ShortcutLabel::new(shortcut));group.add(&row);}page.add(&group);shell.content(&page);shell.window.present();
    });
    let close=gtk::gio::SimpleAction::new("close-window",None);let app=application.clone();close.connect_activate(move |_,_| {if let Some(window)=app.active_window() {window.close();}});application.add_action(&close);application.set_accels_for_action("app.close-window",&["<Primary>w"]);
  }
  let emulator_resources = components.emulators.clone();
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
      images::invalidate();
      detail.load(&updated);
      view.refresh(&games.borrow());
      appearance.window.close();
    });
  }
  {
    let view = view.clone(); preferences.show_game_type.connect_active_notify(move |toggle| view.set_show_game_type(toggle.is_active()));
  }
  let available: Rc<RefCell<Vec<crate::types::ComponentRelease>>> = Rc::new(RefCell::new(vec![]));
  let defaults = Rc::new(RefCell::new(GameSettings { source: "rubbris".into(), runner: "linux".into(), wine: "wine".into(), arch: "auto".into(), ..Default::default() }));
  let active: Rc<RefCell<Option<TaskHandle>>> = Rc::new(RefCell::new(None));
  let resource_task=Rc::new(Cell::new(false));
  let component_task=Rc::new(Cell::new(false));
  let removing_resource=Rc::new(Cell::new(false));
  {let active=active.clone();emulator_resources.cancel.connect_clicked(move |_|{if let Some(handle)=active.borrow().as_ref(){handle.cancel();}});}
  {
    let (active,form,running)=(active.clone(),form.clone(),running.clone());let button=form.configure_emulator.clone();
    button.connect_clicked(move |_| {
      if active.borrow().is_some() || running.busy() {return;}
      match form.read() {Ok(game)=>*active.borrow_mut()=Some(crate::plugin::configure_game(game.settings)),Err(error)=>form.error(&error)}
    });
  }
  {
    let (dialog,resource_form)= (emulator_resources.clone(),form.clone());
    let button=resource_form.resources.clone();button.connect_clicked(move |_| {resource_form.suspend();widgets::open_related(&dialog.window,&resource_form.window);if let Some((id,resource))=resource_form.resource_target() {dialog.select(&id,resource.as_deref());}else{dialog.window.present();}});
  }
  for (button,operation) in [(&emulator_resources.refresh,0),(&emulator_resources.install,1),(&emulator_resources.use_local,2),(&emulator_resources.use_version,3),(&emulator_resources.remove,4),(&emulator_resources.configure,5)] {
    let (dialog,active,resource_task,parent,running,removing_resource)=(emulator_resources.clone(),active.clone(),resource_task.clone(),emulator_resources.window.clone(),running.clone(),removing_resource.clone());
    button.connect_clicked(move |_| {
      if active.borrow().is_some() || (operation==4 && running.busy()) {dialog.finished(&Err(crate::tr!("Another task is using these resources; wait for it to finish")),false);return;}
      let Some((id,resource))=dialog.selected() else {return;};
      let release=dialog.selected_release();let installation=dialog.selected_installation();let local=dialog.local.text().to_string();
      let removal_target=installation.clone();
      let (active,resource_task,dialog,running,removing_resource)=(active.clone(),resource_task.clone(),dialog.clone(),running.clone(),removing_resource.clone());
      let start=Rc::new(move || {
        if active.borrow().is_some() || (operation==4 && running.busy()) {return;}
        let (id,resource,release,installation,local)=(id.clone(),resource.clone(),release.clone(),installation.clone(),local.clone());
        resource_task.set(true);removing_resource.set(operation==4);dialog.busy(true);
        *active.borrow_mut()=Some(crate::task::spawn(move |context| {
          use crate::plugin::resources;
          match operation {
            0=> {let catalog=resources::catalog(&resource,&context)?;if catalog.is_empty(){return Err(crate::tr!("No compatible downloads are available; select a local package or visit the project website"));}context.events.send(TaskEvent::Catalog(catalog)).map_err(|e|e.to_string())?;},
            1=> {let release=release.ok_or_else(||crate::tr!("Select a version"))?;let path=resources::install(&id,&resource,&release,&context)?;context.log(format!("{}\n",path.display()));},
            2=> {let path=crate::util::expand_home(&local)?;let path=resources::import_local(&id,&resource,&path,&context)?;context.log(format!("{}\n",path.display()));},
            3=>resources::select(&id,&resource,&installation.ok_or_else(||crate::tr!("Select a version"))?)?,
            4=>resources::remove(&id,&resource,&installation.ok_or_else(||crate::tr!("Select a version"))?)?,
            _=> {
              let selected=resources::installed(&id,&resource)?.ok_or_else(||crate::tr!("Not installed"))?;
              if selected.executable.extension().is_some_and(|extension|extension.eq_ignore_ascii_case("exe")) {return Err(crate::tr!("Configure this Windows emulator from the game settings with Wine or Proton selected"));}
              let mut environment=std::collections::BTreeMap::new();if selected.executable.to_string_lossy().to_ascii_lowercase().ends_with(".appimage") {environment.insert("APPIMAGE_EXTRACT_AND_RUN".into(),"1".into());}
              return crate::process::run(crate::types::LaunchSpec {executable:selected.executable,arguments:vec![],working_directory:Some(selected.directory),environment,execution:Default::default()},context);
            }
          }
          Ok(crate::tr!("Operation completed"))
        }));
      });
      if operation==4 {
        if let Some(selected)=removal_target {plugin_ui::confirm_removal(&parent,&selected.version,&selected.directory,start);}
      } else {start();}
    });
  }

  {
    let (active,running,status,parent)=(active.clone(),running.clone(),status.clone(),window.clone().upcast::<gtk::Window>());
    detail.connect_plugin_action(move |game,action| {
      let (active,running,status)=(active.clone(),running.clone(),status.clone());
      let destructive=action.destructive;
      let start=Rc::new(move || {
        if active.borrow().is_some() || running.busy() {return;}
        if let Some(provider)=&game.settings.provider {
          *active.borrow_mut()=Some(crate::plugin::action(provider.plugin_id.clone(),provider.type_id.clone(),action.id.clone(),serde_json::json!({}),Some(game.clone())));
          status.set_text(&crate::tr!("Running plugin task…"));
        }
      });
      plugin_ui::confirm(&parent,destructive,start);
    });
  }
  let capture = {
    let (games, defaults, preferences, components, category_names) = (games.clone(), defaults.clone(), preferences.clone(), components.clone(), category_names.clone());
    move || AppData {
      categories: category_names.borrow().clone(),
      games: games.borrow().clone(), defaults: defaults.borrow().clone(), database: preferences.database.text().into(),
      config: preferences.config.text().into(), runners: preferences.runners.text().into(), component_root: components.root.text().into(),
      steam_root: String::new(), plugin_settings: preferences.settings(), plugin_enabled: preferences.plugin_enabled.borrow().clone(),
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
    let (library,games,running,active,editing,install_target,status)=(view.clone(),games.clone(),running.clone(),active.clone(),editing.clone(),install_target.clone(),status.clone());
    view.connect_reorder(move |source,target| {
      // Running sessions and management results still refer to library indices.
      if running.busy() || active.borrow().is_some() {status.set_text(&crate::tr!("Stop running tasks before reordering games"));return;}
      let selected=library.selected().and_then(|index|games.borrow().get(index).map(|game|game.settings.game_id.clone()));
      let editor=editing.get().and_then(|index|games.borrow().get(index).map(|game|game.settings.game_id.clone()));
      let moved={let mut games=games.borrow_mut();game::reorder(&mut games,source,target).is_some()};
      if !moved {return;}
      let editor=editor.and_then(|id|games.borrow().iter().position(|game|game.settings.game_id==id));editing.set(editor);install_target.set(None);
      library.clear_selection();library.refresh(&games.borrow());
      if let Some(index)=selected.and_then(|id|games.borrow().iter().position(|game|game.settings.game_id==id)) {library.select(index);}
    });
  }

  {
    let (form,add_game,defaults,editing,active,names)=(form.clone(),add_game.clone(),defaults.clone(),editing.clone(),active.clone(),category_names.clone());
    let button=add_game.console.clone();button.connect_clicked(move |_| {
      if active.borrow().is_some() {return;}
      add_game.window.set_visible(false);editing.set(None);
      form.load_draft(&LibraryGame {name:String::new(),settings:defaults.borrow().clone(),error:None});
      form.select_console();form.category_choices(&names.borrow());form.window.set_title(Some(&crate::tr!("Add a console game")));form.window.present();
    });
  }
  {
    let active = active.clone();
    task_panel.stop.connect_clicked(move |_| { if let Some(handle) = active.borrow().as_ref() { handle.cancel(); } });
  }
  {
    let (window,source) = (task_panel.window.clone(),components.window.clone());
    components.tasks.connect_clicked(move |_| widgets::open_related(&window,&source));
  }
  {
    let tools=components.clone();view.components.connect_clicked(move |_|{tools.emulators.load();tools.window.present();});
    let (available,releases,install)=(available.clone(),components.releases.clone(),components.install.clone());
    components.source.connect_changed(move |_|{available.borrow_mut().clear();releases.remove_all();install.set_sensitive(false);});
  }
  let quitting = Rc::new(Cell::new(false));
  let (tray, tray_events) = tray::TrayController::start(); let mut application_hold = Some(application.hold());
  for (button, dialog) in [(&view.preferences, &preferences.window), (&logs_button, &logs_window)]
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
    let (view, detail, games, parent, names,running,active,editing,status) = (view.clone(), detail.clone(), games.clone(), window.clone(), category_names.clone(),running.clone(),active.clone(),editing.clone(),status.clone());
    let context_view = view.clone();
    view.connect_context(move |index, action| {
      if matches!(action,"move-up"|"move-down") {
        if running.busy() || active.borrow().is_some() {status.set_text(&crate::tr!("Stop running tasks before reordering games"));return;}
        let endpoints={let games=games.borrow();let target=if action=="move-up" {index.checked_sub(1)}else{index.checked_add(1)};target.and_then(|target|Some((games.get(index)?.settings.game_id.clone(),games.get(target)?.settings.game_id.clone())))};
        if let Some((source,target))=endpoints {
          let editor=editing.get().and_then(|index|games.borrow().get(index).map(|game|game.settings.game_id.clone()));
          let moved={game::reorder(&mut games.borrow_mut(),&source,&target).is_some()};
          if moved {editing.set(editor.and_then(|id|games.borrow().iter().position(|game|game.settings.game_id==id)));context_view.clear_selection();context_view.refresh(&games.borrow());if let Some(index)=games.borrow().iter().position(|game|game.settings.game_id==source){context_view.select(index);}}
        }
        return;
      }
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
    let root = components.root.clone();
    add_game.install.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      if let Some((name, setup, mut settings)) = dialog.request() {
        settings.wine_options.component_root = root.text().into();
        *active.borrow_mut() = Some(game::managed::install(name, setup, settings)); dialog.window.close(); status.set_text(&crate::tr!("Running Windows installer…"));
      }
    });
  }
  {
    let (active, dialog, status) = (active.clone(), add_game.clone(), status.clone());
    let root = components.root.clone();
    add_game.script_install.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      if let Some(mut settings) = dialog.settings() {
        settings.wine_options.component_root = root.text().into();
        *active.borrow_mut() = Some(game::script::install(dialog.script_path(), settings)); dialog.window.close(); status.set_text(&crate::tr!("Installing from Lutris script…")); }
    });
  }
  {
    let (active, form, editing, defaults, names) = (active.clone(), form.clone(), editing.clone(), defaults.clone(), category_names.clone());
    add_game.local.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      editing.set(None); form.load_draft(&LibraryGame { name: String::new(), settings: defaults.borrow().clone(), error: None });
      form.category_choices(&names.borrow()); form.window.set_title(Some(&crate::tr!("Add Game"))); form.window.present(); form.wine_options.scan.emit_clicked();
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
          if !library.get(index).is_some_and(|game| game.settings.game_id == expected.settings.game_id) { return; }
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
    let (running, games, view, status, parent, list, quitting,preferences) = (running.clone(), games.clone(), view.clone(), status.clone(), window.clone(), task_panel.list.clone(), quitting.clone(),preferences.clone());
    let root = components.root.clone();
    launch.connect_clicked(move |_| {
      preferences.settings();
      if quitting.get() { return; }
      let Some(index) = view.selected() else { return; };
      let Some(mut game) = games.borrow().get(index).cloned() else { return; };
      game.settings.wine_options.component_root = root.text().into();
      if let Some(error) = &game.error { status.set_text(error); return; }
      if let Err(error) = running.start(index, game, &parent, &list) { status.set_text(&error); }
    });
  }
  {
    let scan = form.wine_options.scan.clone(); add_game.tools.scan.connect_clicked(move |_| scan.emit_clicked());
  }
  let mut wine_commands = Vec::new();
  for (id, label) in [("winecfg", crate::tr!("Wine configuration")), ("regedit", crate::tr!("Registry Editor")), ("wineconsole", crate::tr!("Wine console")), ("control", crate::tr!("Control Panel")), ("taskmgr", crate::tr!("Task Manager")), ("winetricks", crate::tr!("Winetricks")), ("wineshell", crate::tr!("Wine terminal"))]
  {
    let button = gtk::Button::with_label(&label); wine_actions.append(&button); wine_commands.push((label, button.clone()));
    let (active, games, view, status, menu, running) = (active.clone(), games.clone(), view.clone(), status.clone(), wine_button.clone(), running.clone());
    let root = components.root.clone();
    button.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      if let Some(index) = view.selected() && let Some(mut game) = games.borrow().get(index).cloned()
      {
        game.settings.wine_options.component_root = root.text().into();
        let shared = running.using_prefix(&game.settings);
        if shared && !running.contains(index)
        {
          menu.popdown();
          status.set_text(&crate::tr!("A game is using this Wine prefix. Stop that task first"));
          return;
        }
        menu.popdown(); status.set_text(&crate::tr!("Running Wine tool…")); *active.borrow_mut() = Some(game::wine::utility(game.settings, id.to_string(), shared));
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
    let root = components.root.clone();
    let read = preferences.read.clone(); read.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      let db = std::path::PathBuf::from(preferences.database.text().as_str()); let cfg = std::path::PathBuf::from(preferences.config.text().as_str()); let runners = std::path::PathBuf::from(preferences.runners.text().as_str());
      if !db.is_absolute() || !cfg.is_absolute() || (!preferences.runners.text().is_empty() && !runners.is_absolute())
      { preferences.error.set_text(&crate::tr!("Database and configuration directories must use absolute paths")); preferences.error.set_visible(true); return; }
      preferences.error.set_visible(false); *active.borrow_mut() = Some(game::read_library(db, cfg, runners, root.text().into())); preferences.window.set_visible(false); status.set_text(&crate::tr!("Reading Lutris library…"));
    });
  }

  {
    let (active, available, components, status,component_task) = (active.clone(), available.clone(), components.clone(), status.clone(),component_task.clone());
    let (games, view) = (games.clone(), view.clone());
    let refresh = components.refresh.clone(); refresh.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      available.borrow_mut().clear(); components.releases.remove_all(); components.install.set_sensitive(false);
      let source = components.source.active_id().map(|s| s.to_string()).unwrap_or_default();
      let pin = view.selected().and_then(|index| games.borrow().get(index).map(|game| game.settings.wine_options.proton_path.clone()));
      *active.borrow_mut() = Some(runtime::refresh(source, pin));
      component_task.set(true);components.clear_feedback(); status.set_text(&crate::tr!("Fetching component catalog…"));
    });
  }
  {
    let (active, available, components, view, install_target, status,component_task) = (active.clone(), available.clone(), components.clone(), view.clone(), install_target.clone(), status.clone(),component_task.clone());
    let install = components.install.clone(); install.connect_clicked(move |_| {
      if active.borrow().is_some() { return; }
      let Some(release) = components.releases.active().and_then(|index| available.borrow().get(index as usize).cloned()) else { components.error(&crate::tr!("Fetch and select a component version first")); return; };
      let root = std::path::PathBuf::from(components.root.text().as_str()); if !root.is_absolute() { components.error(&crate::tr!("Enter an absolute path for the component installation root")); return; }
      install_target.set(view.selected()); *active.borrow_mut() = Some(runtime::install(release, root)); component_task.set(true);components.clear_feedback(); status.set_text(&crate::tr!("Downloading and installing component…"));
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
  let (app, main_window) = (application.clone(), window.clone()); let mut last_busy = false; let mut last_online = false; let mut tray_enabled = false; let mut tray_games=Vec::new();
  glib::timeout_add_local(Duration::from_millis(50), move || {
    for _ in 0..32
    {
      match tray_events.try_recv()
      {
        Ok(AppEvent::ShowWindow(token)) if !quitting.get() => { if let Some(token) = token { main_window.set_startup_id(&token); } main_window.present(); }
        Ok(AppEvent::LaunchGame {id,token}) if !quitting.get() && persistence_ready=> {
          preferences.settings();
          if removing_resource.get() {status.set_text(&crate::tr!("Wait for the resource removal to finish before launching a game"));main_window.present();continue;}
          let game={games.borrow().iter().enumerate().find(|(_,game)|game.settings.game_id==id).map(|(index,game)|(index,game.clone()))};
          if let Some((index,mut game))=game {
            game.settings.wine_options.component_root = components.root.text().into();
            if let Some(token)=token {game.settings.environment.insert("XDG_ACTIVATION_TOKEN".into(),token);}
            if let Err(error)=running.start(index,game,&main_window,&task_panel.list) {status.set_text(&error);main_window.present();}
          } else {status.set_text(&crate::tr!("This game is no longer in the library"));main_window.present();}
        }
        Ok(AppEvent::StopTask) if !quitting.get() => { running.cancel(None); if let Some(handle) = active.borrow().as_ref() { handle.cancel(); status.set_text(&crate::tr!("Stopping current task…")); } }
        Ok(AppEvent::Quit) => request_exit(&quitting, &active, &status, &main_window, &dialogs),
        Ok(AppEvent::TrayChanged(_)) => {
          if !tray.context.tray_available() && !quitting.get() && !main_window.is_visible() {main_window.present();}
        }
        Ok(_) => {}, Err(_) => break,
      }
    }
    let desired_tray = persistence_ready && preferences.close_to_tray.is_active();
    if desired_tray != tray_enabled { tray.set_enabled(desired_tray); tray_enabled = desired_tray; }
    let online = tray.context.tray_available();
    if online != last_online
    {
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
            preferences.load_plugins(&data);
            emulator_resources.load();
            for (id,button) in preferences.resource_buttons.borrow().iter() {let (dialog,id,source)=(emulator_resources.clone(),id.clone(),preferences.window.clone());button.connect_clicked(move |_|{widgets::open_related(&dialog.window,&source);dialog.select(&id,None);});}
            view.plugin_types();
            for import in preferences.imports.borrow().iter() {
              let (active, running, status, import)=(active.clone(), running.clone(), status.clone(), import.clone());
              let button=import.action.clone();let parent=preferences.window.clone();
              button.connect_clicked(move |_| {
                let (active,running,status,import)=(active.clone(),running.clone(),status.clone(),import.clone());
                let destructive=import.destructive;
                let start=Rc::new(move || {
                  if active.borrow().is_some() || running.busy() {return;}
                  *active.borrow_mut()=Some(if let Some(action_id)=&import.action_id {crate::plugin::action(import.plugin_id.clone(),import.view_id.clone().unwrap_or_default(),action_id.clone(),import.settings(),None)} else {crate::service::import_games(import.plugin_id.clone(),import.settings())});
                  status.set_text(&crate::tr!("Running plugin task…"));
                });
                plugin_ui::confirm(&parent,destructive,start);
              });
            }
            preferences.database.set_text(&data.database); preferences.config.set_text(&data.config); preferences.runners.set_text(&data.runners);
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
                if let Some(existing) = games.iter_mut().find(|game| match (&incoming.settings.provider,&game.settings.provider) {
                  (Some(a),Some(b))=>a.plugin_id==b.plugin_id && a.external_id==b.external_id,
                  (None,None)=>game.name==incoming.name && game.settings.runner==incoming.settings.runner && game.settings.executable==incoming.settings.executable,
                  _=>false,
                })
                {
                  if existing.settings.source == "lutris" && incoming.settings.source == "lutris" && incoming.settings.runner == "wine"
                  {
                    let old = &mut existing.settings.wine_options;
                    let imported = incoming.settings.wine_options;
                    if old.service.is_empty() { old.service = imported.service.clone(); }
                    if old.appid.is_empty() && old.service == imported.service { old.appid = imported.appid; }
                    if let Some(root) = imported.components.get("lutris-runtime")
                    { old.components.entry("lutris-runtime".into()).or_insert_with(|| root.clone()); }
                  }
                  existing.settings.source = incoming.settings.source.clone();
                  if existing.settings.icon_path.is_empty() { existing.settings.icon_path = incoming.settings.icon_path; }
                  if existing.settings.banner_path.is_empty() { existing.settings.banner_path = incoming.settings.banner_path; }
                  existing.settings.playtime_seconds = existing.settings.playtime_seconds.max(incoming.settings.playtime_seconds);
                }
                else { let mut incoming=incoming; crate::plugin::ensure_id(&mut incoming.settings); games.push(incoming); }
              }
            }
            view.refresh(&games.borrow());
          }
          Ok(TaskEvent::LocalRunners(result)) => { add_game.tools.found(result.clone()); form.wine_options.found(result); }
          Ok(TaskEvent::Catalog(result)) if resource_task.get() => emulator_resources.set_catalog(result),
          Ok(TaskEvent::Catalog(result)) => { components.releases.remove_all(); for release in &result { components.releases.append_text(&crate::tr!("{name} {version} · {checksum}", name = release.name, version = release.version, checksum = if release.sha256.is_some() { crate::tr!("SHA-256") } else if release.kind == "proton" { "SHA-512".into() } else { crate::tr!("No upstream checksum") })); } *available.borrow_mut() = result; if !available.borrow().is_empty() { components.releases.set_active(Some(0)); } }
          Ok(TaskEvent::Installed { kind, path }) => {
            runtime::apply_component(&mut defaults.borrow_mut(), &kind, &path);
            if let Some(index) = install_target.take() && let Some(game) = games.borrow_mut().get_mut(index)
              && (game.settings.runner == "wine" || kind == "runtime" && runtime::is_library_runtime(&path))
            { runtime::apply_component(&mut game.settings, &kind, &path); }
            view.refresh(&games.borrow()); logs.buffer().insert(&mut logs.buffer().end_iter(), &crate::tr!("Installation directory: {directory}\n", directory = path.display()));
          }
          Ok(TaskEvent::Progress { label, current, total }) => {
            task_panel.determinate.set(total.is_some_and(|size| size > 0));
            progress.set_visible(true);
            if resource_task.get() {if let Some(total)=total.filter(|size|*size>0) {emulator_resources.progress.set_fraction(current as f64/total as f64);}else{emulator_resources.progress.pulse();}emulator_resources.progress.set_text(Some(&label));}
            if let Some(total) = total.filter(|n| *n > 0) { let fraction = (current as f64 / total as f64).clamp(0.0, 1.0); let text = crate::tr!("{label} · {current} / {total} MiB", label = label, current = format!("{:.1}", current as f64 / 1048576.0), total = format!("{:.1}", total as f64 / 1048576.0)); progress.set_fraction(fraction); progress.set_text(Some(&text)); }
            else { progress.pulse(); progress.set_text(Some(&crate::tr!("{label} · {current}", label = label, current = current))); }
          }
          Ok(TaskEvent::Finished(result)) => { if resource_task.replace(false) {removing_resource.set(false);emulator_resources.finished(&result,handle.is_cancelled());}
            if component_task.replace(false) && !handle.is_cancelled() && let Err(error)=&result {components.error(error);}
            if persistence_task && let Err(error) = &result
            {
              save_failed = true;
              storage_warning.set_text(&crate::tr!("Autosave unavailable: {error}. Changes have not been saved. Fix the configuration file and restart.", error = error));
              storage_warning.set_visible(true);
              if quitting.replace(false)
              {
                main_window.set_sensitive(true); for dialog in &dialogs { dialog.set_sensitive(true); } main_window.present();
              }
            } let success = result.is_ok(); let message = result.unwrap_or_else(|error| error); status.set_text(&message); if handle.is_cancelled() {task_panel.cancelled();}else{task_panel.finished(success);} status.set_tooltip_text(Some(&message)); logs.buffer().insert(&mut logs.buffer().end_iter(), &format!("{message}\n")); finished = true; break; }
          Err(std::sync::mpsc::TryRecvError::Disconnected) => { if resource_task.replace(false) {removing_resource.set(false);emulator_resources.busy(false);} status.set_text(&crate::tr!("Background task disconnected")); task_panel.finished(false); finished = true; break; }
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
    if tray_enabled && persistence_ready && save_tick.is_multiple_of(10) {
      let entries=games.borrow().iter().enumerate().map(|(index,game)|tray::TrayGame {id:game.settings.game_id.clone(),name:game.name.clone(),enabled:game.error.is_none() && crate::plugin::unavailable(&game.settings).is_none() && !running.contains(index) && !quitting.get() && !removing_resource.get()}).collect::<Vec<_>>();
      if entries!=tray_games {tray.set_games(entries.clone());tray_games=entries;}
    }
    let busy = active.borrow().is_some(); let enabled = !busy && !quitting.get(); let selected = view.selected().is_some();
    for button in [&add, &components.refresh] { button.set_sensitive(enabled); }
    preferences.read.set_sensitive(enabled && !running.busy());
    for import in preferences.imports.borrow().iter() {import.action.set_sensitive(enabled && !running.busy());}
    add_game.local.set_sensitive(enabled); add_game.install.set_sensitive(enabled); add_game.script_install.set_sensitive(enabled); add_game.import.set_sensitive(enabled);
    components.source.set_sensitive(enabled); components.releases.set_sensitive(enabled && !available.borrow().is_empty());
    form.remove_data.set_sensitive(enabled && !running.busy() && editing.get().and_then(|index| games.borrow().get(index).map(|game| !game.settings.managed_directory.is_empty())).unwrap_or(false));
    form.remove.set_sensitive(enabled && !running.busy() && editing.get().is_some()); form.apply.set_sensitive(enabled); form.wine_options.scan.set_sensitive(enabled);
    detail.appearance.set_sensitive(enabled && selected); appearance.save.set_sensitive(enabled); edit.set_sensitive(enabled && selected && view.selected().is_none_or(|index| !running.contains(index))); launch.set_sensitive(!quitting.get() && persistence_ready && selected && view.selected().is_some_and(|index|games.borrow().get(index).is_some_and(|game|game.error.is_none() && crate::plugin::unavailable(&game.settings).is_none())) && view.selected().is_none_or(|index| !running.contains(index))); components.install.set_sensitive(enabled && !available.borrow().is_empty()); stop.set_sensitive(!quitting.get() && view.selected().is_some_and(|index| running.contains(index)));
    let selected_game = view.selected().and_then(|index| games.borrow().get(index).cloned());
    wine_button.set_visible(selected_game.as_ref().is_some_and(|game| game.settings.runner == "wine" && game.settings.provider.is_none())); wine_button.set_sensitive(enabled);
    task_panel.update(busy, running.busy());
    if (busy || running.busy()) != last_busy { tray.set_busy(busy || running.busy()); last_busy = busy || running.busy(); }
    if quitting.get() && !busy && !running.busy() { application_hold.take(); main_window.destroy(); app.quit(); return glib::ControlFlow::Break; }
    glib::ControlFlow::Continue
  });
  window.present();
}
