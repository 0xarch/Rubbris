use adw::prelude::*;
use crate::types::GameSettings;

#[derive(Clone)]
pub struct Appearance
{
  pub window: gtk::Window,
  pub save: gtk::Button,
  icon: gtk::Entry,
  banner: gtk::Entry,
  full: gtk::CheckButton,
  error: gtk::Label,
}

impl Appearance
{
  pub fn new(parent: &gtk::ApplicationWindow) -> Self
  {
    let shell = super::widgets::WindowShell::new(parent, "游戏外观", 640, 460);
    let window = shell.window.clone();
    let page = adw::PreferencesPage::new();
    let images = super::widgets::group("图片", "");
    let icon = super::entry("选择游戏图标"); let banner = super::entry("选择 Banner 图片");
    images.add(&super::field("游戏图标", &super::path_input(&window, &icon, false)));
    images.add(&super::field("Banner", &super::path_input(&window, &banner, false))); page.add(&images);
    let cards = super::widgets::group("游戏卡片", "全图标模式将图标铺满卡片，并在前景显示名称。");
    let full = gtk::CheckButton::new(); cards.add(&super::widgets::toggle("全图标模式", &full)); page.add(&cards);
    let error = gtk::Label::new(None); error.set_wrap(true); error.add_css_class("error"); error.set_visible(false); cards.add(&error);
    let cancel = gtk::Button::with_label("取消"); let save = gtk::Button::with_label("保存"); save.add_css_class("suggested-action");
    shell.header.set_show_start_title_buttons(false); shell.header.set_show_end_title_buttons(false);
    shell.header.pack_start(&cancel); shell.header.pack_end(&save); shell.content(&page);
    let closing = window.downgrade(); cancel.connect_clicked(move |_| { if let Some(window) = closing.upgrade() { window.close(); } });
    Self { window, save, icon, banner, full, error }
  }

  pub fn load(&self, settings: &GameSettings)
  {
    self.icon.set_text(&settings.icon_path); self.banner.set_text(&settings.banner_path);
    self.full.set_active(settings.full_icon_card); self.error.set_visible(false);
  }

  pub fn apply(&self, settings: &mut GameSettings) -> bool
  {
    let path = |entry: &gtk::Entry| -> Result<String, String> {
      if entry.text().trim().is_empty() { Ok(String::new()) }
      else { crate::util::expand_home(&entry.text()).map(|p| p.to_string_lossy().into_owned()) }
    };
    match (path(&self.icon), path(&self.banner))
    {
      (Ok(icon), Ok(banner)) => { settings.icon_path = icon; settings.banner_path = banner; settings.full_icon_card = self.full.is_active(); true }
      (Err(error), _) | (_, Err(error)) => { self.error.set_text(&error); self.error.set_visible(true); false }
    }
  }
}
