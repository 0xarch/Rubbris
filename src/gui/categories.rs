use std::{cell::RefCell, rc::Rc};
use adw::prelude::*;

#[derive(Clone)]
pub struct Picker
{
  pub button: gtk::MenuButton,
  list: gtk::ListBox,
  checks: Rc<RefCell<Vec<(String, gtk::CheckButton)>>>,
}
impl Picker
{
  pub fn new() -> Self
  {
    let button = gtk::MenuButton::builder().label(crate::tr!("Select categories")).build();
    let list = gtk::ListBox::new(); list.set_selection_mode(gtk::SelectionMode::None); list.add_css_class("boxed-list");
    let popover = gtk::Popover::new(); popover.set_child(Some(&gtk::ScrolledWindow::builder().child(&list).max_content_height(360).propagate_natural_height(true).min_content_width(240).build())); button.set_popover(Some(&popover));
    Self { button, list, checks: Rc::new(RefCell::new(Vec::new())) }
  }
  pub fn load(&self, names: &[String], selected: &[String])
  {
    while let Some(child) = self.list.first_child() { self.list.remove(&child); }
    self.checks.borrow_mut().clear();
    for name in names.iter().chain(selected.iter()).collect::<std::collections::BTreeSet<_>>()
    {
      let check = gtk::CheckButton::new(); check.set_active(selected.contains(name));
      let row = adw::ActionRow::builder().title(name).activatable_widget(&check).build(); row.add_suffix(&check); self.list.append(&row);
      self.checks.borrow_mut().push((name.clone(), check));
    }
  }
  pub fn selected(&self) -> Vec<String> { self.checks.borrow().iter().filter(|(_,c)| c.is_active()).map(|(n,_)| n.clone()).collect() }
}

type Change = Rc<dyn Fn(&str, &str)>;
// Operations: add(old=""), rename, delete(new="").
fn management_row(group: &adw::PreferencesGroup, name: &str, change: &Change)
{
  let row = adw::ActionRow::new();
  let label = gtk::Label::builder().label(name).xalign(0.0).hexpand(true).build();
  let entry = gtk::Entry::builder().text(name).hexpand(true).build();
  let text = gtk::Stack::new(); text.set_hexpand(true); text.add_named(&label, Some("label")); text.add_named(&entry, Some("entry")); text.set_visible_child_name("label"); row.add_prefix(&text);
  let rename = gtk::Button::builder().icon_name("document-edit-symbolic").tooltip_text(crate::tr!("Rename category")).valign(gtk::Align::Center).focus_on_click(false).build(); rename.add_css_class("flat");
  let delete = gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text(crate::tr!("Delete category")).valign(gtk::Align::Center).build(); delete.add_css_class("flat");
  row.add_suffix(&rename); row.add_suffix(&delete); group.add(&row);
  let old = Rc::new(RefCell::new(name.to_owned()));
  let editing = Rc::new(std::cell::Cell::new(false));
  let reset: Rc<dyn Fn()> = {
    let (text, entry, rename, old, editing) = (text.clone(), entry.clone(), rename.clone(), old.clone(), editing.clone());
    Rc::new(move || { editing.set(false); entry.set_text(&old.borrow()); text.set_visible_child_name("label"); rename.set_icon_name("document-edit-symbolic"); rename.set_tooltip_text(Some(&crate::tr!("Rename category"))); rename.remove_css_class("suggested-action"); })
  };
  let confirm: Rc<dyn Fn()> = {
    let (entry, label, old, change, reset) = (entry.clone(), label.clone(), old.clone(), change.clone(), reset.clone());
    Rc::new(move || { let new = entry.text().trim().to_string(); if !new.is_empty() { let previous = old.borrow().clone(); change(&previous, &new); *old.borrow_mut() = new.clone(); label.set_text(&new); } reset(); })
  };
  {
    let (text, entry, editing, confirm) = (text.clone(), entry.clone(), editing.clone(), confirm.clone());
    rename.connect_clicked(move |button| {
      if editing.get() { confirm(); } else { editing.set(true); text.set_visible_child_name("entry"); button.set_icon_name("object-select-symbolic"); button.set_tooltip_text(Some(&crate::tr!("Confirm rename"))); entry.grab_focus(); entry.select_region(0, -1); }
    });
  }
  let commit = confirm.clone(); entry.connect_activate(move |_| commit());
  let keys = gtk::EventControllerKey::new(); let cancel = reset.clone();
  keys.connect_key_pressed(move |_, key, _, _| { if key == gtk::gdk::Key::Escape { cancel(); gtk::glib::Propagation::Stop } else { gtk::glib::Propagation::Proceed } }); entry.add_controller(keys);
  let focus = gtk::EventControllerFocus::new(); let cancel = reset.clone(); focus.connect_leave(move |_| cancel()); entry.add_controller(focus);
  let callback = change.clone(); let weak = row.downgrade(); delete.connect_clicked(move |_| { callback(&old.borrow(), ""); if let Some(row) = weak.upgrade() { row.set_visible(false); } });
}

