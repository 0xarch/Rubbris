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
    let shell = super::widgets::WindowShell::new(parent, crate::tr!("Components and runtimes").as_str(), 740, 600); let window = shell.window.clone();
    let page = adw::PreferencesPage::new();
    let versions = super::widgets::group(crate::tr!("Select component").as_str(), crate::tr!("Fetch available versions from official release sources.").as_str());
    let source = gtk::ComboBoxText::new();
    for (id, label) in [("wine", crate::tr!("Wine · Lutris").as_str()), ("proton", crate::tr!("GE-Proton").as_str()), ("umu", crate::tr!("UMU Launcher").as_str()), ("dxvk", crate::tr!("DXVK").as_str()), ("vkd3d", crate::tr!("VKD3D-Proton").as_str()), ("lutris-runtime", crate::tr!("Lutris runtime").as_str())]
    { source.append(Some(id), label); } source.set_active_id(Some("dxvk"));
    let refresh = gtk::Button::builder().icon_name("view-refresh-symbolic").tooltip_text(crate::tr!("Fetch available versions").as_str()).build();
    let source_row = super::field(crate::tr!("Component source").as_str(), &source); source_row.add_suffix(&refresh); versions.add(&source_row);
    let releases = gtk::ComboBoxText::new(); releases.set_hexpand(true); versions.add(&super::field(crate::tr!("Version").as_str(), &releases)); page.add(&versions);
    let location = super::widgets::group(crate::tr!("Installation location").as_str(), crate::tr!("Each version has its own directory. Existing directories are preserved.").as_str());
    let root = super::entry(crate::tr!("Select the component installation root").as_str()); location.add(&super::field(crate::tr!("Root directory").as_str(), &super::path_input(&window, &root, true))); page.add(&location);
    let download = super::widgets::group(crate::tr!("Download and Install").as_str(), crate::tr!("Compatibility tools apply to the game selected when installation starts. Deploy DLL packages to the prefix separately.").as_str());
    let progress = gtk::ProgressBar::builder().show_text(true).build(); progress.set_margin_top(8); download.add(&progress);
    let install = gtk::Button::with_label(crate::tr!("Download and Install").as_str()); install.add_css_class("suggested-action"); install.set_sensitive(false); download.add(&super::widgets::action(crate::tr!("Install selected version").as_str(), crate::tr!("Download and install into the selected directory").as_str(), &install)); page.add(&download);
    let tasks = gtk::Button::builder().icon_name("view-list-symbolic").tooltip_text(crate::tr!("View tasks and history").as_str()).build(); shell.header.pack_start(&tasks);
    shell.content(&page);
    Self { window, source, refresh, releases, root, install, tasks, progress }
  }
}
