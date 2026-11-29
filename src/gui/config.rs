use std::{cell::{Cell, RefCell}, rc::Rc, time::{Duration, Instant}};
use adw::prelude::*;
use crate::types::{GameSettings, LibraryGame};
use super::{enhancements::ToolControls, wine_options::WineControls, execution_options::ExecutionControls};

#[derive(Clone)]
pub struct GameForm
{
  pub window: gtk::Window,
  pub apply: gtk::Button,
  saved: Rc<RefCell<String>>,
  pending: Rc<RefCell<Option<(String, Instant)>>>,
  closing: Rc<Cell<bool>>,
  pub wine: gtk::Entry,
  pub runtime: gtk::Entry,
  name: gtk::Entry,
  icon: gtk::Entry,
  banner: gtk::Entry,
  full_icon_card: Rc<std::cell::Cell<bool>>,
  playtime: Rc<std::cell::Cell<u64>>,
  runner: gtk::ComboBoxText,
  executable: gtk::Entry,
  arguments: gtk::Entry,
  directory: gtk::Entry,
  prefix: gtk::Entry,
  arch: gtk::ComboBoxText,
  environment: gtk::TextView,
  execution: ExecutionControls,
  pub wine_options: WineControls,
  tools: ToolControls,
  error: gtk::Label,
  notes: Rc<RefCell<Vec<String>>>,
}

impl GameForm
{
  pub fn new(parent: &gtk::ApplicationWindow) -> Self
  {
    let shell = super::widgets::WindowShell::new(parent, "游戏配置", 900, 700);
    let window = shell.window.clone();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let stack = adw::ViewStack::new(); stack.set_vexpand(true); stack.set_hexpand(true);
    let navigation = adw::ViewSwitcher::builder().stack(&stack).policy(adw::ViewSwitcherPolicy::Wide).build();
    navigation.set_halign(gtk::Align::Center); shell.header.set_title_widget(Some(&navigation)); root.append(&stack);
    let info = gtk::Box::new(gtk::Orientation::Vertical, 16);
    let name = super::entry("游戏名称");
    let runner = gtk::ComboBoxText::new(); for (id, label) in crate::types::RUNNERS { runner.append(Some(id), label); } runner.set_active_id(Some("linux"));
    let executable = super::entry("选择游戏可执行文件");
    let arguments = super::entry("支持引号，不执行 shell 展开");
    let directory = super::entry("留空使用可执行文件所在目录");
    let icon = super::entry("游戏图标（可选）"); let banner = super::entry("详情页 Banner（可选）");
    info.append(&super::field("名称", &name)); info.append(&super::field("运行方式", &runner));
    info.append(&super::field("可执行文件", &super::path_input(&window, &executable, false)));
    info.append(&super::field("启动参数", &arguments));
    info.append(&super::field("工作目录", &super::path_input(&window, &directory, true)));
    let runtime_page = gtk::Box::new(gtk::Orientation::Vertical, 16);
    let wine = super::entry("Wine 程序绝对路径或 PATH 命令名"); wine.set_text("wine");
    let prefix = super::entry("Wine prefix 绝对路径");
    let arch = gtk::ComboBoxText::new(); for id in ["auto", "win32", "win64"] { arch.append(Some(id), id); } arch.set_active_id(Some("auto"));
    let wine_fields = super::widgets::group("Wine prefix", "");

    wine_fields.add(&super::field("Wine prefix", &super::path_input(&window, &prefix, true)));
    wine_fields.add(&super::field("Prefix 架构", &arch));
    runtime_page.append(&wine_fields);
    let runtime = super::entry("可选：共享库目录，或包含 lib / lib64 的目录");
    let runtime_group = super::widgets::group("库运行时", "原生程序和 Wine 均可使用共享库运行时。");
    runtime_group.add(&super::field("运行时目录", &super::path_input(&window, &runtime, true))); info.append(&runtime_group);
    let wine_options = WineControls::new(&window, &wine);
    while let Some(section) = wine_options.widget.first_child()
    { wine_options.widget.remove(&section); runtime_page.append(&section); }

    let tools = ToolControls::new();
    let advanced = gtk::Box::new(gtk::Orientation::Vertical, 16);
    let environment = gtk::TextView::builder().monospace(true).wrap_mode(gtk::WrapMode::None).build();
    advanced.append(&super::widgets::text_group("环境变量", "每行 KEY=VALUE。仅应用于该游戏及其子进程。", &environment));
    let execution = ExecutionControls::new();
    for (id, label, child) in [("info", "游戏信息", info), ("runtime", "Wine", runtime_page),
      ("execution", "启动选项", execution.widget.clone()),
      ("display", "显示与性能", tools.widget.clone()), ("advanced", "环境变量", advanced)]
    {
      let page = adw::PreferencesPage::new();
      let mut pending: Option<adw::PreferencesGroup> = None;
      // Preserve section ordering and keep dynamic containers intact.
      while let Some(widget) = child.first_child()
      {
        child.remove(&widget);
        if let Ok(existing) = widget.clone().downcast::<adw::PreferencesGroup>()
        {
          if let Some(group) = pending.take() { page.add(&group); }
          page.add(&existing);
        }
        else
        {
          let group = pending.get_or_insert_with(|| super::widgets::group(if id == "info" { "游戏属性" } else { label }, ""));
          group.add(&widget);
        }
      }
      if let Some(group) = pending { page.add(&group); }
      let tab = stack.add_titled(&page, Some(id), label);
      tab.set_icon_name(Some(match id { "info" => "applications-games-symbolic", "runtime" => "application-x-executable-symbolic", "execution" => "system-run-symbolic", "display" => "video-display-symbolic", _ => "utilities-terminal-symbolic" }));
      if id == "runtime"
      {
        tab.set_visible(false);
        let stack = stack.clone();
        runner.connect_changed(move |selection| {
          let wine = selection.active_id().as_deref() == Some("wine");
          if !wine && stack.visible_child_name().as_deref() == Some("runtime") { stack.set_visible_child_name("info"); }
          tab.set_visible(wine);
        });
      }
    }
    let error = gtk::Label::new(None); error.set_wrap(true); error.set_xalign(0.0); error.add_css_class("error"); error.set_visible(false); super::margins(&error, 12); root.append(&error);
    let apply = gtk::Button::new();
    shell.content(&root);
    let closing = Rc::new(Cell::new(false));
    let close_pending = closing.clone(); window.connect_close_request(move |_| { close_pending.set(true); gtk::glib::Propagation::Proceed });
    let initial = name.downgrade(); window.connect_map(move |_| { if let Some(name) = initial.upgrade() { name.grab_focus(); } });
    Self { window, apply, saved: Rc::new(RefCell::new(String::new())), pending: Rc::new(RefCell::new(None)), closing, wine, runtime, name, icon, banner, full_icon_card: Rc::new(std::cell::Cell::new(false)), playtime: Rc::new(std::cell::Cell::new(0)), runner, executable, arguments, directory, prefix, arch, environment, execution, wine_options, tools, error, notes: Rc::new(RefCell::new(vec![])) }
  }

