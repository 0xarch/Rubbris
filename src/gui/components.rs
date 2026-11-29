use adw::prelude::*;

#[derive(Clone)]
pub struct Components
{
  pub window: gtk::Window,
  pub source: gtk::ComboBoxText,
  pub refresh: gtk::Button,
  pub releases: gtk::ComboBoxText,
  pub root: gtk::Entry,
  pub install: gtk::Button,
  pub tasks: gtk::Button,
  pub progress: gtk::ProgressBar,
}

impl Components
{
  pub fn new(parent: &gtk::ApplicationWindow) -> Self
  {
    let shell = super::widgets::WindowShell::new(parent, "组件与运行时", 740, 600); let window = shell.window.clone();
    let page = adw::PreferencesPage::new();
    let versions = super::widgets::group("选择组件", "从官方发布源获取可用版本。");
    let source = gtk::ComboBoxText::new();
    for (id, label) in [("wine", "Wine · Lutris"), ("proton", "GE-Proton"), ("umu", "UMU Launcher"), ("dxvk", "DXVK"), ("vkd3d", "VKD3D-Proton"), ("lutris-runtime", "Lutris 运行时")]
    { source.append(Some(id), label); } source.set_active_id(Some("dxvk"));
    let refresh = gtk::Button::builder().icon_name("view-refresh-symbolic").tooltip_text("获取可用版本").build();
    let source_row = super::field("组件源", &source); source_row.add_suffix(&refresh); versions.add(&source_row);
    let releases = gtk::ComboBoxText::new(); releases.set_hexpand(true); versions.add(&super::field("版本", &releases)); page.add(&versions);
    let location = super::widgets::group("安装位置", "每个版本独立存放，已有目录不会覆盖。");
    let root = super::entry("选择组件安装根目录"); location.add(&super::field("根目录", &super::path_input(&window, &root, true))); page.add(&location);
    let download = super::widgets::group("下载与安装", "兼容工具应用到开始安装时选中的游戏。DLL 包需要另行部署到 prefix。");
    let progress = gtk::ProgressBar::builder().show_text(true).build(); progress.set_margin_top(8); download.add(&progress);
    let install = gtk::Button::with_label("下载并安装"); install.add_css_class("suggested-action"); install.set_sensitive(false); install.set_halign(gtk::Align::Center); install.set_margin_top(16); download.add(&install); page.add(&download);
    let tasks = gtk::Button::builder().icon_name("view-list-symbolic").tooltip_text("查看任务与历史").build(); shell.header.pack_start(&tasks);
    shell.content(&page);
    Self { window, source, refresh, releases, root, install, tasks, progress }
  }
}
