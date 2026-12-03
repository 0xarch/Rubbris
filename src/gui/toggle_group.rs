use adw::prelude::*;

/// Resolve the native widget at runtime so builds still support libadwaita 1.4.
/// GtkBuilder uses the upstream AdwToggleGroup/AdwToggle buildable contract.
pub fn native(title:&str,combo:&gtk::ComboBoxText,options:&[(String,String)])->Option<gtk::Widget>
{
  if adw::major_version()==1 && adw::minor_version()<7 {return None;}
  let mut xml=String::from("<interface><object class=\"AdwToggleGroup\" id=\"choices\"><property name=\"homogeneous\">true</property><property name=\"can-shrink\">true</property>");
  for (id,label) in options {
    let id=gtk::glib::markup_escape_text(id);let label=gtk::glib::markup_escape_text(label);
    xml.push_str(&format!("<child><object class=\"AdwToggle\"><property name=\"name\">{id}</property><property name=\"label\">{label}</property><property name=\"tooltip\">{label}</property></object></child>"));
  }
  xml.push_str("</object></interface>");
  let builder=gtk::Builder::new();
  if let Err(error)=builder.add_from_string(&xml) {eprintln!("AdwToggleGroup: {error}");return None;}
  let group=builder.object::<gtk::Widget>("choices")?;group.set_valign(gtk::Align::Center);
  super::widgets::accessible_label(&group,title);
  group.set_property("active-name",combo.active_id());
  let backing=combo.clone();group.connect_notify_local(Some("active-name"),move |group,_| {
    if let Some(id)=group.property::<Option<String>>("active-name") && backing.active_id().as_deref()!=Some(id.as_str()) {backing.set_active_id(Some(&id));}
  });
  let weak=group.downgrade();combo.connect_changed(move |combo| {
    if let Some(group)=weak.upgrade() && group.property::<Option<String>>("active-name").as_deref()!=combo.active_id().as_deref() {group.set_property("active-name",combo.active_id());}
  });
  Some(group)
}
