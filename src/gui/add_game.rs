use adw::prelude::*;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
pub struct AddGame
{
  pub window: gtk::Window,
  pub local: gtk::Button,
  pub console: gtk::Button,
  pub import: gtk::Button,
  pub install: gtk::Button,
  name: gtk::Entry,
  setup: gtk::Entry,
  wine: gtk::Entry,
  pub tools: super::wine_options::WineControls,
  pub script_install: gtk::Button,
  script: gtk::Entry,
  error: gtk::Label,
}
impl AddGame
{
  pub fn new(parent: &gtk::ApplicationWindow) -> Self
  {
    let shell = super::widgets::WindowShell::new(parent, crate::tr!("Add game").as_str(), 700, 620); let window = shell.window.clone();
    let stack = gtk::Stack::new(); stack.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
    let previous = Rc::new(RefCell::new(String::from("choices")));
    let choices = adw::PreferencesPage::new();
    let choice_group = super::widgets::group(crate::tr!("Add Method").as_str(), crate::tr!("Select a method to continue").as_str()); choices.add(&choice_group);
    let page = adw::PreferencesPage::new(); let scripts_page = adw::PreferencesPage::new(); let tools_page = adw::PreferencesPage::new();
    stack.add_named(&choices, Some("choices")); stack.add_named(&page, Some("wine")); stack.add_named(&scripts_page, Some("script")); stack.add_named(&tools_page, Some("tools"));
    let back = gtk::Button::builder().icon_name("go-previous-symbolic").tooltip_text(crate::tr!("Back to add methods").as_str()).build(); shell.header.pack_start(&back);
    let navigation = stack.clone(); let history = previous.clone(); back.connect_clicked(move |_| {
      let page = if navigation.visible_child_name().as_deref() == Some("tools") { history.borrow().clone() } else { "choices".into() }; navigation.set_visible_child_name(&page);
    });
    let title = adw::WindowTitle::new(crate::tr!("Add game").as_str(), ""); shell.header.set_title_widget(Some(&title));
    let back_button = back.clone(); stack.connect_visible_child_name_notify(move |stack| {
      let page = stack.visible_child_name(); back_button.set_visible(page.as_deref() != Some("choices"));
      title.set_title(&match page.as_deref() { Some("wine") => crate::tr!("Install a Wine Game"), Some("script") => crate::tr!("Use an Installation Script"), Some("tools") => crate::tr!("Compatibility tools"), _ => crate::tr!("Add game") });
    }); back.set_visible(false);
    window.connect_map({ let stack = stack.clone(); move |_| stack.set_visible_child_name("choices") });
    let local = gtk::Button::from_icon_name("go-next-symbolic"); let import = gtk::Button::from_icon_name("go-next-symbolic");
    for (title, subtitle, button) in [(crate::tr!("Add a Local Game").as_str(), crate::tr!("Configure an installed native or Wine game").as_str(), &local), (crate::tr!("Import a Game Library").as_str(), crate::tr!("Read local Lutris or Steam games").as_str(), &import)] {
      button.add_css_class("flat"); button.set_valign(gtk::Align::Center);
      let row = adw::ActionRow::builder().title(title).subtitle(subtitle).activatable_widget(button).build(); row.add_suffix(button); choice_group.add(&row);
    }
    let console = gtk::Button::from_icon_name("go-next-symbolic");
    choice_group.add(&super::widgets::action(&crate::tr!("Add a console game"), &crate::tr!("Select an emulator and a game ROM or image"), &console));
    for (id, label) in [("wine", crate::tr!("Install a Wine Game").as_str()), ("script", crate::tr!("Use an Installation Script").as_str())]
    {
      let next = gtk::Button::builder().icon_name("go-next-symbolic").valign(gtk::Align::Center).build();
      next.add_css_class("flat");
      let row = adw::ActionRow::builder().title(label).activatable_widget(&next).build(); row.add_suffix(&next); choice_group.add(&row);
      let navigation = stack.clone(); next.connect_clicked(move |_| navigation.set_visible_child_name(id));
    }
    let installer = super::widgets::group(crate::tr!("Install from a Windows Installer").as_str(), crate::tr!("Run an .exe or .msi in a separate data directory and Wine prefix. Select the game executable after installation.").as_str());
    let name = super::entry(crate::tr!("Game name").as_str()); let setup = super::entry(crate::tr!("Windows installer path").as_str()); let wine = super::entry(crate::tr!("Wine executable path or command").as_str()); wine.set_text("wine");
    installer.add(&super::field(crate::tr!("Name").as_str(), &name)); installer.add(&super::field(crate::tr!("Installer").as_str(), &super::path_input(&window, &setup, false)));
    let install = gtk::Button::with_label(crate::tr!("Start Installation").as_str()); install.add_css_class("suggested-action"); installer.add(&super::widgets::action(crate::tr!("Run installer").as_str(), crate::tr!("Install with the selected compatibility tool").as_str(), &install));
    let error = gtk::Label::new(None); error.add_css_class("error"); error.set_wrap(true); error.set_visible(false); installer.add(&error); page.add(&installer);
    let compatibility_button = gtk::Button::with_label(crate::tr!("Choose Compatibility Tool").as_str()); installer.add(&super::widgets::action(crate::tr!("Compatibility tools").as_str(), crate::tr!("Select Wine or Proton/UMU").as_str(), &compatibility_button));
    let navigation = stack.clone(); let history = previous.clone(); compatibility_button.connect_clicked(move |_| { *history.borrow_mut() = "wine".into(); navigation.set_visible_child_name("tools"); });
    let tools = super::wine_options::WineControls::new(&window, &wine);
    while let Some(section) = tools.widget.first_child() { tools.widget.remove(&section); if let Ok(group) = section.downcast::<adw::PreferencesGroup>() { tools_page.add(&group); } }
    let scripts = super::widgets::group(crate::tr!("Lutris Script Installation").as_str(), crate::tr!("Supports JSON / YAML. Resources, files and prefixes are stored in Rubbris-managed directories. Unsupported instructions are rejected.").as_str());
    let script = super::entry(crate::tr!("Lutris JSON or YAML file").as_str()); scripts.add(&super::field(crate::tr!("Installation script").as_str(), &super::path_input(&window, &script, false)));
    let script_install = gtk::Button::with_label(crate::tr!("Install Using Script").as_str()); scripts.add(&super::widgets::action(crate::tr!("Run installation script").as_str(), crate::tr!("Run the selected JSON or YAML script").as_str(), &script_install)); scripts_page.add(&scripts);
    let compatibility = gtk::Button::with_label(crate::tr!("Choose the Script Compatibility Tool").as_str()); let navigation = stack.clone(); let history = previous.clone(); compatibility.connect_clicked(move |_| { *history.borrow_mut() = "script".into(); navigation.set_visible_child_name("tools"); }); scripts.add(&super::widgets::action(crate::tr!("Compatibility tools").as_str(), crate::tr!("Used for Wine installation tasks in the script").as_str(), &compatibility));
    script_install.add_css_class("suggested-action");
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0); content.append(&stack); stack.set_vexpand(true);
    installer.remove(&error); super::margins(&error, 12); content.append(&error);
    shell.content(&content); Self { tools, script_install, script, window, local, console, import, install, name, setup, wine, error }
  }
  pub fn settings(&self) -> Option<crate::types::GameSettings>
  {
    match self.tools.read() {
      Ok(options) => Some(crate::types::GameSettings { runner: "wine".into(), wine: self.wine.text().into(), wine_options: options, arch: "auto".into(), source: "rubbris".into(), ..Default::default() }),
      Err(error) => { self.error.set_text(&error); self.error.set_visible(true); None }
    }
  }
  pub fn script_path(&self) -> String { self.script.text().into() }
  pub fn request(&self) -> Option<(String, String, crate::types::GameSettings)>
  {
    let name = self.name.text().trim().to_string(); let setup = self.setup.text().to_string();
    let settings = self.settings()?;
    if name.is_empty() || setup.is_empty() || (settings.wine_options.mode != "umu" && settings.wine.is_empty()) { self.error.set_text(crate::tr!("Enter the game name, installer and Wine executable").as_str()); self.error.set_visible(true); None }
    else { self.error.set_visible(false); Some((name, setup, settings)) }
  }
}
