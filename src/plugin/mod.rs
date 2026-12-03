pub mod resources;
use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf}, sync::{OnceLock, RwLock}, time::Duration};
use serde_json::{json, Value};
use crate::{context::TaskContext, plugin_api::{self, Manifest, LaunchPlan}, plugin_io::Connection, task::{self, TaskHandle}, types::{AppData, GameSettings, LibraryGame, TaskEvent}};

#[derive(Clone)]
pub struct Registration
{
  pub manifest: Manifest,
  pub executable: PathBuf,
  pub enabled: bool,
  pub error: Option<String>,
  pub dependency_errors: BTreeMap<String,String>,
}
static REGISTRY: OnceLock<RwLock<Vec<Registration>>> = OnceLock::new();
static SETTINGS: OnceLock<RwLock<BTreeMap<String, Value>>> = OnceLock::new();
pub fn settings_changed(settings: BTreeMap<String, Value>)
{
  if let Ok(mut current)=SETTINGS.get_or_init(||RwLock::new(BTreeMap::new())).write() {*current=settings;}
}

pub fn shared_settings(type_id:&str)->Value
{
  let Some((plugin,suffix))=type_id.split_once(':') else {return json!({});};
  let kind=game_types().into_iter().find(|kind|kind.id==type_id);
  let key=kind.as_ref().map(|kind|kind.settings_key.as_str()).filter(|key|!key.is_empty()).unwrap_or(suffix);
  SETTINGS.get_or_init(||RwLock::new(BTreeMap::new())).read().ok().and_then(|settings|settings.get(plugin).and_then(|settings|settings.get(format!("type_{key}"))).cloned()).unwrap_or_else(||json!({}))
}

/// Resolve shared options exclusively from the declared type settings. Game
/// values only override them when the explicit Advanced switch is enabled.
pub fn effective_provider(provider:&plugin_api::ProviderGame)->Result<plugin_api::ProviderGame,String>
{
  let registration=registrations().into_iter().find(|item|item.manifest.id==provider.plugin_id).ok_or_else(||crate::tr!("Plugin unavailable: {id}",id=provider.plugin_id))?;
  let kind=registration.manifest.game_types.iter().find(|kind|kind.id==provider.type_id).ok_or_else(||crate::tr!("Unregistered plugin game type"))?;
  let suffix=provider.type_id.split_once(':').map(|(_,suffix)|suffix).unwrap_or("");
  let settings_key=if kind.settings_key.is_empty(){suffix}else{&kind.settings_key};
  let shared=SETTINGS.get_or_init(||RwLock::new(BTreeMap::new())).read().ok().and_then(|settings|settings.get(&provider.plugin_id).and_then(|settings|settings.get(format!("type_{settings_key}"))).cloned()).unwrap_or_else(||json!({}));
  let source=provider.data.as_object().ok_or_else(||crate::tr!("Invalid plugin game data"))?;
  let mut data=serde_json::Map::new();
  for field in &kind.fields {
    let value=if field.scope=="shared" && !provider.override_shared {shared.get(&field.id)}else{source.get(&field.id)};
    data.insert(field.id.clone(),value.unwrap_or(&field.default).clone());
  }
  let explicit=kind.fields.iter().filter(|field|field.scope=="shared" && if provider.override_shared {source.contains_key(&field.id)}else{shared.get(&field.id).is_some()}).map(|field|Value::String(field.id.clone())).collect::<Vec<_>>();
  data.insert("_rubbris_explicit_shared".into(),explicit.into());
  // Dependency adapters can supply content under the service-level key.
  if let Some(content)=source.get("content") {data.insert("content".into(),content.clone());}
  for resource in &registration.manifest.resources {
    if !resource.types.iter().any(|kind|kind==suffix) {continue;}
    let value=data.get(&resource.field).and_then(Value::as_str).unwrap_or("");
    let applies=if resource.field=="core" {value==resource.id}else{value.is_empty()};
    if applies && let Some(installed)=resources::installed(&provider.plugin_id,resource)? {
      data.insert(resource.field.clone(),installed.executable.to_string_lossy().into_owned().into());
      if resource.field=="emulator" {data.insert("_rubbris_managed_emulator".into(),true.into());}
    }
  }
  Ok(plugin_api::ProviderGame {data:data.into(),..provider.clone()})
}

