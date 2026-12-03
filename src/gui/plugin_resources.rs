use adw::prelude::*;
use std::{cell::{Cell, RefCell}, rc::Rc};
use crate::{plugin_api::Resource, types::ComponentRelease};

#[derive(Clone)]
pub struct PluginResources
{
  pub window: gtk::Window,
  pub source: gtk::DropDown,
  pub refresh: gtk::Button,
  pub releases: gtk::ComboBoxText,
  pub install: gtk::Button,
  pub cancel:gtk::Button,
  feedback:adw::ActionRow,
  pub configure: gtk::Button,
  pub installed_versions: gtk::ComboBoxText,
  pub use_version: gtk::Button,
  pub remove: gtk::Button,
  pub local: gtk::Entry,
  pub use_local: gtk::Button,
  pub page:adw::PreferencesPage,
  tabs:adw::ViewStack,
  pub progress: gtk::ProgressBar,
  pub available: Rc<RefCell<Vec<ComponentRelease>>>,
  entries: Rc<RefCell<Vec<(String, Resource)>>>,
  all_entries:Rc<RefCell<Vec<(String,Resource)>>>,
  status: adw::ActionRow,
  description: adw::ActionRow,
  website: gtk::LinkButton,
  installed: Rc<RefCell<Vec<crate::plugin::resources::InstalledResource>>>,
  working: Rc<Cell<bool>>,
}

