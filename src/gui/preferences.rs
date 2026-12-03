use adw::prelude::*;
use std::{cell::RefCell, rc::Rc, collections::BTreeMap};

#[derive(Clone)]
pub struct Preferences
{
  pub window: gtk::Window,
  pages: adw::ViewStack,
  navigation: adw::NavigationView,
  pub database: gtk::Entry,
  pub config: gtk::Entry,
  pub runners: gtk::Entry,
  pub read: gtk::Button,
  pub imports: Rc<RefCell<Vec<PluginImport>>>,
  plugin_page: adw::PreferencesPage,
  pub resource_buttons: Rc<RefCell<Vec<(String,gtk::Button)>>>,
  import_page: adw::PreferencesPage,
  pub plugin_settings: Rc<RefCell<BTreeMap<String, serde_json::Value>>>,
  pub plugin_enabled: Rc<RefCell<BTreeMap<String, bool>>>,
  launch_controls:Rc<RefCell<Vec<PluginLaunch>>>,
  pub close_to_tray: gtk::Switch,

  pub error: gtk::Label,
  pub show_game_type: gtk::Switch,
  pub double_click: gtk::ComboBoxText,
}

impl Preferences
{
  pub fn library(&self) { self.navigation.pop_to_tag("root"); self.pages.set_visible_child_name("library"); }

  pub fn new(parent: &gtk::ApplicationWindow) -> Self
  {
    let shell = super::widgets::WindowShell::new(parent, &crate::tr!("Settings"), 720, 640);
    let window = shell.window.clone();
    let pages = adw::ViewStack::new();
    let (switcher,bottom)=super::widgets::view_switcher(&shell,&pages,&crate::tr!("Settings"));
    let navigation=adw::NavigationView::new();navigation.set_pop_on_escape(false);
    let root=adw::NavigationPage::with_tag(&pages,&crate::tr!("Settings"),"root");navigation.add(&root);
    shell.header.set_title_widget(None::<&gtk::Widget>);
    let titles=gtk::Stack::new();titles.add_named(&switcher,Some("root"));
    let title=adw::WindowTitle::new("","");titles.add_named(&title,Some("detail"));shell.header.set_title_widget(Some(&titles));
    let back=gtk::Button::builder().icon_name("go-previous-symbolic").tooltip_text(crate::tr!("Back")).visible(false).build();shell.header.pack_start(&back);
    let nav=navigation.clone();back.connect_clicked(move |_| {nav.pop();});
    navigation.connect_visible_page_notify(move |nav| {
      let is_root=nav.visible_page().and_then(|page|page.tag()).as_deref()==Some("root");back.set_visible(!is_root);bottom.set_visible(is_root);
      titles.set_visible_child_name(if is_root {"root"}else{"detail"});
      if let Some(page)=nav.visible_page() {title.set_title(&page.title());}
    });
    shell.content(&navigation);
    let general = adw::PreferencesPage::new();
    let behavior = super::widgets::group(&crate::tr!("Library"), "");
    let double_click = gtk::ComboBoxText::new(); double_click.append(Some("details"), &crate::tr!("Open Details")); double_click.append(Some("launch"), &crate::tr!("Launch Game")); double_click.set_active_id(Some("details"));
    behavior.add(&super::widgets::choice_row(&crate::tr!("Double-Click a Game"), &double_click)); let show_game_type = gtk::Switch::new(); behavior.add(&super::widgets::toggle(&crate::tr!("Show Game Type"), &show_game_type)); general.add(&behavior);
    let background = super::widgets::group(&crate::tr!("Run in Background"), &crate::tr!("Closing the main window quits the application when the tray is unavailable."));
    let close_to_tray = gtk::Switch::new(); close_to_tray.set_active(true);
    background.add(&super::widgets::toggle(&crate::tr!("Tray Icon"), &close_to_tray));
    general.add(&background);
    pages.add_titled(&general, Some("general"), &crate::tr!("General")).set_icon_name(Some("preferences-system-symbolic"));
    let library = adw::PreferencesPage::new();
    let paths = super::widgets::group(&crate::tr!("Lutris"), &crate::tr!("Import installed games, preserve local changes, and fill in missing images and playtime."));
    let database = super::entry(&crate::tr!("Path to pga.db")); let config = super::entry(&crate::tr!("Directory containing games and runners")); let runners = super::entry(&crate::tr!("Directory containing the wine subdirectory (optional)"));
    let base = crate::util::expand_home("~/.local/share/lutris").unwrap_or_else(|_| std::path::PathBuf::from("~/.local/share/lutris"));
    database.set_text(&base.join("pga.db").to_string_lossy()); config.set_text(&base.to_string_lossy()); runners.set_text(&base.join("runners").to_string_lossy());
    paths.add(&super::field(&crate::tr!("Database"), &super::path_input(&window, &database, false)));
    paths.add(&super::field(&crate::tr!("Configuration directory"), &super::path_input(&window, &config, true)));
    paths.add(&super::field(&crate::tr!("Runner directory"), &super::path_input(&window, &runners, true)));
    let read = gtk::Button::with_label(&crate::tr!("Import")); read.add_css_class("suggested-action"); paths.add(&super::widgets::action(&crate::tr!("Import games"), &crate::tr!("Read the local Lutris library"), &read));
    let error = gtk::Label::new(None); error.set_wrap(true); error.set_xalign(0.0); error.add_css_class("error"); error.set_visible(false); paths.add(&error); library.add(&paths);
    pages.add_titled(&library, Some("library"), &crate::tr!("Library")).set_icon_name(Some("applications-games-symbolic"));
    let plugin_page=adw::PreferencesPage::new();
    pages.add_titled(&plugin_page,Some("plugins"),&crate::tr!("Plugins")).set_icon_name(Some("application-x-addon-symbolic"));
    Self { launch_controls:Rc::new(RefCell::new(vec![])), resource_buttons: Rc::new(RefCell::new(vec![])), imports: Rc::new(RefCell::new(vec![])), plugin_settings: Rc::new(RefCell::new(BTreeMap::new())), plugin_enabled: Rc::new(RefCell::new(BTreeMap::new())), plugin_page, import_page:library, pages, navigation, window, database, config, runners, read, close_to_tray, error, double_click, show_game_type }
  }
}