pub fn launch_settings(settings:&GameSettings)->Result<GameSettings,String>
{
  let mut result=settings.clone();
  if let Some(provider)=&settings.provider && !provider.override_launch {
      let suffix=provider.type_id.split_once(':').map(|(_,suffix)|suffix).unwrap_or("");
      let kind=game_types().into_iter().find(|kind|kind.id==provider.type_id);
      let settings_key=kind.as_ref().map(|kind|kind.settings_key.as_str()).filter(|key|!key.is_empty()).unwrap_or(suffix);
      let shared=SETTINGS.get_or_init(||RwLock::new(BTreeMap::new())).read().map_err(|error|error.to_string())?;
      let launch=shared.get(&provider.plugin_id).and_then(|settings|settings.get(format!("launch_{settings_key}")));
      result.runtime_directory=launch.and_then(|launch|launch.get("runtime_directory")).and_then(Value::as_str).unwrap_or("").into();
      result.execution=launch.and_then(|launch|launch.get("execution")).cloned().map(serde_json::from_value).transpose().map_err(|error|error.to_string())?.unwrap_or_default();
      result.tools=launch.and_then(|launch|launch.get("tools")).cloned().map(serde_json::from_value).transpose().map_err(|error|error.to_string())?.unwrap_or_default();
      result.environment=launch.and_then(|launch|launch.get("environment")).cloned().map(serde_json::from_value).transpose().map_err(|error|error.to_string())?.unwrap_or_default();
  }
  if let Some(token)=settings.environment.get("XDG_ACTIVATION_TOKEN") {result.environment.insert("XDG_ACTIVATION_TOKEN".into(),token.clone());}
  Ok(result)
}
fn registry() -> &'static RwLock<Vec<Registration>> { REGISTRY.get_or_init(|| RwLock::new(vec![])) }
pub fn registrations() -> Vec<Registration> { registry().read().map(|r| r.clone()).unwrap_or_default() }
fn available_types(registration: &Registration) -> impl Iterator<Item=&plugin_api::GameType>
{
  registration.manifest.game_types.iter().filter(move |kind| registration.enabled && registration.error.is_none() && kind.requires.iter().all(|id|!registration.dependency_errors.contains_key(id)))
}
pub fn game_types() -> Vec<plugin_api::GameType>
{
  registry().read().map(|registrations|registrations.iter().flat_map(available_types).cloned().collect()).unwrap_or_default()
}
pub fn unavailable(settings:&GameSettings)->Option<String>
{
  let provider=settings.provider.as_ref()?;
  let registrations=registry().read().ok()?;
  let Some(registration)=registrations.iter().find(|registration|registration.manifest.id==provider.plugin_id) else {return Some(crate::tr!("Required plugin is not installed: {id}",id=provider.plugin_id));};
  if !registration.enabled {return Some(crate::tr!("Required plugin is disabled: {name}",name=registration.manifest.name));}
  if let Some(error)=&registration.error {return Some(crate::tr!("Required plugin is unavailable: {error}",error=error));}
  if !available_types(registration).any(|kind|kind.id==provider.type_id) {return Some(crate::tr!("The enabled plugin does not support this game type: {kind}",kind=provider.type_id));}
  None
}

pub fn text(id:&str,message:&str)->String { if plugin_api::official(id) {crate::i18n::gettext(message)} else {crate::i18n::plugin_gettext(id,message)} }
pub fn type_name(id: &str) -> String
{
  registry().read().ok().and_then(|registrations|registrations.iter().flat_map(|registration|registration.manifest.game_types.iter()).find(|kind|kind.id==id).map(|kind|text(kind.id.split(':').next().unwrap_or(""),&kind.name))).unwrap_or_else(||id.into())
}

