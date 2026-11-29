use std::{cell::{Cell, RefCell}, rc::Rc};
use adw::prelude::*;
use crate::types::{LocalRunner, WineOptions};

#[derive(Clone)]
pub struct WineControls
{
  pub widget: gtk::Box,
  pub scan: gtk::Button,
  mode: gtk::ComboBoxText,
  versions: gtk::ComboBoxText,
  discovered: Rc<RefCell<Vec<LocalRunner>>>,
  loading: Rc<Cell<bool>>,
  wine: gtk::Entry,
  umu: gtk::Entry,
  proton: gtk::Entry,
  game_id: gtk::Entry,
  store: gtk::Entry,
  verb: gtk::ComboBoxText,
  conversion: gtk::CheckButton,
  debug: gtk::Entry,
  esync: gtk::ComboBoxText,
  fsync: gtk::ComboBoxText,
  fsr: gtk::ComboBoxText,
  large: gtk::ComboBoxText,
  overrides: gtk::TextView,
  wayland: gtk::CheckButton,
  hdr: gtk::CheckButton,
  battleye: gtk::Entry,
  eac: gtk::Entry,
  scan_status: gtk::Label,
}

fn toggle() -> gtk::ComboBoxText
{
  let combo = gtk::ComboBoxText::new();
  for (id, text) in [("auto", "继承 / 默认"), ("on", "启用"), ("off", "禁用")]
  { combo.append(Some(id), text); }
  combo.set_active_id(Some("auto")); combo
}

fn set_toggle(combo: &gtk::ComboBoxText, value: Option<bool>)
{
  combo.set_active_id(Some(match value { Some(true) => "on", Some(false) => "off", None => "auto" }));
}

fn get_toggle(combo: &gtk::ComboBoxText) -> Option<bool>
{
  match combo.active_id().as_deref() { Some("on") => Some(true), Some("off") => Some(false), _ => None }
}

