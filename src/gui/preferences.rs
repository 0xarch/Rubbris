use adw::prelude::*;

#[derive(Clone)]
pub struct Preferences
{
  pub window: gtk::Window,
  pub database: gtk::Entry,
  pub config: gtk::Entry,
  pub runners: gtk::Entry,
  pub read: gtk::Button,
  pub close_to_tray: gtk::CheckButton,
  pub tray_status: gtk::Label,
  pub error: gtk::Label,
  pub show_game_type: gtk::CheckButton,
  pub double_click: gtk::ComboBoxText,
}

impl Preferences
{
  pub fn new(parent: &gtk::ApplicationWindow) -> Self
  {
    let shell = super::widgets::WindowShell::new(parent, "设置", 720, 640);
    let window = shell.window.clone();
    let pages = adw::ViewStack::new();
    let switcher = adw::ViewSwitcher::builder().stack(&pages).policy(adw::ViewSwitcherPolicy::Wide).build(); shell.header.set_title_widget(Some(&switcher));
    let general = adw::PreferencesPage::new();
    let behavior = super::widgets::group("游戏库", "");
    let double_click = gtk::ComboBoxText::new(); double_click.append(Some("details"), "进入游戏详情"); double_click.append(Some("launch"), "直接启动游戏"); double_click.set_active_id(Some("details"));
    behavior.add(&super::field("双击游戏", &double_click)); let show_game_type = gtk::CheckButton::new(); behavior.add(&super::widgets::toggle("显示游戏类型", &show_game_type)); general.add(&behavior);
    let background = super::widgets::group("后台运行", "托盘不可用时，关闭主窗口会退出应用。");
    let close_to_tray = gtk::CheckButton::new(); close_to_tray.set_active(true);
    background.add(&super::widgets::toggle("启用托盘并在关闭窗口时隐藏", &close_to_tray));
    let tray_status = gtk::Label::new(Some("正在加载托盘设置")); tray_status.set_xalign(0.0); tray_status.set_wrap(true); tray_status.add_css_class("dim-label"); background.add(&tray_status); general.add(&background);
    pages.add_titled(&general, Some("general"), "常规").set_icon_name(Some("preferences-system-symbolic"));
    let library = adw::PreferencesPage::new();
    let paths = super::widgets::group("Lutris 位置", "");
    let database = super::entry("pga.db 路径"); let config = super::entry("包含 games 与 runners 的目录"); let runners = super::entry("包含 wine 子目录的目录（可选）");
    let base = crate::util::expand_home("~/.local/share/lutris").unwrap_or_else(|_| std::path::PathBuf::from("~/.local/share/lutris"));
    database.set_text(&base.join("pga.db").to_string_lossy()); config.set_text(&base.to_string_lossy()); runners.set_text(&base.join("runners").to_string_lossy());
    paths.add(&super::field("数据库", &super::path_input(&window, &database, false)));
    paths.add(&super::field("配置目录", &super::path_input(&window, &config, true)));
    paths.add(&super::field("运行器目录", &super::path_input(&window, &runners, true))); library.add(&paths);
    let import = super::widgets::group("导入游戏", "相同名称、路径和运行方式的条目保留本地配置；空图片与已有时长会补全。");
    let read = gtk::Button::with_label("读取 Lutris 游戏库"); read.add_css_class("suggested-action"); read.set_halign(gtk::Align::Center); read.set_margin_top(8); import.add(&read);
    let error = gtk::Label::new(None); error.set_wrap(true); error.set_xalign(0.0); error.add_css_class("error"); error.set_visible(false); import.add(&error); library.add(&import);
    pages.add_titled(&library, Some("library"), "游戏库").set_icon_name(Some("applications-games-symbolic")); shell.content(&pages);
    Self { window, database, config, runners, read, close_to_tray, tray_status, error, double_click, show_game_type }
  }
}