fn validate(manifest: &Manifest, directory: &Path) -> Result<PathBuf, String>
{
  if manifest.protocol_major != plugin_api::MAJOR { return Err(crate::tr!("Unsupported plugin protocol")); }
  if manifest.id.len() > 128 || (!manifest.id.contains('.') || manifest.id.split('.').any(|part|part.is_empty() || !part.as_bytes()[0].is_ascii_alphanumeric())) || !manifest.id.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c,b'.'|b'_'|b'-')) { return Err(crate::tr!("Invalid plugin ID")); }
  if manifest.entry.is_empty() || Path::new(&manifest.entry).components().count() != 1 || manifest.entry.starts_with('.') { return Err(crate::tr!("Plugin entry must be a file in its package")); }
  let executable = directory.join(&manifest.entry);
  if std::fs::symlink_metadata(&executable).map_err(|e| e.to_string())?.file_type().is_symlink() { return Err(crate::tr!("Plugin entry cannot be a symlink")); }
  let executable = executable.canonicalize().map_err(|e| e.to_string())?;
  if !executable.starts_with(directory.canonicalize().map_err(|e| e.to_string())?) { return Err(crate::tr!("Plugin entry escapes its package")); }
  crate::util::executable(executable.to_str().ok_or_else(||crate::tr!("Invalid plugin path"))?)?;
  if manifest.game_types.len() > 32 || manifest.imports.len() > 32 || manifest.pages.len()>32 { return Err(crate::tr!("Too many plugin contributions")); }
  if manifest.resources.len()>512 {return Err(crate::tr!("Too many plugin contributions"));}
  let mut resource_ids=BTreeSet::new();
  for resource in &manifest.resources {
    if resource.id.is_empty() || resource.id.len()>128 || !resource.id.bytes().all(|c|c.is_ascii_alphanumeric() || matches!(c,b'_'|b'-'|b'.')) || matches!(resource.id.as_str(),"."|"..") || !resource_ids.insert(&resource.id)
      || !matches!(resource.source.as_str(),"lutris"|"github"|"direct"|"manual")
      || resource.executables.is_empty() || !resource.field.bytes().all(|c|c.is_ascii_alphanumeric() || c==b'_') || resource.field.is_empty()
      || resource.types.iter().any(|suffix|!manifest.game_types.iter().any(|kind|kind.id==format!("{}:{suffix}",manifest.id))) {
      return Err(crate::tr!("Invalid plugin resource"));
    }
  }
  semver::Version::parse(&manifest.version).map_err(|_|crate::tr!("Invalid plugin version"))?;
  if manifest.dependencies.len()>32 || manifest.services.len()>64 {return Err(crate::tr!("Too many plugin contributions"));}
  let mut dependencies=BTreeSet::new();
  for dependency in &manifest.dependencies {
    if dependency.id==manifest.id || !dependencies.insert(&dependency.id) || semver::VersionReq::parse(&dependency.version).is_err() {return Err(crate::tr!("Invalid plugin dependency"));}
  }
  if manifest.game_types.iter().any(|kind|kind.requires.iter().any(|id|!dependencies.contains(id))) {return Err(crate::tr!("Undeclared plugin dependency"));}
  let services:BTreeSet<_>=manifest.services.iter().collect();
  if services.len()!=manifest.services.len() || services.iter().any(|method|!method.starts_with("services.") || method.len()>128) {return Err(crate::tr!("Invalid plugin service"));}
  let mut ids = BTreeSet::new();
  for kind in &manifest.game_types {
    if !kind.id.starts_with(&format!("{}:",manifest.id)) || !ids.insert(&kind.id) || kind.name.len() > 256 || kind.fields.len() > 32 { return Err(crate::tr!("Invalid plugin game type")); }
  }
  for view in &manifest.imports {
    if !matches!(view.action.as_str(),"imports.scan") || view.fields.len() > 32 { return Err(crate::tr!("Unsupported UI action")); }
  }
  for field in manifest.imports.iter().flat_map(|v| &v.fields).chain(manifest.game_types.iter().flat_map(|t| &t.fields)).chain(manifest.pages.iter().flat_map(|p| &p.fields)) {
    if !matches!(field.scope.as_str(),"game"|"shared") {return Err(crate::tr!("Invalid plugin field"));}
    if field.kind=="select" {
      let ids: BTreeSet<_>=field.choices.iter().map(|choice|choice.id.as_str()).collect();
      if ids.is_empty() || ids.len()!=field.choices.len() || ids.len()>256 || (!field.default.is_null() && !field.default.as_str().is_some_and(|value|ids.contains(value))) {return Err(crate::tr!("Invalid plugin field"));}
    }
    if field.id=="external_id" && field.kind!="text" {return Err(crate::tr!("Invalid plugin field"));}
    if field.id.is_empty() || !field.id.bytes().all(|c| c.is_ascii_alphanumeric() || c==b'_') || !matches!(field.kind.as_str(),"text"|"directory"|"file"|"switch"|"checkbox"|"select") { return Err(crate::tr!("Invalid plugin field")); }
  }
  for (fields,actions) in manifest.pages.iter().map(|p|(&p.fields,&p.actions)).chain(manifest.game_types.iter().map(|t|(&t.fields,&t.actions))) {
    let mut ids=BTreeSet::new();
    if fields.len()>32 || actions.len()>32 {return Err(crate::tr!("Too many UI controls"));}
    for action in actions {if action.id.is_empty() || !ids.insert(&action.id) || !action.id.bytes().all(|c|c.is_ascii_alphanumeric() || c==b'_') {return Err(crate::tr!("Invalid action ID"));}}
  }
  Ok(executable)
}

