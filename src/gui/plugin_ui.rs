use adw::prelude::*;
use std::rc::Rc;

pub fn confirm(parent:&gtk::Window,destructive:bool,start:Rc<dyn Fn()>)
{
  if !destructive {start();return;}
  let dialog=adw::MessageDialog::builder().transient_for(parent).modal(true)
    .heading(crate::tr!("Run plugin action?"))
    .body(crate::tr!("This action can change or remove local game data. Continue only if you trust this plugin.")).build();
  dialog.add_responses(&[("cancel",&crate::tr!("Cancel")),("run",&crate::tr!("Continue"))]);
  dialog.set_close_response("cancel");dialog.set_default_response(Some("cancel"));dialog.set_response_appearance("run",adw::ResponseAppearance::Destructive);
  dialog.connect_response(None,move|dialog,response|{dialog.destroy();if response=="run" {start();}});dialog.present();
}

#[derive(Clone)]
pub enum Input
{
  Text(gtk::Entry),
  Switch(gtk::Switch),
  Check(gtk::CheckButton),
  Select(gtk::ComboBoxText),
}

impl Input
{
  pub fn new(parent:&gtk::Window,plugin:&str,field:&crate::plugin_api::Field,value:Option<&serde_json::Value>)->(Self,adw::PreferencesRow)
  {
    let value=value.or(Some(&field.default));
    let title=crate::plugin::text(plugin,&field.title);
    match field.kind.as_str() {
      "switch"=> {
        let control=gtk::Switch::new();control.set_active(value.and_then(serde_json::Value::as_bool).unwrap_or(false));
        let row=super::widgets::toggle(&title,&control);(Self::Switch(control),row.upcast())
      }
      "select"=> {
        let control=gtk::ComboBoxText::new();
        for choice in &field.choices {control.append(Some(&choice.id),&crate::plugin::text(plugin,&choice.title));}
        control.set_active_id(value.and_then(serde_json::Value::as_str));
        let row=super::widgets::choice_row(&title,&control);(Self::Select(control),row)
      }
      "checkbox"=> {
        let control=gtk::CheckButton::new();control.set_active(value.and_then(serde_json::Value::as_bool).unwrap_or(false));
        let row=super::widgets::check(&title,&control);(Self::Check(control),row.upcast())
      }
      _=> {
        let control=super::entry(&crate::plugin::text(plugin,&field.placeholder));control.set_text(value.and_then(serde_json::Value::as_str).unwrap_or(""));
        let row=super::widgets::entry_row(&title,&control);
        if field.id!="core" && (field.kind=="file" || field.kind=="directory") {super::append_file_button(parent,&row,&control,field.kind=="directory");}
        if field.id=="core" {
          let cores=crate::plugin::registrations().into_iter().filter(|registration|registration.enabled && registration.error.is_none() && registration.manifest.id=="org.rubbris.retroarch")
            .flat_map(|registration|registration.manifest.resources.into_iter().filter(|resource|resource.field=="core")).collect::<Vec<_>>();
          if !cores.is_empty() {
            let names=std::iter::once(crate::tr!("Choose core")).chain(cores.iter().map(|core|crate::plugin::text("org.rubbris.retroarch",&core.title))).collect::<Vec<_>>();
            let chooser=gtk::DropDown::builder().model(&gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>())).enable_search(true).valign(gtk::Align::Center).build();
            chooser.set_tooltip_text(Some(&crate::tr!("Choose a downloadable core or enter a custom library path")));
            chooser.set_expression(Some(gtk::PropertyExpression::new(gtk::StringObject::static_type(),None::<gtk::Expression>,"string")));
            let factory=gtk::SignalListItemFactory::new();
            factory.connect_setup(|_,item| {
              let item=item.downcast_ref::<gtk::ListItem>().expect("core list item");
              item.set_child(Some(&gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(18).build()));
            });
            factory.connect_bind(|_,item| {
              let item=item.downcast_ref::<gtk::ListItem>().expect("core list item");
              let name=item.item().and_downcast::<gtk::StringObject>().expect("core name");
              let label=item.child().and_downcast::<gtk::Label>().expect("core label");
              label.set_label(&name.string());label.set_tooltip_text(Some(&name.string()));
            });
            chooser.set_factory(Some(&factory));chooser.set_list_factory(Some(&factory));
            chooser.set_selected(cores.iter().position(|core|core.id==control.text()).map(|index|index as u32+1).unwrap_or(0));
            let ids=Rc::new(cores.into_iter().map(|core|core.id).collect::<Vec<_>>());
            let (entry,core_ids)=(control.downgrade(),ids.clone());
            chooser.connect_selected_notify(move|chooser| {
              if let Some(entry)=entry.upgrade() && let Some(id)=chooser.selected().checked_sub(1).and_then(|index|core_ids.get(index as usize)) {entry.set_text(id);}
            });
            let selected=chooser.downgrade();control.connect_changed(move|entry| {
              let Some(selected)=selected.upgrade() else {return;};
              let index=ids.iter().position(|id|id.as_str()==entry.text().as_str()).map(|index|index as u32+1).unwrap_or(0);
              if selected.selected()!=index {selected.set_selected(index);}
            });
            // Keep selection alternatives in a popover, separate from the path row.
            let menu=gtk::MenuButton::builder().icon_name("view-list-symbolic").tooltip_text(crate::tr!("Choose Core")).build();
            let popover=gtk::Popover::new();popover.set_child(Some(&chooser));menu.set_popover(Some(&popover));
            row.add_suffix(&menu);
          }
        }
        (Self::Text(control),row.upcast())
      }
    }
  }

  pub fn value(&self)->serde_json::Value
  {
    match self {Self::Text(input)=>input.text().as_str().into(),Self::Switch(input)=>input.is_active().into(),Self::Check(input)=>input.is_active().into(),Self::Select(input)=>input.active_id().map(|id|serde_json::Value::String(id.into())).unwrap_or(serde_json::Value::Null)}
  }

  pub fn set_sensitive(&self,enabled:bool)
  {
    match self {Self::Text(input)=>input.set_sensitive(enabled),Self::Switch(input)=>input.set_sensitive(enabled),Self::Check(input)=>input.set_sensitive(enabled),Self::Select(input)=>input.set_sensitive(enabled)}
  }

  pub fn connect_changed(&self,callback:impl Fn(serde_json::Value)+'static)
  {
    match self {
      Self::Text(input)=>{input.connect_changed(move|input|callback(input.text().as_str().into()));},
      Self::Switch(input)=>{input.connect_active_notify(move|input|callback(input.is_active().into()));},
      Self::Check(input)=>{input.connect_toggled(move|input|callback(input.is_active().into()));},
      Self::Select(input)=>{input.connect_changed(move|input|callback(input.active_id().map(|id|serde_json::Value::String(id.into())).unwrap_or(serde_json::Value::Null)));},
    }
  }
}

pub fn confirm_removal(parent:&gtk::Window,version:&str,directory:&std::path::Path,start:Rc<dyn Fn()>)
{
  let dialog=adw::MessageDialog::builder().transient_for(parent).modal(true).heading(crate::tr!("Remove Installed Version?"))
    .body(crate::tr!("Remove version “{version}” from:\n{directory}\nOnly this managed installation is removed. Games and firmware are kept.",version=version,directory=directory.display())).build();
  dialog.add_responses(&[("cancel",&crate::tr!("Cancel")),("remove",&crate::tr!("Remove Version"))]);dialog.set_close_response("cancel");dialog.set_default_response(Some("cancel"));dialog.set_response_appearance("remove",adw::ResponseAppearance::Destructive);
  dialog.connect_response(None,move|dialog,response|{dialog.destroy();if response=="remove" {start();}});dialog.present();
}
