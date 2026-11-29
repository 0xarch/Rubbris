use adw::prelude::*;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
pub struct AddGame
{
  pub window: gtk::Window,
  pub local: gtk::Button,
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
    let shell = super::widgets::WindowShell::new(parent, "添加游戏", 700, 620); let window = shell.window.clone();
    let stack = gtk::Stack::new(); stack.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
    let previous = Rc::new(RefCell::new(String::from("choices")));
    let choices = adw::PreferencesPage::new();
    let choice_group = super::widgets::group("添加方式", "选择一种方式继续"); choices.add(&choice_group);
    let page = adw::PreferencesPage::new(); let scripts_page = adw::PreferencesPage::new(); let tools_page = adw::PreferencesPage::new();
    stack.add_named(&choices, Some("choices")); stack.add_named(&page, Some("wine")); stack.add_named(&scripts_page, Some("script")); stack.add_named(&tools_page, Some("tools"));
    let back = gtk::Button::builder().icon_name("go-previous-symbolic").tooltip_text("返回添加方式").build(); shell.header.pack_start(&back);
    let navigation = stack.clone(); let history = previous.clone(); back.connect_clicked(move |_| {
      let page = if navigation.visible_child_name().as_deref() == Some("tools") { history.borrow().clone() } else { "choices".into() }; navigation.set_visible_child_name(&page);
    });
    let title = adw::WindowTitle::new("添加游戏", ""); shell.header.set_title_widget(Some(&title));
    let back_button = back.clone(); stack.connect_visible_child_name_notify(move |stack| {
      let page = stack.visible_child_name(); back_button.set_visible(page.as_deref() != Some("choices"));
      title.set_title(match page.as_deref() { Some("wine") => "安装 Wine 游戏", Some("script") => "使用安装脚本", Some("tools") => "兼容工具", _ => "添加游戏" });
    }); back.set_visible(false);
    window.connect_map({ let stack = stack.clone(); move |_| stack.set_visible_child_name("choices") });
    let local = gtk::Button::from_icon_name("go-next-symbolic"); let import = gtk::Button::from_icon_name("go-next-symbolic");
    for (title, subtitle, button) in [("添加本地游戏", "配置已安装的原生或 Wine 游戏", &local), ("导入游戏库", "读取本机 Lutris 或 Steam 游戏", &import)] {
      button.add_css_class("flat"); button.set_valign(gtk::Align::Center);
      let row = adw::ActionRow::builder().title(title).subtitle(subtitle).activatable_widget(button).build(); row.add_suffix(button); choice_group.add(&row);
    }
    for (id, label) in [("wine", "安装 Wine 游戏"), ("script", "使用安装脚本")]
    {
      let next = gtk::Button::builder().icon_name("go-next-symbolic").valign(gtk::Align::Center).build();
      next.add_css_class("flat");
      let row = adw::ActionRow::builder().title(label).activatable_widget(&next).build(); row.add_suffix(&next); choice_group.add(&row);
      let navigation = stack.clone(); next.connect_clicked(move |_| navigation.set_visible_child_name(id));
    }
    let installer = super::widgets::group("从 Windows 安装程序安装", "在独立数据目录与 Wine prefix 中运行 .exe 或 .msi。安装结束后选择实际游戏程序。");
    let name = super::entry("游戏名称"); let setup = super::entry("Windows 安装程序路径"); let wine = super::entry("Wine 程序路径或命令名"); wine.set_text("wine");
    installer.add(&super::field("名称", &name)); installer.add(&super::field("安装程序", &super::path_input(&window, &setup, false))); 
    let install = gtk::Button::with_label("开始安装"); install.add_css_class("suggested-action"); installer.add(&super::widgets::action("运行安装程序", "使用所选兼容工具安装", &install));
    let error = gtk::Label::new(None); error.add_css_class("error"); error.set_wrap(true); error.set_visible(false); installer.add(&error); page.add(&installer);
    let compatibility_button = gtk::Button::with_label("选择兼容工具"); installer.add(&super::widgets::action("兼容工具", "选择 Wine 或 Proton/UMU", &compatibility_button));
    let navigation = stack.clone(); let history = previous.clone(); compatibility_button.connect_clicked(move |_| { *history.borrow_mut() = "wine".into(); navigation.set_visible_child_name("tools"); });
    let tools = super::wine_options::WineControls::new(&window, &wine);
    while let Some(section) = tools.widget.first_child() { tools.widget.remove(&section); if let Ok(group) = section.downcast::<adw::PreferencesGroup>() { tools_page.add(&group); } }
    let scripts = super::widgets::group("Lutris 脚本安装", "支持 JSON / YAML；资源、文件与 prefix 存放在 Rubbris 托管目录。未支持指令将拒绝执行。");
    let script = super::entry("Lutris JSON 或 YAML 文件"); scripts.add(&super::field("安装脚本", &super::path_input(&window, &script, false)));
    let script_install = gtk::Button::with_label("使用脚本安装"); scripts.add(&super::widgets::action("运行安装脚本", "执行所选 JSON 或 YAML 脚本", &script_install)); scripts_page.add(&scripts);
    let compatibility = gtk::Button::with_label("选择脚本使用的兼容工具"); let navigation = stack.clone(); let history = previous.clone(); compatibility.connect_clicked(move |_| { *history.borrow_mut() = "script".into(); navigation.set_visible_child_name("tools"); }); scripts.add(&super::widgets::action("兼容工具", "用于脚本中的 Wine 安装任务", &compatibility));
    script_install.add_css_class("suggested-action");
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0); content.append(&stack); stack.set_vexpand(true);
    installer.remove(&error); super::margins(&error, 12); content.append(&error);
    shell.content(&content); Self { tools, script_install, script, window, local, import, install, name, setup, wine, error }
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
    let name = self.name.text().trim().to_string(); let setup = self.setup.text().to_string(); let wine = self.wine.text().to_string();
    if name.is_empty() || setup.is_empty() || wine.is_empty() { self.error.set_text("请填写游戏名称、安装程序和 Wine"); self.error.set_visible(true); None }
    else { self.error.set_visible(false); self.settings().map(|settings| (name, setup, settings)) }
  }
}