fn handshake(registration: &Registration, context: &TaskContext) -> Result<Connection, String>
{
  let mut connection = Connection::start(&registration.executable, context)?;
  let home=std::env::var_os("HOME").map(PathBuf::from).ok_or_else(||crate::tr!("Missing HOME"))?;
  let mut directories=BTreeMap::new();
  for (name,variable,fallback) in [("config","XDG_CONFIG_HOME",".config"),("data","XDG_DATA_HOME",".local/share"),("cache","XDG_CACHE_HOME",".cache")] {
    let path=std::env::var_os(variable).map(PathBuf::from).filter(|p|p.is_absolute()).unwrap_or_else(||home.join(fallback)).join("rubbris/plugins").join(&registration.manifest.id);
    std::fs::create_dir_all(&path).map_err(|e|e.to_string())?;directories.insert(name,path);
  }
  let result = connection.call("plugin.initialize",json!({"protocol_major":plugin_api::MAJOR,"protocol_minor":0,"host_version":env!("CARGO_PKG_VERSION"),"directories":directories,"language":std::env::var("LANGUAGE").or_else(|_|std::env::var("LC_ALL")).or_else(|_|std::env::var("LANG")).unwrap_or_else(|_|"C".into())}),context,Duration::from_secs(10),|_,_|Err(crate::tr!("Host callback not available during initialization")))?;
  let manifest: Manifest = serde_json::from_value(result).map_err(|e| e.to_string())?;
  if serde_json::to_value(&manifest).map_err(|e| e.to_string())? != serde_json::to_value(&registration.manifest).map_err(|e| e.to_string())? { return Err(crate::tr!("Plugin handshake differs from package manifest")); }
  Ok(connection)
}

