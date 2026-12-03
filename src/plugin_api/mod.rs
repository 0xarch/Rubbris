use std::{collections::BTreeMap, io::{BufRead, Read, Write}};
use serde::{Serialize, Deserialize};
use serde_json::Value;

pub const MAJOR: u32 = 1;
pub const MAX_FRAME: usize = 8 * 1024 * 1024;
pub const STEAM: &str = "org.rubbris.steam";
pub const STEAM_TYPE: &str = "org.rubbris.steam:steam";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest
{
  pub id: String,
  pub name: String,
  pub version: String,
  pub protocol_major: u32,
  pub protocol_minor: u32,
  pub entry: String,
  pub capabilities: Vec<String>,
  pub game_types: Vec<GameType>,
  #[serde(default)] pub dependencies: Vec<Dependency>,
  #[serde(default)] pub services: Vec<String>,
  #[serde(default)] pub imports: Vec<ImportView>,
  #[serde(default)] pub access: Vec<String>,
  #[serde(default)] pub pages: Vec<Page>,
  #[serde(default)] pub resources: Vec<Resource>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resource
{
  pub id: String,
  pub title: String,
  pub source: String,
  #[serde(default)] pub runner: String,
  #[serde(default)] pub repository: String,
  #[serde(default)] pub url: String,
  #[serde(default)] pub version: String,
  #[serde(default)] pub asset_filters: Vec<String>,
  #[serde(default)] pub architectures: Vec<String>,
  #[serde(default)] pub executables: Vec<String>,
  #[serde(default)] pub types: Vec<String>,
  #[serde(default = "resource_field")] pub field: String,
  #[serde(default)] pub website: String,
  #[serde(default)] pub description: String,
}

fn resource_field() -> String { "emulator".into() }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameType
{
  pub id: String,
  pub name: String,
  pub icon: String,
  #[serde(default)] pub settings_key:String,
  #[serde(default)] pub requires: Vec<String>,
  #[serde(default)] pub fields: Vec<Field>,
  #[serde(default)] pub actions: Vec<Action>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportView
{
  pub id: String,
  pub title: String,
  pub description: String,
  pub action: String,
  pub fields: Vec<Field>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field
{
  pub id: String,
  pub title: String,
  pub kind: String,
  #[serde(default)] pub placeholder: String,
  #[serde(default)] pub default: Value,
  #[serde(default)] pub choices: Vec<Choice>,
  #[serde(default = "field_scope")] pub scope:String,
}

fn field_scope()->String {"game".into()}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice
{
  pub id: String,
  pub title: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page
{
  pub id: String,
  pub title: String,
  #[serde(default)] pub description: String,
  #[serde(default)] pub fields: Vec<Field>,
  #[serde(default)] pub actions: Vec<Action>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action
{
  pub id: String,
  pub title: String,
  #[serde(default)] pub destructive: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderGame
{
  pub plugin_id: String,
  pub type_id: String,
  pub external_id: String,
  pub schema: u32,
  pub data: Value,
  pub override_shared: bool,
  pub override_launch: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaunchPlan
{
  pub executable: String,
  pub arguments: Vec<String>,
  pub working_directory: Option<String>,
  pub environment: BTreeMap<String, String>,
  pub mode: String,
  pub can_stop: bool,
  pub tracking_available: bool,
}

pub fn read_frame(reader: &mut impl BufRead) -> Result<Option<Value>, String>
{
  let mut length = None;
  let mut header_size = 0;
  loop
  {
    let mut line = Vec::new();
    let count = reader.take(1025).read_until(b'\n', &mut line).map_err(|e| e.to_string())?;
    if count == 0 && header_size == 0 { return Ok(None); }
    header_size += count;
    if count == 0 || header_size > 4096 || count > 1024 { return Err(crate::tr!("Invalid RPC header")); }
    if line == b"\r\n" || line == b"\n" { break; }
    let line = std::str::from_utf8(&line).map_err(|e| e.to_string())?.trim();
    let Some((key, value)) = line.split_once(':') else { return Err(crate::tr!("Invalid RPC header")); };
    if key.eq_ignore_ascii_case("Content-Length")
    {
      if length.is_some() { return Err(crate::tr!("Duplicate Content-Length")); }
      length = Some(value.trim().parse::<usize>().map_err(|e| e.to_string())?);
    }
  }
  let length = length.filter(|n| *n > 0 && *n <= MAX_FRAME).ok_or_else(||crate::tr!("Invalid RPC frame length"))?;
  let mut body = vec![0; length]; reader.read_exact(&mut body).map_err(|e| e.to_string())?;
  let value: Value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
  if value.get("jsonrpc").and_then(Value::as_str) != Some("2.0") || !value.is_object() { return Err(crate::tr!("Invalid JSON-RPC message")); }
  Ok(Some(value))
}

pub fn write_frame(writer: &mut impl Write, value: &Value) -> Result<(), String>
{
  let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
  if bytes.len() > MAX_FRAME { return Err(crate::tr!("RPC frame exceeds limit; paginate the result")); }
  write!(writer, "Content-Length: {}\r\n\r\n", bytes.len()).map_err(|e| e.to_string())?;
  writer.write_all(&bytes).and_then(|_| writer.flush()).map_err(|e| e.to_string())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dependency
{
  pub id: String,
  pub version: String,
  #[serde(default)] pub optional: bool,
  #[serde(default)] pub services: Vec<String>,
}

pub fn dependency_compatible(dependency:&Dependency, target:&Manifest)->bool
{
  dependency.id==target.id
    && semver::VersionReq::parse(&dependency.version).ok().zip(semver::Version::parse(&target.version).ok()).is_some_and(|(requirement,version)|requirement.matches(&version))
    && dependency.services.iter().all(|service|target.services.contains(service))
}

pub const OFFICIAL_MANIFESTS: &[&str] = include!(concat!(env!("OUT_DIR"), "/official_plugins.rs"));
pub fn official(id:&str)->bool
{
  static IDS: std::sync::OnceLock<std::collections::BTreeSet<String>> = std::sync::OnceLock::new();
  IDS.get_or_init(||OFFICIAL_MANIFESTS.iter().filter_map(|source|serde_json::from_str::<Manifest>(source).ok().map(|manifest|manifest.id)).collect()).contains(id)
}