#[derive(Clone)]
pub struct PluginImport
{
  pub plugin_id: String,
  pub action: gtk::Button,
  pub view_id: Option<String>,
  pub action_id: Option<String>,
  pub destructive: bool,
  inputs: Vec<(String,super::plugin_ui::Input)>,
}

impl PluginImport
{
  pub fn settings(&self)->serde_json::Value {
    let mut values=serde_json::Map::new();for (key,input) in &self.inputs {values.insert(key.clone(),input.value());}values.into()
  }
}

impl Preferences
{
  pub fn settings(&self)->BTreeMap<String,serde_json::Value> {
    let mut values=self.plugin_settings.borrow().clone();
    for import in self.imports.borrow().iter() {
      if let Some(view)=&import.view_id {let settings=values.entry(import.plugin_id.clone()).or_insert_with(||serde_json::json!({}));if settings.is_object() {settings[view]=import.settings();}}
      else {let settings=values.entry(import.plugin_id.clone()).or_insert_with(||serde_json::json!({}));if settings.is_object() && let Some(fields)=import.settings().as_object() {for (key,value) in fields {settings[key]=value.clone();}}}
    }
    for controls in self.launch_controls.borrow().iter() {
      if let Ok(value)=controls.settings() {
        values.entry(controls.plugin.clone()).or_insert_with(||serde_json::json!({}))[&controls.page]=value;
      }
    }
    *self.plugin_settings.borrow_mut()=values.clone();
    crate::plugin::settings_changed(values.clone());
    values
  }