pub fn discover(data: &AppData, context: &TaskContext) -> Result<(), String>
{
  settings_changed(data.plugin_settings.clone());
  let executable = std::env::current_exe().map_err(|e|e.to_string())?;
  let bin = executable.parent().ok_or_else(||crate::tr!("Missing executable directory"))?;
  let mut candidates = vec![];
  let mut bundled = BTreeSet::new();
  for source in plugin_api::OFFICIAL_MANIFESTS {
    let manifest:Manifest=serde_json::from_str(source).map_err(|e|e.to_string())?;
    if bin.join(&manifest.entry).is_file() {
      bundled.insert(manifest.id.clone());
      candidates.push((manifest,bin.to_path_buf(),true));
    }
  }
  let home = std::env::var_os("HOME").map(PathBuf::from);
  let mut roots = vec![];
  if let Some(prefix) = bin.parent() { roots.push(prefix.join("share/rubbris/plugins")); }
  if let Some(path) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p|p.is_absolute()).or_else(||home.map(|p|p.join(".local/share"))) { roots.push(path.join("rubbris/plugins")); }
  for path in std::env::split_paths(&std::env::var_os("XDG_DATA_DIRS").unwrap_or_else(||"/usr/local/share:/usr/share".into())).filter(|p|p.is_absolute()) { roots.push(path.join("rubbris/plugins")); }
  let mut visited = BTreeSet::new();
  for root in roots {
    context.check()?;
    let Ok(root) = root.canonicalize() else {continue;}; if !visited.insert(root.clone()) {continue;}
    let Ok(entries) = std::fs::read_dir(root) else {continue;};
    for entry in entries.take(256).flatten() {
      let file = entry.path().join("manifest.json");
      if !file.metadata().is_ok_and(|m|m.len()<=512*1024) {continue;}
      let result = std::fs::read(&file).map_err(|e|e.to_string()).and_then(|bytes|serde_json::from_slice::<Manifest>(&bytes).map_err(|e|e.to_string()));
      match result {Ok(manifest)=> {
        // A portable/development build owns its adjacent official providers.
        // Installed copies must not disable that build's providers as duplicates.
        if bundled.contains(&manifest.id) {continue;}
        let official=plugin_api::official(&manifest.id) && entry.path().starts_with(bin.parent().unwrap_or(bin).join("share/rubbris/plugins")); candidates.push((manifest,entry.path(),official));
      },Err(error)=>context.log(format!("Plugin {}: {error}\n",file.display()))}
    }
  }
  let mut registrations = vec![];
  for (manifest,directory,official) in candidates {
    let enabled = data.plugin_enabled.get(&manifest.id).copied().unwrap_or(official && manifest.id==plugin_api::STEAM);
    match validate(&manifest,&directory) {
      Ok(executable)=> { if let Err(error)=crate::i18n::bind_plugin(&manifest.id,&directory.join("locale")) {context.log(format!("Plugin {}: {error}\n",manifest.id));} registrations.push(Registration {manifest,executable,enabled,error:None,dependency_errors:BTreeMap::new()}); },
      Err(error)=>context.log(format!("Plugin {}: {error}\n",manifest.id)),
    }
  }
  let mut counts=BTreeMap::new();for registration in &registrations {*counts.entry(registration.manifest.id.clone()).or_insert(0)+=1;}
  for registration in &mut registrations {
    if counts[&registration.manifest.id]>1 {registration.error=Some("Duplicate plugin ID; remove the conflicting package".into());}
  }
  // Dependencies are checked before executing any dependent plugin.
  let order=dependency_order(&registrations);
  for index in order {
    if !registrations[index].enabled || registrations[index].error.is_some() {continue;}
    if let Err(error)=check_dependencies(index,&registrations,&mut BTreeSet::new()) {registrations[index].error=Some(error);continue;}
    if let Err(error)=handshake(&registrations[index],context) {registrations[index].error=Some(error);}
  }
  let snapshot=registrations.clone();
  for (index,registration) in registrations.iter_mut().enumerate() {
    if registration.enabled && registration.error.is_none() && let Err(error)=check_dependencies(index,&snapshot,&mut BTreeSet::new()) {registration.error=Some(error);}
    for dependency in &registration.manifest.dependencies {
      if let Err(error)=dependency_status(dependency,&snapshot,&mut BTreeSet::new()) {registration.dependency_errors.insert(dependency.id.clone(),error);}
    }
  }
  *registry().write().map_err(|e|e.to_string())?=registrations;Ok(())
}

fn provider(id: &str) -> Result<Registration,String>
{
  registrations().into_iter().find(|r|r.manifest.id==id && r.enabled && r.error.is_none()).ok_or_else(||crate::tr!("Plugin unavailable: {id}",id=id))
}

