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
    escape.connect_key_pressed(move |_, key, _, modifiers| {
      if key == gtk::gdk::Key::Escape || (key == gtk::gdk::Key::w && modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK))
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

pub fn button_group(button: &gtk::Button) -> adw::PreferencesGroup
{
  let group = adw::PreferencesGroup::new();
  group.add(button);
  group
}

pub fn check(label: &str, control: &gtk::CheckButton) -> adw::ActionRow
{
  accessible_label(control,label);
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
  let mut used=std::collections::BTreeSet::new();
  for (index, (label, button)) in commands.iter().enumerate()
  {
    let name = format!("command{index}");
    let action = gtk::gio::SimpleAction::new(&name, None);
    action.set_enabled(button.is_sensitive() && button.is_visible());
    let command = (*button).clone(); action.connect_activate(move |_, _| command.emit_clicked());
    let enabled = action.clone(); button.connect_sensitive_notify(move |button| enabled.set_enabled(button.is_sensitive() && button.is_visible()));
    let enabled = action.clone(); button.connect_visible_notify(move |button| enabled.set_enabled(button.is_sensitive() && button.is_visible()));
    actions.add_action(&action);
    let item = gtk::gio::MenuItem::new(Some(&mnemonic(label,&mut used)), Some(&format!("commands.{name}")));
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

pub fn toggle(label:&str,control:&gtk::Switch)->adw::SwitchRow
{
  let row=adw::SwitchRow::builder().title(label).build();row.set_use_markup(false);
  control.bind_property("active",&row,"active").sync_create().build();
  let backing=control.clone();row.connect_active_notify(move |row| {if backing.is_active()!=row.is_active(){backing.set_active(row.is_active());}});
  control.bind_property("sensitive",&row,"sensitive").sync_create().build();
  row
}

/// Use the same pages at both widths; only their navigation changes position.
pub fn view_switcher(shell:&WindowShell,pages:&adw::ViewStack,title:&str)->(gtk::Stack,adw::ViewSwitcherBar)
{
  let switcher=adw::ViewSwitcher::builder().stack(pages).policy(adw::ViewSwitcherPolicy::Wide).build();
  let titles=gtk::Stack::new();titles.add_named(&switcher,Some("switcher"));
  titles.add_named(&adw::WindowTitle::new(title,""),Some("title"));
  shell.header.set_title_widget(Some(&titles));
  let bottom=adw::ViewSwitcherBar::builder().stack(pages).reveal(false).build();shell.toolbar.add_bottom_bar(&bottom);
  if let Ok(window)=shell.window.clone().downcast::<adw::Window>() {
    let breakpoint=adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 650px").expect("switcher breakpoint"));
    breakpoint.add_setter(&titles,"visible-child-name",Some(&"title".to_value()));
    breakpoint.add_setter(&bottom,"reveal",Some(&true.to_value()));window.add_breakpoint(breakpoint);
  }
  (titles,bottom)
}

/// Backing combos retain stable IDs; the visible control follows HIG semantics.
pub fn choice_row(title:&str,combo:&gtk::ComboBoxText)->adw::PreferencesRow
{
  let mut options=vec![];
  if let Some(model)=combo.model() && let Some(mut iter)=model.iter_first() {
    loop {
      let text=model.get_value(&iter,0).get::<String>().unwrap_or_default();
      let id=model.get_value(&iter,1).get::<String>().unwrap_or_else(|_|text.clone());options.push((id,text));
      if !model.iter_next(&mut iter) {break;}
    }
  }
  if options.len()==2 {
    let row=adw::ActionRow::builder().title(title).build();row.set_use_markup(false);
    if let Some(group)=super::toggle_group::native(title,combo,&options) {
      row.add_suffix(&group);combo.bind_property("sensitive",&row,"sensitive").sync_create().build();return row.upcast();
    }
    let controls=gtk::Box::new(gtk::Orientation::Horizontal,0);controls.set_valign(gtk::Align::Center);controls.add_css_class("rubbris-toggle-group");
    let mut first:Option<gtk::ToggleButton>=None;
    for (id,text) in options {
      let button=gtk::ToggleButton::with_label(&text);button.set_group(first.as_ref());
      if let Some(label)=button.child().and_downcast::<gtk::Label>() {label.set_wrap(true);label.set_max_width_chars(18);label.set_justify(gtk::Justification::Center);}
      button.set_active(combo.active_id().as_deref()==Some(&id));
      let (backing,id_changed)=(combo.clone(),id.clone());button.connect_toggled(move |button| {if button.is_active() && backing.active_id().as_deref()!=Some(id_changed.as_str()) {backing.set_active_id(Some(&id_changed));}});
      let weak=button.downgrade();combo.connect_changed(move |combo| {if let Some(button)=weak.upgrade() {button.set_active(combo.active_id().as_deref()==Some(&id));}});
      if first.is_none() {first=Some(button.clone());}controls.append(&button);
    }
    row.add_suffix(&controls);combo.bind_property("sensitive",&row,"sensitive").sync_create().build();row.upcast()
  } else {
    let names=options.iter().map(|(_,text)|text.as_str()).collect::<Vec<_>>();
    let row=adw::ComboRow::builder().title(title).model(&gtk::StringList::new(&names)).enable_search(options.len()>10).build();
    row.set_use_markup(false);row.set_selected(combo.active().unwrap_or(gtk::INVALID_LIST_POSITION));
    let backing=combo.clone();row.connect_selected_notify(move |row| {let selected=row.selected();backing.set_active((selected!=gtk::INVALID_LIST_POSITION).then_some(selected));});
    let weak=row.downgrade();combo.connect_changed(move |combo| {if let Some(row)=weak.upgrade() {let selected=combo.active().unwrap_or(gtk::INVALID_LIST_POSITION);if row.selected()!=selected {row.set_selected(selected);}}});
    combo.bind_property("sensitive",&row,"sensitive").sync_create().build();row.upcast()
  }
}

pub fn entry_row(title:&str,entry:&gtk::Entry)->adw::EntryRow
{
  let row=adw::EntryRow::builder().title(title).build();row.set_use_markup(false);
  entry.bind_property("text",&row,"text").sync_create().build();
  let backing=entry.clone();row.connect_changed(move |row| {if backing.text()!=row.text(){backing.set_text(&row.text());}});
  entry.bind_property("editable",&row,"editable").sync_create().build();
  entry.bind_property("sensitive",&row,"sensitive").sync_create().build();
  accessible_label(&row,title);row
}

// GTK exposes this API since 4.0; gtk-rs' typed convenience wrapper requires 4.10.
// Keep the application's GTK 4.8 baseline while supplying accessible names.
unsafe extern "C" {fn gtk_accessible_update_property_value(widget:*mut gtk::ffi::GtkWidget,count:libc::c_int,properties:*mut gtk::ffi::GtkAccessibleProperty,values:*const gtk::glib::gobject_ffi::GValue);}

pub fn accessible_label(widget:&impl IsA<gtk::Widget>,label:&str)
{
  use gtk::glib::translate::*;
  let value=label.to_value();let mut property=gtk::ffi::GTK_ACCESSIBLE_PROPERTY_LABEL;
  unsafe {gtk_accessible_update_property_value(widget.as_ref().to_glib_none().0,1,&mut property,value.to_glib_none().0);}
}

struct ReturnRoute
{
  child:gtk::glib::WeakRef<gtk::Window>,
  signal:gtk::glib::SignalHandlerId,
  header:Option<gtk::glib::WeakRef<adw::HeaderBar>>,
  button:gtk::glib::WeakRef<gtk::Button>,
}
thread_local! {static RETURNS:std::cell::RefCell<std::collections::HashMap<usize,ReturnRoute>>=std::cell::RefCell::new(std::collections::HashMap::new());}

fn clear_return(child:&gtk::Window)
{
  let route=RETURNS.with(|routes|routes.borrow_mut().remove(&(child.as_ptr() as usize)));
  if let Some(route)=route {
    if route.child.upgrade().as_ref()==Some(child) {child.disconnect(route.signal);}
    if let (Some(header),Some(button))=(route.header.and_then(|header|header.upgrade()),route.button.upgrade()) {header.remove(&button);}
  }
}

/// Related tools replace their caller visually and return to it on close.
/// The route is replaced on re-entry, including after a tray hide/restore.
pub fn open_related(child:&gtk::Window,source:&gtk::Window)
{
  if child==source || child.is_visible() {child.present();return;}
  clear_return(child);
  let primary=source.transient_for().unwrap_or_else(||source.clone());
  child.set_transient_for(Some(&primary));source.set_visible(false);
  fn header(widget:&gtk::Widget)->Option<adw::HeaderBar>
  {
    if let Ok(header)=widget.clone().downcast::<adw::HeaderBar>() {return Some(header);}
    let mut next=widget.first_child();while let Some(child)=next {if let Some(header)=header(&child) {return Some(header);}next=child.next_sibling();}None
  }
  let bar=header(child.upcast_ref());let back=gtk::Button::builder().icon_name("go-previous-symbolic").tooltip_text(crate::tr!("Back")).build();
  let window=child.downgrade();back.connect_clicked(move |_| {if let Some(window)=window.upgrade(){window.close();}});
  if let Some(bar)=&bar {bar.pack_start(&back);}
  let (source,primary)=(source.downgrade(),primary.downgrade());
  let signal=child.connect_close_request(move |child| {
    clear_return(child);
    if primary.upgrade().is_some_and(|window|window.is_visible()) && let Some(source)=source.upgrade() {source.present();}
    gtk::glib::Propagation::Proceed
  });
  let key=child.as_ptr() as usize;
  RETURNS.with(|routes| {routes.borrow_mut().insert(key,ReturnRoute {child:child.downgrade(),signal,header:bar.map(|bar|bar.downgrade()),button:back.downgrade()});});
  child.add_weak_ref_notify_local(move || {RETURNS.with(|routes|{routes.borrow_mut().remove(&key);});});
  child.present();
}

pub fn mnemonic(label:&str,used:&mut std::collections::BTreeSet<char>)->String
{
  let chosen=label.chars().find(|ch|ch.is_ascii_alphabetic() && !used.contains(&ch.to_ascii_lowercase()));
  let letter=chosen.or_else(||('a'..='z').find(|ch|!used.contains(ch)));
  let Some(letter)=letter else {return label.replace('_',"__");};used.insert(letter.to_ascii_lowercase());
  if chosen.is_some() {let mut marked=false;let mut result=String::new();for ch in label.chars() {if !marked && ch==letter {result.push('_');marked=true;}
if ch=='_' {result.push('_');}result.push(ch);}result}
  else {format!("{label} (_{})",letter.to_ascii_uppercase())}
}

pub fn combo_row(title:&str,combo:&gtk::ComboBoxText)->adw::ComboRow
{
  let row=adw::ComboRow::builder().title(title).enable_search(true).build();row.set_use_markup(false);
  let changing=std::rc::Rc::new(std::cell::Cell::new(false));
  let sync:std::rc::Rc<dyn Fn()>= {
    let (row,combo,changing)=(row.downgrade(),combo.downgrade(),changing.clone());
    std::rc::Rc::new(move || {
      let (Some(row),Some(combo))=(row.upgrade(),combo.upgrade()) else {return;};
      changing.set(true);let mut names=vec![];
      if let Some(model)=combo.model() && let Some(mut iter)=model.iter_first() {loop {names.push(model.get_value(&iter,0).get::<String>().unwrap_or_default());if !model.iter_next(&mut iter) {break;}}}
      row.set_model(Some(&gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>())));row.set_selected(combo.active().unwrap_or(gtk::INVALID_LIST_POSITION));changing.set(false);
    })
  };
  sync();
  if let Some(model)=combo.model() {
    let update=sync.clone();model.connect_row_inserted(move |_,_,_|update());
    let update=sync.clone();model.connect_row_deleted(move |_,_|update());
    let update=sync;model.connect_row_changed(move |_,_,_|update());
  }
  let (backing,guard)=(combo.clone(),changing.clone());row.connect_selected_notify(move |row| {if guard.get(){return;}let selected=row.selected();let selected=(selected!=gtk::INVALID_LIST_POSITION).then_some(selected);if backing.active()!=selected{backing.set_active(selected);}});
  let weak=row.downgrade();combo.connect_changed(move |combo| {if let Some(row)=weak.upgrade(){let selected=combo.active().unwrap_or(gtk::INVALID_LIST_POSITION);if row.selected()!=selected {row.set_selected(selected);}}});
  combo.bind_property("sensitive",&row,"sensitive").sync_create().build();row
}