  pub fn load_plugins(&self, data:&crate::types::AppData)
  {
    *self.plugin_settings.borrow_mut()=data.plugin_settings.clone();
    *self.plugin_enabled.borrow_mut()=data.plugin_enabled.clone();
    for registration in crate::plugin::registrations() {
      let manifest=&registration.manifest;
      let group=super::widgets::group("","");
      // Plugin activation has its own typed row and namespace. Option rows
      // live on a different page and cannot replace the activation widget.
      let enabled=adw::SwitchRow::builder().title(&manifest.name).subtitle(crate::tr!("Changes take effect after restart")).active(data.plugin_enabled.get(&manifest.id).copied().unwrap_or(registration.enabled)).build();
      enabled.set_use_markup(false);
      enabled.set_widget_name(&format!("plugin-enabled:{}",manifest.id));
      let id=manifest.id.clone();let values=self.plugin_enabled.clone();enabled.connect_active_notify(move|toggle| {values.borrow_mut().insert(id.clone(),toggle.is_active());});
      group.add(&enabled);
      if let Some(error)=&registration.error {let row=adw::ActionRow::builder().title(crate::tr!("Plugin Unavailable")).subtitle(error).build();row.set_use_markup(false);group.add(&row);}
      for error in registration.dependency_errors.values() {let row=adw::ActionRow::builder().title(crate::tr!("Dependency Unavailable")).subtitle(error).build();row.set_use_markup(false);group.add(&row);}
      self.plugin_page.add(&group);
      let details=adw::PreferencesPage::new();
      let activation=super::widgets::group("",&crate::tr!("Shared paths are used when a game leaves the corresponding field empty"));
      if !manifest.resources.is_empty() {
        let button=gtk::Button::builder().icon_name("go-next-symbolic").build();
        activation.add(&super::widgets::action(&crate::tr!("Emulators and Cores"),"",&button));
        self.resource_buttons.borrow_mut().push((manifest.id.clone(),button));
      }
      details.add(&activation);
      for page in &manifest.pages {
        let expander=adw::ExpanderRow::builder().title(crate::plugin::text(&manifest.id,&page.title)).subtitle(crate::plugin::text(&manifest.id,&page.description)).build();
        expander.set_use_markup(false);
        let section=super::widgets::group("","");section.add(&expander);details.add(&section);
        let inputs=if page.actions.is_empty() {
          let built=std::cell::Cell::new(false);
          let (id,page,values,parent)=(manifest.id.clone(),page.clone(),self.plugin_settings.clone(),self.window.downgrade());
          expander.connect_expanded_notify(move |expander| {
            if !expander.is_expanded() || built.replace(true) {return;}
            if let Some(parent)=parent.upgrade() {page_inputs(&parent,expander,&id,&page,&values);}
          });vec![]
        } else {page_inputs(&self.window,&expander,&manifest.id,page,&self.plugin_settings)};
        for command in &page.actions {
          let action=gtk::Button::builder().icon_name("go-next-symbolic").tooltip_text(crate::plugin::text(&manifest.id,&command.title)).build();
          expander.add_row(&super::widgets::action(&crate::plugin::text(&manifest.id,&command.title),"",&action));
          self.imports.borrow_mut().push(PluginImport {plugin_id:manifest.id.clone(),action,inputs:inputs.clone(),view_id:Some(page.id.clone()),action_id:Some(command.id.clone()),destructive:command.destructive});
        }
      }
      let mut launch_keys=std::collections::BTreeSet::new();
      for kind in &manifest.game_types {
        let Some((_,suffix))=kind.id.split_once(':') else {continue;};
        if manifest.id==crate::plugin_api::STEAM {continue;}
        let settings_key=if kind.settings_key.is_empty(){suffix}else{kind.settings_key.as_str()};
        if !launch_keys.insert(settings_key) {continue;}
        let expander=adw::ExpanderRow::builder().title(crate::tr!("Launch Settings · {name}",name=manifest.resources.iter().find(|resource|resource.id==settings_key).map(|resource|crate::plugin::text(&manifest.id,&resource.title)).unwrap_or_else(||crate::plugin::type_name(&kind.id)))).build();
        let group=super::widgets::group("","");group.add(&expander);details.add(&group);
        let (plugin,page,values,controls,parent)=(manifest.id.clone(),format!("launch_{settings_key}"),self.plugin_settings.clone(),self.launch_controls.clone(),self.window.downgrade());
        let built=std::cell::Cell::new(false);expander.connect_expanded_notify(move |expander| {
          if !expander.is_expanded() || built.replace(true) {return;}
          if let Some(parent)=parent.upgrade() {
            let value=values.borrow().get(&plugin).and_then(|value|value.get(&page)).cloned().unwrap_or_else(||serde_json::json!({}));
            controls.borrow_mut().push(PluginLaunch::new(&parent,expander,plugin.clone(),page.clone(),&value));
          }
        });
      }
      let plugin_page=adw::NavigationPage::with_tag(&details,&manifest.name,&manifest.id);self.navigation.add(&plugin_page);
      let settings=gtk::Button::builder().icon_name("go-next-symbolic").build();
      group.add(&super::widgets::action(&crate::tr!("Plugin Settings"),"",&settings));
      let (nav,id)=(self.navigation.clone(),manifest.id.clone());settings.connect_clicked(move |_|nav.push_by_tag(&id));
      enabled.bind_property("active",&details,"sensitive").sync_create().build();
      if !registration.enabled || registration.error.is_some() {continue;}
      for view in &manifest.imports {
        let group=super::widgets::group(&crate::plugin::text(&manifest.id,&view.title),&crate::plugin::text(&manifest.id,&view.description));
        let mut inputs=vec![];
        for field in &view.fields {
          let value=data.plugin_settings.get(&manifest.id).and_then(|v|v.get(&field.id));
          let (input,row)=super::plugin_ui::Input::new(&self.window,&manifest.id,field,value);
          group.add(&row);
          inputs.push((field.id.clone(),input));
        }
        let action=gtk::Button::with_label(&crate::tr!("Import"));action.add_css_class("suggested-action");
        group.add(&super::widgets::action(&crate::tr!("Import games"),&crate::tr!("Read the local game library"),&action));
        self.import_page.add(&group);
        self.imports.borrow_mut().push(PluginImport {plugin_id:manifest.id.clone(),action,inputs,view_id:None,action_id:None,destructive:false});
      }
    }
  }
}