fn dependency_order(registrations:&[Registration])->Vec<usize>
{
  fn visit(index:usize,registrations:&[Registration],seen:&mut BTreeSet<usize>,order:&mut Vec<usize>) {
    if !seen.insert(index) {return;}
    for dependency in registrations[index].manifest.dependencies.iter().filter(|d|!d.optional) {
      if let Some(next)=registrations.iter().position(|r|r.manifest.id==dependency.id) {visit(next,registrations,seen,order);}
    }
    order.push(index);
  }
  let mut order=vec![];let mut seen=BTreeSet::new();for index in 0..registrations.len() {visit(index,registrations,&mut seen,&mut order);}order
}

fn dependency_status(dependency:&plugin_api::Dependency,registrations:&[Registration],visiting:&mut BTreeSet<String>)->Result<(),String>
{
  let index=registrations.iter().position(|r|r.manifest.id==dependency.id).ok_or_else(||crate::tr!("Missing plugin dependency: {id}",id=dependency.id))?;
  let target=&registrations[index];
  if !target.enabled || target.error.is_some() {return Err(crate::tr!("Plugin dependency unavailable: {id}",id=dependency.id));}
  if !plugin_api::dependency_compatible(dependency,&target.manifest) {return Err(crate::tr!("Plugin dependency version or service mismatch: {id}",id=dependency.id));}
  check_dependencies(index,registrations,visiting)
}

fn check_dependencies(index:usize,registrations:&[Registration],visiting:&mut BTreeSet<String>)->Result<(),String>
{
  let registration=&registrations[index];
  if !visiting.insert(registration.manifest.id.clone()) {return Err(crate::tr!("Plugin dependency cycle: {id}",id=registration.manifest.id));}
  let result=registration.manifest.dependencies.iter().filter(|d|!d.optional).try_for_each(|dependency|dependency_status(dependency,registrations,visiting));
  visiting.remove(&registration.manifest.id);result
}

fn callback(registration:&Registration,method:&str,params:Value,context:&TaskContext)->Result<Value,String>
{
  callback_chain(registration,method,params,context,std::slice::from_ref(&registration.manifest.id))
}

fn callback_chain(registration:&Registration,method:&str,params:Value,context:&TaskContext,chain:&[String])->Result<Value,String>
{
  if method=="host.plugins.call" {
    let id=params["plugin_id"].as_str().ok_or_else(||crate::tr!("Invalid plugin dependency"))?;
    let method=params["method"].as_str().ok_or_else(||crate::tr!("Invalid plugin service"))?;
    let dependency=registration.manifest.dependencies.iter().find(|d|d.id==id).ok_or_else(||crate::tr!("Undeclared plugin dependency"))?;
    if chain.len()>=8 || chain.iter().any(|ancestor|ancestor==id) {return Err(crate::tr!("Plugin dependency cycle: {id}",id=id));}
    let target=provider(id)?;
    if !plugin_api::dependency_compatible(dependency,&target.manifest) || !dependency.services.iter().any(|service|service==method) || !target.manifest.services.iter().any(|service|service==method) {return Err(crate::tr!("Plugin dependency version or service mismatch: {id}",id=id));}
    let mut connection=handshake(&target,context)?;let mut chain=chain.to_vec();chain.push(id.into());
    let mut parameters=params.get("params").cloned().unwrap_or(Value::Null);
    if method=="services.libretro.prepare" {
      let nested=parameters.get("data").is_some();
      let data=if nested {parameters["data"].clone()} else {parameters.clone()};
      let effective=effective_provider(&plugin_api::ProviderGame {plugin_id:id.into(),type_id:format!("{id}:libretro"),schema:1,data,..Default::default()})?;
      if nested {parameters["data"]=effective.data;} else {parameters=effective.data;}
    }
    return connection.call(method,parameters,context,Duration::from_secs(60),|method,params|callback_chain(&target,method,params,context,&chain));
  }
  if method=="host.resources.download" && registration.manifest.capabilities.iter().any(|c|c=="resources") {
    let base=std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p|p.is_absolute()).or_else(||std::env::var_os("HOME").map(|p|PathBuf::from(p).join(".cache"))).ok_or_else(||crate::tr!("Missing cache directory"))?.join("rubbris/plugins").join(&registration.manifest.id);
    std::fs::create_dir_all(&base).map_err(|e|e.to_string())?;
    let directory=tempfile::Builder::new().prefix("resource-").tempdir_in(&base).map_err(|e|e.to_string())?;
    let target=directory.path().join("download");
    let sha256=crate::net::download(params["url"].as_str().ok_or_else(||crate::tr!("Missing URL"))?,&target,params["sha256"].as_str(),context)?;
    let path=directory.keep().join("download");return Ok(json!({"path":path,"sha256":sha256}));
  }
  Err(crate::tr!("Unsupported host callback or undeclared capability"))
}