  pub fn load(&self, game: &LibraryGame)
  {
    let s = &game.settings;
    self.full_icon_card.set(s.full_icon_card);
    self.name.set_text(&game.name); self.icon.set_text(&s.icon_path); self.banner.set_text(&s.banner_path); self.playtime.set(s.playtime_seconds);
    if !self.runner.set_active_id(Some(&s.runner)) { self.runner.set_active(None); }
    self.executable.set_text(&s.executable); self.arguments.set_text(&s.arguments); self.directory.set_text(&s.working_directory);
    let resolved = s.wine_options.mode == "umu" || s.wine.starts_with('/') || matches!(s.wine.as_str(), "wine" | "wine64");
    self.wine.set_text(if resolved { &s.wine } else { "" }); self.prefix.set_text(&s.prefix);
    self.arch.set_active_id(Some(if s.arch.is_empty() { "auto" } else { &s.arch })); self.runtime.set_text(&s.runtime_directory);
    self.environment.buffer().set_text(&s.environment.iter().map(|(k,v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n"));
    self.wine_options.load(&s.wine_options);
    self.execution.load(&s.execution);
    self.tools.load(&s.tools); *self.notes.borrow_mut() = s.notes.clone();
    self.error.set_visible(false);
    *self.saved.borrow_mut() = self.read().ok().and_then(|game| serde_json::to_string(&game).ok()).unwrap_or_default();
    self.pending.borrow_mut().take(); self.closing.set(false);
  }

  pub fn autosave(&self)
  {
    if !self.window.is_visible() && !self.closing.get() { return; }
    let game = match self.read()
    {
      Ok(game) => game,
      Err(error) => { self.error(&error); if !self.window.is_visible() { self.closing.set(false); } return; }
    };
    self.error.set_visible(false);
    let Ok(fingerprint) = serde_json::to_string(&game) else { return; };
    if *self.saved.borrow() == fingerprint { self.closing.set(false); return; }
    if !self.apply.is_sensitive() { return; }
    let ready = {
      let mut pending = self.pending.borrow_mut();
      match pending.as_ref()
      {
        Some((value, since)) if value == &fingerprint => self.closing.get() || since.elapsed() >= Duration::from_millis(500),
        _ => { *pending = Some((fingerprint.clone(), Instant::now())); self.closing.get() }
      }
    };
    if ready
    {
      self.apply.emit_clicked();
      *self.saved.borrow_mut() = fingerprint; self.pending.borrow_mut().take(); self.closing.set(false);
    }
  }

  pub fn read(&self) -> Result<LibraryGame, String>
  {
    let runner = self.runner.active_id().ok_or("请选择原生程序或 Wine")?;
    let name = self.name.text().trim().to_string();
    if name.is_empty() { return Err("请填写游戏名称".into()); }
    if self.executable.text().is_empty() { return Err("请选择游戏可执行文件".into()); }
    let buffer = self.environment.buffer();
    let environment = crate::game::parse_environment(&buffer.text(&buffer.start_iter(), &buffer.end_iter(), false))?;
    let execution = self.execution.read()?;
    let wine_options = self.wine_options.read()?;
    Ok(LibraryGame { name, settings: GameSettings {
      runner: runner.to_string(), executable: self.executable.text().to_string(), arguments: self.arguments.text().to_string(),
      working_directory: self.directory.text().to_string(), wine: self.wine.text().to_string(), custom_wine: String::new(),
      runtime_directory: self.runtime.text().to_string(), prefix: self.prefix.text().to_string(),
      icon_path: if self.icon.text().is_empty() { String::new() } else { crate::util::expand_home(&self.icon.text())?.to_string_lossy().into_owned() },
      banner_path: if self.banner.text().is_empty() { String::new() } else { crate::util::expand_home(&self.banner.text())?.to_string_lossy().into_owned() }, playtime_seconds: self.playtime.get(), full_icon_card: self.full_icon_card.get(),
      arch: self.arch.active_id().map(|s| s.to_string()).unwrap_or_default(), environment, notes: self.notes.borrow().clone(), tools: self.tools.settings(), execution, wine_options,
    }, error: None })
  }

  pub fn error(&self, message: &str)
  {
    self.error.set_text(message); self.error.set_visible(true);
  }
}