fn page_inputs(parent:&gtk::Window,group:&adw::ExpanderRow,id:&str,page:&crate::plugin_api::Page,values:&Rc<RefCell<BTreeMap<String,serde_json::Value>>>)->Vec<(String,super::plugin_ui::Input)>
{
  let mut inputs=vec![];
  for field in &page.fields {
    let value=values.borrow().get(id).and_then(|value|value.get(&page.id)).and_then(|value|value.get(&field.id)).cloned();
    let (input,row)=super::plugin_ui::Input::new(parent,id,field,value.as_ref());
    let (values,plugin_id,page_id,key)=(values.clone(),id.to_string(),page.id.clone(),field.id.clone());
    input.connect_changed(move|value| {
      let mut values=values.borrow_mut();let settings=values.entry(plugin_id.clone()).or_insert_with(||serde_json::json!({}));
      if let Some(object)=settings.as_object_mut() {let page=object.entry(page_id.clone()).or_insert_with(||serde_json::json!({}));if let Some(page)=page.as_object_mut() {page.insert(key.clone(),value);}}
    });
    group.add_row(&row);inputs.push((field.id.clone(),input));
  }
  inputs
}

struct PluginLaunch
{
  plugin:String,
  page:String,
  runtime:gtk::Entry,
  execution:super::execution_options::ExecutionControls,
  tools:super::enhancements::ToolControls,
  environment:gtk::TextView,
  error:gtk::Label,
}

impl PluginLaunch
{
  fn new(parent:&gtk::Window,container:&adw::ExpanderRow,plugin:String,page:String,value:&serde_json::Value)->Self
  {
    let runtime=super::entry("");runtime.set_text(value["runtime_directory"].as_str().unwrap_or(""));
    let row=super::widgets::entry_row(&crate::tr!("Library Runtime"),&runtime);super::append_file_button(parent,&row,&runtime,true);container.add_row(&row);
    let execution=super::execution_options::ExecutionControls::new(parent);execution.load(&value.get("execution").cloned().and_then(|value|serde_json::from_value(value).ok()).unwrap_or_default());
    let tools=super::enhancements::ToolControls::new();let settings=value.get("tools").cloned().and_then(|value|serde_json::from_value(value).ok()).unwrap_or_default();tools.load(&settings);
    for widget in [&execution.widget,&tools.widget] {
      while let Some(child)=widget.first_child() {widget.remove(&child);container.add_row(&child);}
    }
    let environment=gtk::TextView::builder().monospace(true).wrap_mode(gtk::WrapMode::WordChar).build();
    let env=value.get("environment").cloned().and_then(|value|serde_json::from_value::<BTreeMap<String,String>>(value).ok()).unwrap_or_default();environment.buffer().set_text(&env.iter().map(|(key,value)|format!("{key}={value}")).collect::<Vec<_>>().join("\n"));
    container.add_row(&super::widgets::text_group(&crate::tr!("Environment Variables"),&crate::tr!("One KEY=VALUE per line"),&environment));
    let error=gtk::Label::builder().wrap(true).xalign(0.0).visible(false).build();error.add_css_class("error");container.add_row(&error);
    Self {plugin,page,runtime,execution,tools,environment,error}
  }

  fn settings(&self)->Result<serde_json::Value,String>
  {
    let result:Result<serde_json::Value,String>=(|| {
      let buffer=self.environment.buffer();let environment=crate::game::parse_environment(&buffer.text(&buffer.start_iter(),&buffer.end_iter(),false))?;
      Ok(serde_json::json!({"runtime_directory":self.runtime.text().as_str(),"execution":self.execution.read()?,"tools":self.tools.settings(),"environment":environment}))
    })();
    match &result {Ok(_)=>self.error.set_visible(false),Err(error)=>{self.error.set_text(error);self.error.set_visible(true);}}result
  }
}