pub fn import(id:String,settings:Value)->TaskHandle
{
  task::spawn(move |context| {
    let registration=provider(&id)?;
    if !registration.manifest.capabilities.iter().any(|c|c=="imports") {return Err(crate::tr!("Plugin does not provide imports"));}
    let mut connection=handshake(&registration,&context)?;
    let mut games=vec![];let mut offset=0u64;
    loop {
      let result=connection.call("imports.scan",json!({"settings":settings,"offset":offset}),&context,Duration::from_secs(600),|method,params|callback(&registration,method,params,&context))?;
      let mut page:Vec<LibraryGame>=serde_json::from_value(result["games"].clone()).map_err(|e|e.to_string())?;
      if page.len()>256 || games.len()+page.len()>100_000 {return Err(crate::tr!("Plugin import exceeds limit"));}
      for game in &mut page {
        let data=game.settings.provider.as_ref().ok_or_else(||crate::tr!("Missing game provider"))?;
        if data.plugin_id!=id || data.external_id.is_empty() || !data.data.is_object() || !game_types().iter().any(|t|t.id==data.type_id) {return Err(crate::tr!("Invalid game provider identity"));}
        game.settings.runner=data.type_id.clone();game.settings.managed_directory.clear();game.settings.game_id.clear();
      }
      games.extend(page);
      let Some(next)=result["next_offset"].as_u64() else {break;};if next<=offset {return Err(crate::tr!("Invalid plugin pagination"));}offset=next;
    }
    let count=games.len();context.events.send(TaskEvent::Library(games)).map_err(|e|e.to_string())?;
    Ok(crate::tr!("Imported {count} games",count=count))
  })
}

pub fn launch(settings:&GameSettings,context:&TaskContext)->Result<String,String>
{
  let mut settings=launch_settings(settings)?;
  if let Some(provider)=&settings.provider {settings.provider=Some(effective_provider(provider)?);}
  let settings=&settings;
  let game=settings.provider.as_ref().ok_or_else(||crate::tr!("Missing provider"))?;
  let registration=provider(&game.plugin_id)?;
  if !registration.manifest.capabilities.iter().any(|c|c=="launch") {return Err(crate::tr!("Plugin does not provide launch"));}
  if !game_types().iter().any(|kind|kind.id==game.type_id) {return Err(crate::tr!("Unregistered plugin game type"));}
  let mut connection=handshake(&registration,context)?;
  let validation=connection.call("games.validate",json!({"game":{"settings":settings}}),context,Duration::from_secs(10),|method,params|callback(&registration,method,params,context))?;
  if validation["valid"]!=true {return Err(crate::tr!("Plugin rejected game configuration"));}
  let value=connection.call("launch.prepare",json!({"provider":game}),context,Duration::from_secs(10),|method,params|callback(&registration,method,params,context))?;
  let mut plan:LaunchPlan=serde_json::from_value(value).map_err(|e|e.to_string())?;
  if plan.executable.to_ascii_lowercase().ends_with(".appimage") {plan.environment.insert("APPIMAGE_EXTRACT_AND_RUN".into(),"1".into());}
  drop(connection);
  context.check()?;
  let program=crate::util::executable(&plan.executable)?;
  if plan.mode=="managed" {
    if !plan.can_stop || !plan.tracking_available {return Err(crate::tr!("Managed sessions require host stopping and tracking"));}
    let spec=crate::game::prepare_plugin(crate::types::LaunchSpec {executable:program,arguments:plan.arguments,environment:plan.environment,working_directory:plan.working_directory.map(PathBuf::from),execution:settings.execution.clone()},settings)?;
    return crate::process::run(spec,context.clone());
  }
  if plan.mode!="delegated" || plan.can_stop || plan.tracking_available {return Err(crate::tr!("Unsupported session lifecycle"));}
  use std::{os::unix::process::CommandExt,process::{Command,Stdio}};
  let mut command=Command::new(program);command.args(plan.arguments).envs(plan.environment).process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
  if let Some(directory)=plan.working_directory {command.current_dir(directory);}
  let mut child=command.spawn().map_err(|e|e.to_string())?;
  std::thread::spawn(move||{let _=child.wait();});
  Ok(crate::tr!("Launch request sent to {name}",name=registration.manifest.name))
}