impl PluginResources
{
  pub fn new(parent: &gtk::Window,tabs:&adw::ViewStack) -> Self
  {

    let page = adw::PreferencesPage::new();
    let selection = super::widgets::group(&crate::tr!("Resources"), "");
    let source = gtk::DropDown::builder().enable_search(true).hexpand(true).build();
    source.set_expression(Some(gtk::PropertyExpression::new(gtk::StringObject::static_type(), None::<gtk::Expression>, "string")));
    for popup in [false, true] {
      let factory = gtk::SignalListItemFactory::new();
      factory.connect_setup(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().expect("resource list item");
        let label = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(if popup {48} else {28}).build();
        item.set_child(Some(&label));
      });
      factory.connect_bind(|_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().expect("resource list item");
        let value = item.item().and_downcast::<gtk::StringObject>().expect("resource name");
        let label = item.child().and_downcast::<gtk::Label>().expect("resource label");
        label.set_label(&value.string()); label.set_tooltip_text(Some(&value.string()));
      });
      if popup {source.set_list_factory(Some(&factory));} else {source.set_factory(Some(&factory));}
    }
    let refresh = gtk::Button::builder().icon_name("view-refresh-symbolic").tooltip_text(crate::tr!("Fetch Available Versions")).build();
    let source_row = super::field(&crate::tr!("Emulator or Core"), &source); source_row.add_suffix(&refresh); selection.add(&source_row);
    let description = adw::ActionRow::builder().title(crate::tr!("Download Source")).subtitle_lines(3).build(); description.set_use_markup(false);
    let website = gtk::LinkButton::with_label("https://lutris.net", &crate::tr!("Website")); website.set_valign(gtk::Align::Center); website.set_visible(false); description.add_suffix(&website); selection.add(&description);
    let releases = gtk::ComboBoxText::new(); releases.set_hexpand(true); compact_versions(&releases); selection.add(&super::field(&crate::tr!("Version"), &releases));
    let progress=gtk::ProgressBar::builder().show_text(true).visible(false).build();
    let cancel=gtk::Button::builder().icon_name("process-stop-symbolic").tooltip_text(crate::tr!("Cancel Operation")).visible(false).build();
    let install = gtk::Button::with_label(&crate::tr!("Download and Install")); install.add_css_class("suggested-action"); install.set_sensitive(false);
    let install_row=super::widgets::action(&crate::tr!("Install Selected Version"),"",&install);install_row.add_suffix(&cancel);selection.add(&install_row);selection.add(&progress);
    let feedback=adw::ActionRow::builder().visible(false).build();feedback.set_use_markup(false);selection.add(&feedback);
    page.add(&selection);

    let installed = super::widgets::group(&crate::tr!("Selected Installation"), &crate::tr!("Games with an empty emulator path use the selected installation. A game-specific path overrides it."));
    let configure = gtk::Button::builder().icon_name("preferences-system-symbolic").tooltip_text(crate::tr!("Open Emulator")).build(); configure.set_sensitive(false);
    let status = super::widgets::action(&crate::tr!("Not Installed"), "", &configure); status.set_use_markup(false); status.set_subtitle_lines(3); installed.add(&status);
    let installed_versions = gtk::ComboBoxText::new(); installed_versions.set_hexpand(true); compact_versions(&installed_versions);
    installed.add(&super::field(&crate::tr!("Installed Version"), &installed_versions));
    let use_version = gtk::Button::with_label(&crate::tr!("Use This Version"));
    let version_row = super::widgets::action(&crate::tr!("Select Installed Version"), "", &use_version);
    let remove = gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text(crate::tr!("Remove Installed Version…")).valign(gtk::Align::Center).build();
    version_row.add_suffix(&remove); installed.add(&version_row);
    page.add(&installed);
    let local_group=super::widgets::group("","");let local_expander=adw::ExpanderRow::builder().title(crate::tr!("Use a Local Package")).subtitle(crate::tr!("For existing installations or licensed software")).build();
    let local=super::entry(&crate::tr!("Select a local package, executable or core library"));let local_row=super::widgets::entry_row(&crate::tr!("Local File"),&local);super::append_file_button(parent,&local_row,&local,false);local_expander.add_row(&local_row);
    let use_local=gtk::Button::with_label(&crate::tr!("Import"));local_expander.add_row(&super::widgets::action(&crate::tr!("Import Local Package"),"",&use_local));local_group.add(&local_expander);page.add(&local_group);
    let result = Self { window: parent.clone(),page,tabs:tabs.clone(), source, refresh, releases, install, cancel, feedback, configure, installed_versions, use_version, remove, local, use_local, progress,
      available: Rc::new(RefCell::new(vec![])), entries: Rc::new(RefCell::new(vec![])), all_entries:Rc::new(RefCell::new(vec![])), status, description, website, installed: Rc::new(RefCell::new(vec![])), working: Rc::new(Cell::new(false)) };
    let controls = result.clone(); result.source.connect_selected_notify(move |_| { controls.available.borrow_mut().clear(); controls.releases.remove_all(); controls.install.set_sensitive(false); controls.refresh_status(); });
    let controls = result.clone(); result.releases.connect_changed(move |combo| { controls.install.set_sensitive(combo.active().is_some()); });
    let controls = result.clone(); result.installed_versions.connect_changed(move |combo| { controls.use_version.set_sensitive(combo.active().is_some()); controls.remove.set_sensitive(combo.active().is_some()); });
    result
  }

  pub fn load(&self)
  {
    if self.working.get() {return;}
    let entries = crate::plugin::registrations().into_iter().filter(|registration| registration.enabled && registration.error.is_none())
      .flat_map(|registration| {
        let id = registration.manifest.id;
        registration.manifest.resources.into_iter().map(move |resource| (id.clone(), resource))
      }).collect::<Vec<_>>();
    *self.all_entries.borrow_mut()=entries.clone();self.replace_entries(entries);
  }

  fn replace_entries(&self,entries:Vec<(String,Resource)>)
  {
    let names=entries.iter().map(|(plugin,resource)|crate::plugin::text(plugin,&resource.title)).collect::<Vec<_>>();
    *self.entries.borrow_mut()=entries;
    self.source.set_model(Some(&gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>())));
    self.source.set_selected(if names.is_empty(){gtk::INVALID_LIST_POSITION}else{0});self.refresh_status();
  }

  pub fn select(&self,plugin:&str,resource:Option<&str>)
  {
    self.tabs.set_visible_child_name("emulators");
    if self.working.get(){self.window.present();return;}
    self.replace_entries(self.all_entries.borrow().iter().filter(|(id,_)|id==plugin).cloned().collect());
    if let Some(position)=self.entries.borrow().iter().position(|(_,entry)|resource.is_none_or(|resource|resource==entry.id)) {self.source.set_selected(position as u32);}
    self.refresh_status();self.window.present();
  }

  pub fn selected(&self) -> Option<(String, Resource)>
  {
    self.entries.borrow().get(self.source.selected() as usize).cloned()
  }

  pub fn set_catalog(&self, releases: Vec<ComponentRelease>)
  {
    self.releases.remove_all();
    for release in &releases { self.releases.append_text(&release.version); }
    *self.available.borrow_mut() = releases;
    if !self.available.borrow().is_empty() { self.releases.set_active(Some(0)); }
    self.install.set_sensitive(self.releases.active().is_some());
  }

  pub fn selected_release(&self) -> Option<ComponentRelease>
  {
    self.releases.active().and_then(|index| self.available.borrow().get(index as usize).cloned())
  }

  pub fn selected_installation(&self) -> Option<crate::plugin::resources::InstalledResource>
  {
    self.installed_versions.active().and_then(|index| self.installed.borrow().get(index as usize).cloned())
  }

  pub fn busy(&self, busy: bool)
  {
    self.working.set(busy);
    self.source.set_sensitive(!busy); self.refresh.set_sensitive(!busy && self.selected().is_some_and(|(_, resource)| resource.source != "manual"));
    self.install.set_sensitive(!busy && self.selected_release().is_some()); self.use_local.set_sensitive(!busy);
    self.configure.set_sensitive(!busy && self.selected().is_some_and(|(id, resource)| resource.field != "core" && crate::plugin::resources::installed(&id, &resource).is_ok_and(|value| value.is_some())));
    self.installed_versions.set_sensitive(!busy); self.use_version.set_sensitive(!busy && self.selected_installation().is_some()); self.remove.set_sensitive(!busy && self.selected_installation().is_some());
    self.progress.set_visible(busy);self.cancel.set_visible(busy);
    if busy {self.feedback.set_visible(false);}
  }

  pub fn finished(&self,result:&Result<String,String>,cancelled:bool)
  {
    self.busy(false);self.refresh_status();self.feedback.set_visible(true);
    self.feedback.set_title(&if cancelled {crate::tr!("Operation Canceled")}else if result.is_ok() {crate::tr!("Operation Completed")}else{crate::tr!("Operation Failed")});
    self.feedback.set_subtitle(result.as_ref().map(String::as_str).unwrap_or_else(|error|error.as_str()));
    if result.is_err() && !cancelled {self.feedback.add_css_class("error");}else{self.feedback.remove_css_class("error");}
  }

  pub fn refresh_status(&self)
  {
    self.installed_versions.remove_all(); self.installed.borrow_mut().clear();
    let Some((id, resource)) = self.selected() else {
      self.status.set_title(&crate::tr!("No resource selected")); self.status.set_subtitle(""); self.configure.set_sensitive(false); self.refresh.set_sensitive(false); self.website.set_visible(false); return;
    };
    self.description.set_subtitle(&crate::plugin::text(&id, &resource.description));
    self.website.set_visible(!resource.website.is_empty());
    if !resource.website.is_empty() { self.website.set_uri(&resource.website); }
    self.refresh.set_sensitive(resource.source != "manual");
    let selected = crate::plugin::resources::installed(&id, &resource);
    if let Ok(versions) = crate::plugin::resources::versions(&id, &resource) {
      let active = selected.as_ref().ok().and_then(|value| value.as_ref()).and_then(|selected| versions.iter().position(|version| version.directory == selected.directory)).unwrap_or(0);
      for version in &versions { self.installed_versions.append_text(&version.version); }
      *self.installed.borrow_mut() = versions;
      if !self.installed.borrow().is_empty() { self.installed_versions.set_active(Some(active as u32)); }
    }
    match selected {
      Ok(Some(installed)) => { self.status.set_title(&installed.version); self.status.set_subtitle(&installed.executable.to_string_lossy()); self.configure.set_sensitive(resource.field != "core"); }
      Ok(None) => { self.status.set_title(&crate::tr!("Not Installed")); self.status.set_subtitle(""); self.configure.set_sensitive(false); }
      Err(error) => { self.status.set_title(&crate::tr!("Installation unavailable")); self.status.set_subtitle(&error); self.configure.set_sensitive(false); }
    }
  }
}

fn compact_versions(combo: &gtk::ComboBoxText)
{
  for cell in combo.cells() {
    if let Ok(text) = cell.downcast::<gtk::CellRendererText>() {
      text.set_ellipsize(gtk::pango::EllipsizeMode::End); text.set_max_width_chars(28);
    }
  }
}