impl WineControls
{
  pub fn new(parent: &gtk::Window, wine: &gtk::Entry) -> Self
  {
    let widget = gtk::Box::new(gtk::Orientation::Vertical, 14);
    let compatibility = super::widgets::group("兼容工具", "选择已安装版本，或手动填写程序路径。"); widget.append(&compatibility);
    let mode = gtk::ComboBoxText::new(); mode.append(Some("wine"), "标准 Wine"); mode.append(Some("umu"), "Proton（通过 UMU）"); mode.set_active_id(Some("wine"));
    let versions = gtk::ComboBoxText::new(); versions.set_hexpand(true); versions.append(Some("manual"), "手动指定路径 / 当前配置"); versions.set_active_id(Some("manual"));
    for cell in versions.cells()
    {
      if let Ok(text) = cell.downcast::<gtk::CellRendererText>() { text.set_max_width_chars(28); text.set_ellipsize(gtk::pango::EllipsizeMode::Middle); }
    }
    let scan = gtk::Button::builder().icon_name("view-refresh-symbolic").build(); scan.set_tooltip_text(Some("检查 Steam 库、compatibilitytools.d、Lutris runners、Rubbris 组件和 PATH，不执行发现的程序"));
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8); row.append(&versions); row.append(&scan);
    let scan_status = gtk::Label::new(Some("打开配置时自动扫描；也可手动刷新。扫描不切换当前版本。")); scan_status.set_wrap(true); scan_status.set_xalign(0.0); scan_status.add_css_class("dim-label");
    compatibility.add(&super::field("兼容工具", &row)); compatibility.add(&scan_status); compatibility.add(&super::field("启动模式", &mode));
    compatibility.add(&super::field("Wine 程序", &super::path_input(parent, wine, false)));
    let proton = super::entry("Proton 目录，或 GE-Proton 自动选择器");
    let umu = super::entry("留空使用 PATH 中的 umu-run");
    let game_id = super::entry("留空使用 umu-default"); let store = super::entry("可选：steam 等");
    let verb = gtk::ComboBoxText::new();
    for (id, label) in [("", "默认（初始化后启动）"), ("waitforexitandrun", "waitforexitandrun"), ("run", "run"), ("runinprefix", "runinprefix")]
    { verb.append(Some(id), label); } verb.set_active_id(Some(""));
    let umu_fields = super::widgets::group("Proton 与 UMU", "Proton 建议使用独立 prefix。");
    umu_fields.add(&super::field("Proton 安装目录", &super::path_input(parent, &proton, true)));
    umu_fields.add(&super::field("UMU 程序", &super::path_input(parent, &umu, false)));
    umu_fields.add(&super::field("UMU 游戏标识", &game_id)); umu_fields.add(&super::field("来源商店", &store)); umu_fields.add(&super::field("Proton 启动方式", &verb));
    let conversion = gtk::CheckButton::with_label("允许 Proton 转换已有普通 Wine prefix（建议使用独立 prefix）"); conversion.set_tooltip_text(Some("转换可能修改 prefix 内容，不能靠切回版本撤销。")); umu_fields.add(&super::widgets::toggle("允许转换已有 Wine prefix", &conversion));
    widget.append(&umu_fields); umu_fields.set_sensitive(false);
    let wine_entry = wine.clone(); mode.connect_changed(move |mode| { let umu = mode.active_id().as_deref() == Some("umu"); umu_fields.set_sensitive(umu); wine_entry.set_sensitive(!umu); });
    let tuning = super::widgets::group("兼容与显示", "未指定的选项使用运行器默认值。"); widget.append(&tuning);
    let debug = super::entry("可选：-all、+all、+seh 等 WINEDEBUG 值"); tuning.add(&super::field("Wine 调试输出", &debug));
    let (esync, fsync, fsr, large) = (toggle(), toggle(), toggle(), toggle());
    for (label, combo) in [("Esync", &esync), ("Fsync", &fsync), ("Wine FSR", &fsr), ("大地址感知", &large)] { tuning.add(&super::field(label, combo)); }
    let wayland = gtk::CheckButton::with_label("Proton 原生 Wayland"); let hdr = gtk::CheckButton::with_label("Proton HDR"); tuning.add(&super::widgets::toggle("Proton 原生 Wayland", &wayland)); tuning.add(&super::widgets::toggle("Proton HDR", &hdr));
    let overrides = gtk::TextView::builder().monospace(true).build();
    widget.append(&super::widgets::text_group("DLL overrides", "每行 DLL=加载顺序，例如 d3d11=n,b。", &overrides));
    let anticheat = super::widgets::group("反作弊运行时", "使用已安装的运行时目录。"); widget.append(&anticheat);
    let battleye = super::entry("已安装的 BattleEye 运行时目录（可选）"); let eac = super::entry("已安装的 EAC 运行时目录（可选）");
    anticheat.add(&super::field("BattleEye", &super::path_input(parent, &battleye, true))); anticheat.add(&super::field("EAC", &super::path_input(parent, &eac, true)));
    let controls = Self { widget, scan, mode, versions, discovered: Rc::new(RefCell::new(vec![])), loading: Rc::new(Cell::new(false)), wine: wine.clone(),
      umu, proton, game_id, store, verb, conversion, debug, esync, fsync, fsr, large, overrides, wayland, hdr, battleye, eac, scan_status };
    let selection = controls.clone(); controls.versions.connect_changed(move |combo| {
      if selection.loading.get() { return; }
      let Some(index) = combo.active_id().and_then(|id| id.parse::<usize>().ok()) else { return; };
      let found = selection.discovered.borrow(); let Some(runner) = found.get(index) else { return; };
      if runner.kind == "wine"
      { selection.mode.set_active_id(Some("wine")); selection.wine.set_text(&runner.path.to_string_lossy()); }
      else if runner.kind == "proton"
      { selection.mode.set_active_id(Some("umu")); selection.proton.set_text(&runner.path.to_string_lossy()); }
      else { selection.mode.set_active_id(Some("umu")); selection.umu.set_text(&runner.path.to_string_lossy()); }
      combo.set_tooltip_text(Some(&runner.path.to_string_lossy()));
    });
    controls
  }

  pub fn found(&self, runners: Vec<LocalRunner>)
  {
    self.loading.set(true); self.versions.remove_all(); self.versions.append(Some("manual"), "手动指定路径 / 当前配置");
    for (index, runner) in runners.iter().enumerate()
    { self.versions.append(Some(&index.to_string()), &format!("{} · {} · {}", runner.kind, runner.name, runner.source)); }
    if self.umu.text().is_empty() && let Some(umu) = runners.iter().find(|r| r.kind == "umu") { self.umu.set_text(&umu.path.to_string_lossy()); }
    self.scan_status.set_text(&format!("发现 {} 个入口；选择版本后应用到当前游戏。", runners.len()));
    *self.discovered.borrow_mut() = runners;
    self.match_current(); self.loading.set(false);
  }

  fn match_current(&self)
  {
    let proton = self.mode.active_id().as_deref() == Some("umu");
    let path = std::path::PathBuf::from(if proton { self.proton.text().to_string() } else { self.wine.text().to_string() });
    let canonical = path;
    let found = self.discovered.borrow();
    let selected = found.iter().position(|runner| runner.kind == if proton { "proton" } else { "wine" } && runner.path == canonical);
    self.versions.set_active_id(Some(&selected.map(|i| i.to_string()).unwrap_or_else(|| "manual".into())));
  }

  pub fn load(&self, options: &WineOptions)
  {
    self.loading.set(true); self.mode.set_active_id(Some(if options.mode == "umu" { "umu" } else { "wine" }));
    self.umu.set_text(&options.umu_program); self.proton.set_text(&options.proton_path); self.game_id.set_text(&options.game_id); self.store.set_text(&options.store);
    self.verb.set_active_id(Some(&options.proton_verb)); self.conversion.set_active(options.allow_prefix_conversion); self.debug.set_text(&options.debug);
    set_toggle(&self.esync, options.esync); set_toggle(&self.fsync, options.fsync); set_toggle(&self.fsr, options.fsr); set_toggle(&self.large, options.large_address_aware);
    self.wayland.set_active(options.wayland); self.hdr.set_active(options.hdr); self.battleye.set_text(&options.battleye_runtime); self.eac.set_text(&options.eac_runtime);
    self.overrides.buffer().set_text(&options.dll_overrides.iter().map(|(k,v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n"));
    self.match_current(); self.loading.set(false);
  }

  pub fn read(&self) -> Result<WineOptions, String>
  {
    let buffer = self.overrides.buffer();
    let dll_overrides = crate::game::parse_environment(&buffer.text(&buffer.start_iter(), &buffer.end_iter(), false))?;
    Ok(WineOptions { mode: self.mode.active_id().map(|s| s.to_string()).unwrap_or_else(|| "wine".into()),
      umu_program: self.umu.text().into(), proton_path: self.proton.text().into(), game_id: self.game_id.text().into(), store: self.store.text().into(),
      proton_verb: self.verb.active_id().map(|s| s.to_string()).unwrap_or_default(), allow_prefix_conversion: self.conversion.is_active(), debug: self.debug.text().into(),
      esync: get_toggle(&self.esync), fsync: get_toggle(&self.fsync), fsr: get_toggle(&self.fsr), large_address_aware: get_toggle(&self.large),
      dll_overrides, wayland: self.wayland.is_active(), hdr: self.hdr.is_active(), battleye_runtime: self.battleye.text().into(), eac_runtime: self.eac.text().into() })
  }
}
