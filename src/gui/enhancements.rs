use adw::prelude::*;
use crate::types::LaunchTools;

#[derive(Clone)]
pub struct ToolControls
{
  pub widget: gtk::Box,
  mangohud: gtk::Switch,
  dlsym: gtk::Switch,
  config: gtk::Entry,
  gamescope: gtk::Switch,
  game_resolution: gtk::Entry,
  output_resolution: gtk::Entry,
  mode: gtk::ComboBoxText,
  fps: gtk::Entry,
  fsr: gtk::Entry,
  hdr: gtk::Switch,
  grab: gtk::Switch,
  flags: gtk::Entry,
  gamemode: gtk::Switch,
  mangohud_program: gtk::Entry,
  mangoapp_program: gtk::Entry,
  gamescope_program: gtk::Entry,
  gamemode_program: gtk::Entry,
}

impl ToolControls
{
  pub fn new() -> Self
  {
    let layout = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let mangohud = gtk::Switch::new();
    let dlsym = gtk::Switch::new();
    let config = super::entry("fps,cpu_stats,gpu_stats");
    let gamescope = gtk::Switch::new();
    let game_resolution = super::entry("1280x720");
    let output_resolution = super::entry("1920x1080");
    let mode = gtk::ComboBoxText::new();
    for (id, label) in [("", crate::tr!("Windowed").as_str()), ("-f", crate::tr!("Fullscreen").as_str()), ("-b", crate::tr!("Borderless").as_str())]
    { mode.append(Some(id), label); }
    mode.set_active_id(Some(""));
    let fps = super::entry(crate::tr!("0 for unlimited").as_str());
    let fsr = super::entry(crate::tr!("0–20, blank to disable").as_str());
    let hdr = gtk::Switch::new();
    let grab = gtk::Switch::new();
    let flags = super::entry(crate::tr!("Omit the -- separator").as_str());
    let gamemode = gtk::Switch::new();
    let mangohud_program = super::entry("mangohud");
    let mangoapp_program = super::entry("mangoapp");
    let gamescope_program = super::entry("gamescope");
    let gamemode_program = super::entry("gamemoderun");
    let mango = super::widgets::group(crate::tr!("MangoHud").as_str(), crate::tr!("Uses MangoApp when combined with Gamescope.").as_str());
    mango.add(&super::widgets::toggle(crate::tr!("Show performance overlay").as_str(), &mangohud));
    mango.add(&super::widgets::toggle(crate::tr!("OpenGL DLSYM without Gamescope").as_str(), &dlsym)); mango.add(&super::field(crate::tr!("Overlay configuration").as_str(), &config)); layout.append(&mango);
    let scope = super::widgets::group(crate::tr!("Gamescope").as_str(), "");
    scope.add(&super::widgets::toggle(crate::tr!("Enable Gamescope").as_str(), &gamescope));
    for (label, input) in [(crate::tr!("Game resolution").as_str(), game_resolution.upcast_ref::<gtk::Widget>()), (crate::tr!("Output resolution").as_str(), output_resolution.upcast_ref()),
      (crate::tr!("Window mode").as_str(), mode.upcast_ref()), (crate::tr!("Frame limit").as_str(), fps.upcast_ref()), (crate::tr!("FSR sharpness").as_str(), fsr.upcast_ref()), (crate::tr!("Additional arguments").as_str(), flags.upcast_ref())]
    { scope.add(&super::field(label, input)); }
    scope.add(&super::widgets::toggle(crate::tr!("HDR output").as_str(), &hdr)); scope.add(&super::widgets::toggle(crate::tr!("Force mouse grab").as_str(), &grab)); layout.append(&scope);
    let performance = super::widgets::group(crate::tr!("Performance").as_str(), ""); performance.add(&super::widgets::toggle(crate::tr!("Enable GameMode").as_str(), &gamemode)); layout.append(&performance);
    let paths = super::widgets::group(crate::tr!("Tool executables").as_str(), crate::tr!("Leave blank to search PATH.").as_str());
    for (label, entry) in [(crate::tr!("MangoHud").as_str(), &mangohud_program), (crate::tr!("MangoApp").as_str(), &mangoapp_program), (crate::tr!("Gamescope").as_str(), &gamescope_program), (crate::tr!("GameMode").as_str(), &gamemode_program)]
    { paths.add(&super::field(label, entry)); }
    layout.append(&paths);
    let widget = layout;
    let controls = Self { widget, mangohud, dlsym, config, gamescope, game_resolution, output_resolution, mode, fps, fsr,
      hdr, grab, flags, gamemode, mangohud_program, mangoapp_program, gamescope_program, gamemode_program };
    let dependent: Vec<gtk::Widget> = vec![controls.game_resolution.clone().upcast(), controls.output_resolution.clone().upcast(),
      controls.mode.clone().upcast(), controls.fps.clone().upcast(), controls.fsr.clone().upcast(),
      controls.hdr.clone().upcast(), controls.grab.clone().upcast(), controls.flags.clone().upcast()];
    for widget in &dependent { widget.set_sensitive(false); }
    controls.gamescope.connect_active_notify(move |toggle| {
      for widget in &dependent { widget.set_sensitive(toggle.is_active()); }
    });
    controls
  }

  pub fn load(&self, settings: &LaunchTools)
  {
    self.mangohud.set_active(settings.mangohud); self.dlsym.set_active(settings.mangohud_dlsym);
    self.config.set_text(&settings.mangohud_config); self.gamescope.set_active(settings.gamescope);
    self.game_resolution.set_text(&settings.game_resolution); self.output_resolution.set_text(&settings.output_resolution);
    self.mode.set_active_id(Some(&settings.window_mode)); self.fps.set_text(&settings.fps); self.fsr.set_text(&settings.fsr_sharpness);
    self.hdr.set_active(settings.hdr); self.grab.set_active(settings.grab_cursor); self.flags.set_text(&settings.gamescope_flags);
    self.gamemode.set_active(settings.gamemode); self.mangohud_program.set_text(&settings.mangohud_program);
    self.mangoapp_program.set_text(&settings.mangoapp_program); self.gamescope_program.set_text(&settings.gamescope_program);
    self.gamemode_program.set_text(&settings.gamemode_program);
  }

  pub fn settings(&self) -> LaunchTools
  {
    LaunchTools {
      mangohud: self.mangohud.is_active(), mangohud_dlsym: self.dlsym.is_active(), mangohud_config: self.config.text().into(),
      gamescope: self.gamescope.is_active(), game_resolution: self.game_resolution.text().into(), output_resolution: self.output_resolution.text().into(),
      window_mode: self.mode.active_id().map(|s| s.to_string()).unwrap_or_default(), fps: self.fps.text().into(), fsr_sharpness: self.fsr.text().into(),
      hdr: self.hdr.is_active(), grab_cursor: self.grab.is_active(), gamescope_flags: self.flags.text().into(), gamemode: self.gamemode.is_active(),
      mangohud_program: self.mangohud_program.text().into(), mangoapp_program: self.mangoapp_program.text().into(),
      gamescope_program: self.gamescope_program.text().into(), gamemode_program: self.gamemode_program.text().into(),
    }
  }
}