pub fn configure_game(settings: GameSettings) -> TaskHandle
{
  task::spawn(move |context| {
    let game=effective_provider(settings.provider.as_ref().ok_or_else(||crate::tr!("Missing provider"))?)?;
    let registration=provider(&game.plugin_id)?;
    let mut connection=handshake(&registration,&context)?;
    let result=connection.call("launch.prepare",json!({"provider":game}),&context,Duration::from_secs(60),|method,params|callback(&registration,method,params,&context))?;
    let plan:LaunchPlan=serde_json::from_value(result).map_err(|error|error.to_string())?;
    let plan=rubbris::plugin_sdk::configuration_plan(&game.type_id,&plan)?;
    drop(connection);
    crate::process::run(crate::types::LaunchSpec {executable:PathBuf::from(plan.executable),arguments:plan.arguments,working_directory:plan.working_directory.map(PathBuf::from),environment:plan.environment,execution:Default::default()},context)
  })
}

pub fn ensure_id(settings:&mut GameSettings)
{
  if settings.game_id.is_empty() {use std::time::{SystemTime,UNIX_EPOCH};static SEQ:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);settings.game_id=format!("game-{}-{}-{}",SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos(),std::process::id(),SEQ.fetch_add(1,std::sync::atomic::Ordering::Relaxed));}
}

pub fn actions(type_id:&str)->Vec<plugin_api::Action> {game_types().into_iter().find(|kind|kind.id==type_id).map(|kind|kind.actions).unwrap_or_default()}

pub fn action(id:String,view_id:String,action_id:String,settings:Value,game:Option<LibraryGame>)->TaskHandle
{
  task::spawn(move|context| {
    let registration=provider(&id)?;
    let declared=if let Some(game)=&game {
      let provider=game.settings.provider.as_ref().ok_or_else(||crate::tr!("Missing game provider"))?;
      if provider.plugin_id!=id {return Err(crate::tr!("Game belongs to another provider"));}
      game_types().iter().find(|kind|kind.id==provider.type_id).is_some_and(|kind|kind.actions.iter().any(|action|action.id==action_id))
    } else {registration.manifest.pages.iter().find(|page|page.id==view_id).is_some_and(|page|page.actions.iter().any(|action|action.id==action_id))};
    if !declared {return Err(crate::tr!("Undeclared plugin action"));}
    let mut connection=handshake(&registration,&context)?;
    let result=connection.call("ui.event",json!({"view_id":view_id,"action_id":action_id,"settings":settings,"game":game}),&context,Duration::from_secs(600),|method,params|callback(&registration,method,params,&context))?;
    if let Some(log)=result.get("log").and_then(Value::as_str) {context.log(log.into());}
    Ok(result.get("message").and_then(Value::as_str).unwrap_or("Plugin action completed").into())
  })
}
