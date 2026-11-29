use adw::prelude::*;
use crate::types::LaunchTools;

#[derive(Clone)]
pub struct ToolControls
{
  pub widget: gtk::Box,
  mangohud: gtk::CheckButton,
  dlsym: gtk::CheckButton,
  config: gtk::Entry,
  gamescope: gtk::CheckButton,
  game_resolution: gtk::Entry,
  output_resolution: gtk::Entry,
  mode: gtk::ComboBoxText,
  fps: gtk::Entry,
  fsr: gtk::Entry,
  hdr: gtk::CheckButton,
  grab: gtk::CheckButton,
  flags: gtk::Entry,
  gamemode: gtk::CheckButton,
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
    let mangohud = gtk::CheckButton::with_label("MangoHud（与 Gamescope 同用时采用 MangoApp）");
    let dlsym = gtk::CheckButton::with_label("MangoHud OpenGL DLSYM 支持（单独使用 MangoHud 时）");
    let config = super::entry("MangoHud 配置（可选，例如 fps,cpu_stats,gpu_stats）");
    let gamescope = gtk::CheckButton::with_label("Gamescope（需系统已安装）");
    let game_resolution = super::entry("游戏分辨率（可选，例如 1280x720）");
    let output_resolution = super::entry("输出分辨率（可选，例如 1920x1080）");
    let mode = gtk::ComboBoxText::new();
    for (id, label) in [("", "Gamescope 窗口模式：窗口"), ("-f", "Gamescope 窗口模式：全屏"), ("-b", "Gamescope 窗口模式：无边框")]
    { mode.append(Some(id), label); }
    mode.set_active_id(Some(""));
    let fps = super::entry("Gamescope 帧率上限（可选，0 为不限）");
    let fsr = super::entry("Gamescope FSR 锐度（留空关闭，0–20；0 最锐利）");
    let hdr = gtk::CheckButton::with_label("Gamescope HDR（需显示器与桌面支持）");
    let grab = gtk::CheckButton::with_label("Gamescope 强制捕获鼠标");
    let flags = super::entry("Gamescope 附加参数（支持引号，不含 -- 分隔符）");
    let gamemode = gtk::CheckButton::with_label("GameMode（需系统已安装 gamemoderun 与服务）");
    let mangohud_program = super::entry("自定义 mangohud 程序（留空查找 PATH）");
    let mangoapp_program = super::entry("自定义 mangoapp 程序（留空查找 PATH，文件名须为 mangoapp）");
    let gamescope_program = super::entry("自定义 gamescope 程序（留空查找 PATH）");
    let gamemode_program = super::entry("自定义 gamemoderun 程序（留空查找 PATH）");
    let mango = super::widgets::group("MangoHud", "与 Gamescope 同用时采用 MangoApp。");
    mango.add(&super::widgets::toggle("显示游戏性能叠加层", &mangohud));
    mango.add(&super::widgets::toggle("OpenGL DLSYM 支持", &dlsym)); mango.add(&super::field("叠加层配置", &config)); layout.append(&mango);
    let scope = super::widgets::group("Gamescope", "在独立合成器中运行游戏，需系统已安装工具。");
    scope.add(&super::widgets::toggle("启用 Gamescope", &gamescope));
    for (label, input) in [("游戏分辨率", game_resolution.upcast_ref::<gtk::Widget>()), ("输出分辨率", output_resolution.upcast_ref()),
      ("窗口模式", mode.upcast_ref()), ("帧率上限", fps.upcast_ref()), ("FSR 锐度", fsr.upcast_ref()), ("附加参数", flags.upcast_ref())]
    { scope.add(&super::field(label, input)); }
    scope.add(&super::widgets::toggle("HDR 输出", &hdr)); scope.add(&super::widgets::toggle("强制捕获鼠标", &grab)); layout.append(&scope);
    let performance = super::widgets::group("性能", "GameMode 需要系统服务支持。"); performance.add(&super::widgets::toggle("启用 GameMode", &gamemode)); layout.append(&performance);
    let paths = super::widgets::group("工具程序", "留空时从 PATH 查找；仅影响当前游戏。");
    for (label, entry) in [("MangoHud", &mangohud_program), ("MangoApp", &mangoapp_program), ("Gamescope", &gamescope_program), ("GameMode", &gamemode_program)]
    { paths.add(&super::field(label, entry)); }
    layout.append(&paths);
    let widget = layout;
    let controls = Self { widget, mangohud, dlsym, config, gamescope, game_resolution, output_resolution, mode, fps, fsr,
      hdr, grab, flags, gamemode, mangohud_program, mangoapp_program, gamescope_program, gamemode_program };
    let dependent: Vec<gtk::Widget> = vec![controls.game_resolution.clone().upcast(), controls.output_resolution.clone().upcast(),
      controls.mode.clone().upcast(), controls.fps.clone().upcast(), controls.fsr.clone().upcast(),
      controls.hdr.clone().upcast(), controls.grab.clone().upcast(), controls.flags.clone().upcast()];
    for widget in &dependent { widget.set_sensitive(false); }
    controls.gamescope.connect_toggled(move |toggle| {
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
