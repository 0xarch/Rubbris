use adw::prelude::*;

#[derive(Clone)]
pub struct Preferences
{
  pub window: gtk::Window,
  pages: adw::ViewStack,
  pub database: gtk::Entry,
  pub config: gtk::Entry,
  pub runners: gtk::Entry,
  pub read: gtk::Button,
  pub steam_root: gtk::Entry,
  pub steam_import: gtk::Button,
  pub close_to_tray: gtk::CheckButton,
  pub tray_status: gtk::Label,
  pub error: gtk::Label,
  pub show_game_type: gtk::CheckButton,
  pub double_click: gtk::ComboBoxText,
}

impl Preferences
{
  pub fn library(&self) { self.pages.set_visible_child_name("library"); }

  pub fn new(parent: &gtk::ApplicationWindow) -> Self
  {
    let shell = super::widgets::WindowShell::new(parent, &crate::tr!("Settings"), 720, 640);
    let window = shell.window.clone();
    let pages = adw::ViewStack::new();
    let switcher = adw::ViewSwitcher::builder().stack(&pages).policy(adw::ViewSwitcherPolicy::Wide).build(); shell.header.set_title_widget(Some(&switcher));
    let general = adw::PreferencesPage::new();
    let behavior = super::widgets::group(&crate::tr!("Library"), "");
    let double_click = gtk::ComboBoxText::new(); double_click.append(Some("details"), &crate::tr!("Open game details")); double_click.append(Some("launch"), &crate::tr!("Launch game directly")); double_click.set_active_id(Some("details"));
    behavior.add(&super::field(&crate::tr!("Double-click a game"), &double_click)); let show_game_type = gtk::CheckButton::new(); behavior.add(&super::widgets::toggle(&crate::tr!("Show game type"), &show_game_type)); general.add(&behavior);
    let background = super::widgets::group(&crate::tr!("Run in background"), &crate::tr!("Closing the main window quits the application when the tray is unavailable."));
    let close_to_tray = gtk::CheckButton::new(); close_to_tray.set_active(true);
    background.add(&super::widgets::toggle(&crate::tr!("Enable the tray and hide the window when closed"), &close_to_tray));
    let tray_status = gtk::Label::new(Some(&crate::tr!("Loading tray settings"))); tray_status.set_xalign(0.0); tray_status.set_wrap(true); tray_status.add_css_class("dim-label"); background.add(&tray_status); general.add(&background);
    pages.add_titled(&general, Some("general"), &crate::tr!("General")).set_icon_name(Some("preferences-system-symbolic"));
    let library = adw::PreferencesPage::new();
    let paths = super::widgets::group(&crate::tr!("Lutris"), &crate::tr!("Import installed games, preserve local changes, and fill in missing images and playtime."));
    let database = super::entry(&crate::tr!("Path to pga.db")); let config = super::entry(&crate::tr!("Directory containing games and runners")); let runners = super::entry(&crate::tr!("Directory containing the wine subdirectory (optional)"));
    let base = crate::util::expand_home("~/.local/share/lutris").unwrap_or_else(|_| std::path::PathBuf::from("~/.local/share/lutris"));
    database.set_text(&base.join("pga.db").to_string_lossy()); config.set_text(&base.to_string_lossy()); runners.set_text(&base.join("runners").to_string_lossy());
    paths.add(&super::field(&crate::tr!("Database"), &super::path_input(&window, &database, false)));
    paths.add(&super::field(&crate::tr!("Configuration directory"), &super::path_input(&window, &config, true)));
    paths.add(&super::field(&crate::tr!("Runner directory"), &super::path_input(&window, &runners, true)));
    let read = gtk::Button::with_label(&crate::tr!("Import")); read.add_css_class("suggested-action"); paths.add(&super::widgets::action(&crate::tr!("Import games"), &crate::tr!("Read the local Lutris library"), &read));
    let error = gtk::Label::new(None); error.set_wrap(true); error.set_xalign(0.0); error.add_css_class("error"); error.set_visible(false); paths.add(&error); library.add(&paths);
    let steam = super::widgets::group(&crate::tr!("Steam"), &crate::tr!("Read locally installed games and launch them using the Steam client in PATH. Steam manages game execution, stopping, and playtime."));
    let steam_root = super::entry(&crate::tr!("Leave blank to detect automatically, or specify a Steam root directory containing steamapps"));
    steam.add(&super::field(&crate::tr!("Steam directory"), &super::path_input(&window, &steam_root, true)));
    let steam_import = gtk::Button::with_label(&crate::tr!("Import")); steam_import.add_css_class("suggested-action"); steam.add(&super::widgets::action(&crate::tr!("Import games"), &crate::tr!("Read the local Steam library"), &steam_import)); library.add(&steam);
    pages.add_titled(&library, Some("library"), &crate::tr!("Library")).set_icon_name(Some("applications-games-symbolic")); shell.content(&pages);
    Self { pages, steam_root, steam_import, window, database, config, runners, read, close_to_tray, tray_status, error, double_click, show_game_type }
  }
}