pub fn manager(parent: &gtk::ApplicationWindow, names: &[String], change: Change)
{
  let shell = super::widgets::WindowShell::new(parent, &crate::tr!("Manage categories"), 560, 520);
  let page = adw::PreferencesPage::new(); let group = super::widgets::group(&crate::tr!("Categories"), ""); page.add(&group);
  for name in names { management_row(&group, name, &change); }
  let new = gtk::Entry::builder().placeholder_text(crate::tr!("New category name")).hexpand(true).build();
  let row = adw::ActionRow::new(); row.add_prefix(&new);
  let add = gtk::Button::builder().icon_name("list-add-symbolic").tooltip_text(crate::tr!("Add category")).valign(gtk::Align::Center).build(); row.add_suffix(&add); group.add(&row);
  let known = Rc::new(RefCell::new(names.to_vec()));
  add.connect_clicked(move |_| {
    let name = new.text().trim().to_string();
    if !name.is_empty() && !known.borrow().iter().any(|old| old.to_lowercase() == name.to_lowercase()) {
      change("", &name); known.borrow_mut().push(name.clone()); group.remove(&row); management_row(&group, &name, &change); group.add(&row); new.set_text("");
    }
  });
  shell.content(&page); shell.window.present();
}

pub fn assign(parent: &gtk::ApplicationWindow, names: &[String], selected: &[String], apply: Rc<dyn Fn(Vec<String>)>, add: Rc<dyn Fn(String)>)
{
  let shell = super::widgets::WindowShell::new(parent, &crate::tr!("Add to categories"), 520, 500);
  let page = adw::PreferencesPage::new(); let group = super::widgets::group(&crate::tr!("Categories"), &crate::tr!("Select one or more categories")); page.add(&group);
  let checks = Rc::new(RefCell::new(Vec::<(String, gtk::CheckButton)>::new()));
  for name in names
  {
    let check = gtk::CheckButton::new(); check.set_active(selected.contains(name));
    let row = adw::ActionRow::builder().title(name).activatable_widget(&check).build(); row.add_suffix(&check); group.add(&row); checks.borrow_mut().push((name.clone(),check.clone()));
    let values = checks.clone(); let callback = apply.clone(); check.connect_toggled(move |_| callback(values.borrow().iter().filter(|(_,c)| c.is_active()).map(|(n,_)| n.clone()).collect()));
  }
  let new = gtk::Entry::builder().placeholder_text(crate::tr!("New category name")).hexpand(true).build(); let row = adw::ActionRow::new(); row.add_prefix(&new);
  let create = gtk::Button::builder().icon_name("list-add-symbolic").tooltip_text(crate::tr!("Add new category")).valign(gtk::Align::Center).build(); row.add_suffix(&create); group.add(&row);
  let group_copy = group.clone(); create.connect_clicked(move |_| {
    let name = new.text().trim().to_string(); if name.is_empty() || checks.borrow().iter().any(|(n,_)| n.to_lowercase()==name.to_lowercase()) { return; }
    add(name.clone()); let check = gtk::CheckButton::new(); check.set_active(true);
    let item = adw::ActionRow::builder().title(&name).activatable_widget(&check).build(); item.add_suffix(&check); group_copy.remove(&row); group_copy.add(&item); group_copy.add(&row);
    checks.borrow_mut().push((name, check.clone()));
    apply(checks.borrow().iter().filter(|(_,c)| c.is_active()).map(|(n,_)| n.clone()).collect());
    let values = checks.clone(); let callback = apply.clone(); check.connect_toggled(move |_| callback(values.borrow().iter().filter(|(_,c)| c.is_active()).map(|(n,_)| n.clone()).collect())); new.set_text("");
  });
  shell.content(&page); shell.window.present();
}
