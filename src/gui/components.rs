use adw::prelude::*;

#[derive(Clone)]
pub struct Components
{
  pub window:gtk::Window,
  pub source:gtk::ComboBoxText,
  pub refresh:gtk::Button,
  pub releases:gtk::ComboBoxText,
  pub root:gtk::Entry,
  pub install:gtk::Button,
  pub tasks:gtk::Button,
  pub emulators:super::plugin_resources::PluginResources,
  feedback:adw::ActionRow,
}

impl Components
{
  pub fn new(parent:&gtk::ApplicationWindow,tasks:gtk::Button)->Self
  {
    let shell=super::widgets::WindowShell::new(parent,&crate::tr!("Components and Runtimes"),740,600);
    let window=shell.window.clone();let tabs=adw::ViewStack::new();
    super::widgets::view_switcher(&shell,&tabs,&crate::tr!("Components and Runtimes"));
    let page=adw::PreferencesPage::new();
    let versions=super::widgets::group(&crate::tr!("Components"),"");
    let source=gtk::ComboBoxText::new();
    for (id,title) in [("lutris-runners",crate::tr!("Lutris Wine runners")),("wine",crate::tr!("Wine · Lutris (GitHub)")),("wine-ge","Wine-GE".into()),("proton",crate::tr!("GE-Proton")),("umu",crate::tr!("UMU Launcher")),("dxvk","DXVK".into()),("vkd3d","VKD3D-Proton".into()),("lutris-runtime",crate::tr!("Lutris Runtime"))] {source.append(Some(id),&title);}
    source.set_active_id(Some("dxvk"));
    let refresh=gtk::Button::builder().icon_name("view-refresh-symbolic").tooltip_text(crate::tr!("Fetch Available Versions")).valign(gtk::Align::Center).build();refresh.add_css_class("flat");
    let source_row=super::widgets::combo_row(&crate::tr!("Component Source"),&source);source_row.add_suffix(&refresh);versions.add(&source_row);
    let releases=gtk::ComboBoxText::new();versions.add(&super::widgets::combo_row(&crate::tr!("Version"),&releases));page.add(&versions);
    let location=super::widgets::group(&crate::tr!("Installation Location"),&crate::tr!("Each version has its own directory. Existing directories are preserved."));
    let root=super::entry(&crate::tr!("Select the component installation root"));let path=super::widgets::entry_row(&crate::tr!("Root Directory"),&root);super::append_file_button(&window,&path,&root,true);location.add(&path);page.add(&location);
    let download=super::widgets::group("",&crate::tr!("Installed components apply to the game selected when installation starts. Configure DLL deployment in the game’s Wine settings."));
    let install=gtk::Button::with_label(&crate::tr!("Download and Install"));install.add_css_class("suggested-action");install.set_sensitive(false);download.add(&super::widgets::action(&crate::tr!("Install Selected Version"),"",&install));
    let feedback=adw::ActionRow::builder().title(crate::tr!("Operation Failed")).visible(false).build();feedback.set_use_markup(false);download.add(&feedback);page.add(&download);
    tabs.add_titled(&page,Some("components"),&crate::tr!("Components")).set_icon_name(Some("application-x-addon-symbolic"));
    let emulators=super::plugin_resources::PluginResources::new(&window,&tabs);tabs.add_titled(&emulators.page,Some("emulators"),&crate::tr!("Emulators")).set_icon_name(Some("input-gaming-symbolic"));
    shell.header.pack_start(&tasks);shell.content(&tabs);
    Self {window,source,refresh,releases,root,install,tasks,emulators,feedback}
  }

  pub fn clear_feedback(&self) {self.feedback.set_visible(false);}
  pub fn error(&self,message:&str) {self.feedback.set_subtitle(message);self.feedback.set_visible(true);self.feedback.add_css_class("error");}
}
