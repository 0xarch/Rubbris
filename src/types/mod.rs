use std::{collections::BTreeMap, path::PathBuf};

#[derive(Clone, Debug, Default)]
pub struct LaunchSpec
{
  pub executable: PathBuf,
  pub arguments: Vec<String>,
  pub working_directory: Option<PathBuf>,
  pub environment: BTreeMap<String, String>,
  pub execution: ExecutionOptions,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GameSettings
{
  pub game_id: String,
  pub provider: Option<crate::plugin_api::ProviderGame>,
  pub managed_directory: String,
  pub source: String,
  pub favorite: bool,
  pub categories: Vec<String>,
  pub steam_app_id: String,
  pub runner: String,
  pub executable: String,
  pub arguments: String,
  pub working_directory: String,
  pub wine: String,
  pub custom_wine: String,
  pub runtime_directory: String,
  pub prefix: String,
  pub arch: String,
  pub icon_path: String,
  pub banner_path: String,
  pub full_icon_card: bool,
  pub playtime_seconds: u64,
  pub environment: BTreeMap<String, String>,
  pub notes: Vec<String>,
  pub wine_options: WineOptions,
  pub tools: LaunchTools,
  pub execution: ExecutionOptions,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct LibraryGame
{
  pub name: String,
  pub settings: GameSettings,
  pub error: Option<String>,
}

#[derive(Debug)]
pub enum TaskEvent
{
  GameDraft(Box<LibraryGame>),
  ManagedCreated(PathBuf),
  ManagedRemoved(usize),
  ProcessStarted,
  ProcessStopped,
  Loaded(Box<AppData>),
  Saved(String),
  Log(String),
  Library(Vec<LibraryGame>),
  Catalog(Vec<ComponentRelease>),
  LocalRunners(Vec<LocalRunner>),
  Installed { kind: String, path: PathBuf },
  Progress { label: String, current: u64, total: Option<u64> },
  Finished(Result<String, String>),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct ComponentRelease
{
  pub name: String,
  pub version: String,
  pub url: String,
  pub sha256: Option<String>,
  pub kind: String,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LaunchTools
{
  pub mangohud: bool,
  pub mangohud_dlsym: bool,
  pub mangohud_config: String,
  pub gamescope: bool,
  pub game_resolution: String,
  pub output_resolution: String,
  pub window_mode: String,
  pub fps: String,
  pub fsr_sharpness: String,
  pub hdr: bool,
  pub grab_cursor: bool,
  pub gamescope_flags: String,
  pub gamemode: bool,
  pub mangohud_program: String,
  pub mangoapp_program: String,
  pub gamescope_program: String,
  pub gamemode_program: String,
}

/// Runner identifiers supported by the Rust launch pipeline.
pub const RUNNERS: [(&str, &str); 2] = [("linux", crate::mark!("Native application")), ("wine", crate::mark!("Wine games"))];

pub fn supports_runner(runner: &str) -> bool
{
  RUNNERS.iter().any(|(id, _)| *id == runner)
}

#[derive(Debug)]
pub enum AppEvent
{
  ShowWindow(Option<String>),
  LaunchGame {id:String,token:Option<String>},
  StopTask,
  Quit,
  TrayChanged(String),
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AppData
{
  pub categories: Vec<String>,
  pub games: Vec<LibraryGame>,
  pub defaults: GameSettings,
  pub database: String,
  pub config: String,
  pub runners: String,
  pub steam_root: String,
  pub plugin_settings: BTreeMap<String, serde_json::Value>,
  pub plugin_enabled: BTreeMap<String, bool>,
  pub component_root: String,
  pub close_to_tray: bool,
  pub double_click_launch: bool,
  pub show_game_type: bool,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExecutionOptions
{
  pub prefix_command: String,
  pub terminal: bool,
  pub terminal_app: String,
  pub single_cpu: bool,
  pub limit_cpu_count: String,
  pub locale: String,
  pub pulse_latency: bool,
  pub sdl_gamecontrollerconfig: String,
  pub sdl_video_fullscreen: String,
  pub ld_preload: String,
  pub ld_library_path: String,
  pub prelaunch_command: String,
  pub prelaunch_wait: bool,
  pub postexit_command: String,
  pub include_processes: String,
  pub exclude_processes: String,
  pub killswitch: String,
  pub disable_runtime: bool,
  pub prefer_system_libs: bool,
  pub use_sniper_runtime: bool,
  pub sniper_program: String,
  pub gpu: String,
  pub manual_command: String,
  pub disable_screen_saver: bool,
  pub antimicro_config: String,
  pub display: String,
  pub resolution: String,
  pub reset_desktop: bool,
  pub use_us_layout: bool,
  pub disable_compositor: bool,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WineOptions
{
  /// wine or umu; UMU is the supported entry point for Proton.
  pub mode: String,
  pub umu_program: String,
  pub proton_path: String,
  pub game_id: String,
  pub store: String,
  pub proton_verb: String,
  pub allow_prefix_conversion: bool,
  pub debug: String,
  pub esync: Option<bool>,
  pub fsync: Option<bool>,
  pub fsr: Option<bool>,
  pub large_address_aware: Option<bool>,
  pub dll_overrides: BTreeMap<String, String>,
  pub wayland: bool,
  pub hdr: bool,
  pub battleye_runtime: String,
  pub eac_runtime: String,
  pub service: String,
  pub appid: String,
  pub client_exe: String,
  pub system_winetricks: bool,
  pub debug_inherit: bool,
  pub debug_enabled: bool,
  pub battleye: Option<bool>,
  pub eac: Option<bool>,
  pub dxvk: Option<bool>,
  pub vkd3d: Option<bool>,
  pub dxvk_nvapi: Option<bool>,
  pub d3d_extras: Option<bool>,
  pub dgvoodoo2: Option<bool>,
  pub registry: BTreeMap<String, String>,
  pub versions: BTreeMap<String, String>,
  pub components: BTreeMap<String, String>,
  // Taken from the current application preferences for each launch.
  #[serde(skip)]
  pub component_root: String,
}

#[derive(Clone, Debug)]
pub struct LocalRunner
{
  pub name: String,
  pub kind: String,
  pub path: PathBuf,
  pub source: String,
}
