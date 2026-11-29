use adw::prelude::*;

pub struct WindowShell
{
  pub window: gtk::Window,
  pub header: adw::HeaderBar,
  pub toolbar: adw::ToolbarView,
}

impl WindowShell
{
  pub fn new(parent: &gtk::ApplicationWindow, title: &str, width: i32, height: i32) -> Self
  {
    let window = adw::Window::builder().title(title).transient_for(parent).destroy_with_parent(true).hide_on_close(true)
      .modal(true).default_width(width).default_height(height).build();
    window.set_application(parent.application().as_ref());
    window.set_icon_name(parent.icon_name().as_deref());
    let header = adw::HeaderBar::new();
    let toolbar = adw::ToolbarView::new(); toolbar.add_top_bar(&header); window.set_content(Some(&toolbar));
    window.add_css_class("rubbris-dialog");
    let escape = gtk::EventControllerKey::new();
    let weak = window.downgrade();
    escape.connect_key_pressed(move |_, key, _, _| {
      if key == gtk::gdk::Key::Escape
      { if let Some(window) = weak.upgrade() { window.close(); } gtk::glib::Propagation::Stop }
      else { gtk::glib::Propagation::Proceed }
    });
    window.add_controller(escape);
    Self { window: window.upcast(), header, toolbar }
  }

  pub fn content(&self, widget: &impl IsA<gtk::Widget>) { self.toolbar.set_content(Some(widget)); }
}

pub fn group(title: &str, description: &str) -> adw::PreferencesGroup
{
  adw::PreferencesGroup::builder().title(title).description(description).build()
}

pub fn toggle(label: &str, control: &gtk::CheckButton) -> adw::ActionRow
{
  // Retain the CheckButton as the state source used by the application.
  control.set_label(None); control.set_tooltip_text(Some(label)); control.set_valign(gtk::Align::Center);
  let row = adw::ActionRow::builder().title(label).activatable_widget(control).build();
  row.add_suffix(control); row
}

pub fn text_group(title: &str, description: &str, text: &gtk::TextView) -> adw::PreferencesGroup
{
  let group = group(title, description);
  let scroll = gtk::ScrolledWindow::builder().child(text).min_content_height(180).vexpand(true).hscrollbar_policy(gtk::PolicyType::Automatic).build();
  scroll.add_css_class("card");
  text.set_top_margin(12); text.set_bottom_margin(12); text.set_left_margin(12); text.set_right_margin(12);
  group.add(&scroll); group
}

// Keep command callbacks on their existing buttons, while exposing native menu rows.
pub fn command_menu(commands: &[(&str, &gtk::Button)]) -> gtk::PopoverMenu
{
  let model = gtk::gio::Menu::new();
  let actions = gtk::gio::SimpleActionGroup::new();
  for (index, (label, button)) in commands.iter().enumerate()
  {
    let name = format!("command{index}");
    let action = gtk::gio::SimpleAction::new(&name, None);
    action.set_enabled(button.is_sensitive() && button.is_visible());
    let command = (*button).clone(); action.connect_activate(move |_, _| command.emit_clicked());
    let enabled = action.clone(); button.connect_sensitive_notify(move |button| enabled.set_enabled(button.is_sensitive() && button.is_visible()));
    let enabled = action.clone(); button.connect_visible_notify(move |button| enabled.set_enabled(button.is_sensitive() && button.is_visible()));
    actions.add_action(&action);
    let item = gtk::gio::MenuItem::new(Some(label), Some(&format!("commands.{name}")));
    model.append_item(&item);
  }
  let popover = gtk::PopoverMenu::from_model(Some(&model));
  popover.insert_action_group("commands", Some(&actions)); popover
}

pub fn action(title: &str, subtitle: &str, button: &gtk::Button) -> adw::ActionRow
{
  button.set_valign(gtk::Align::Center);
  let row = adw::ActionRow::builder().title(title).subtitle(subtitle).activatable_widget(button).build();
  row.add_suffix(button); row
}
