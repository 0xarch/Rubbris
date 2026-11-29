use std::{cell::RefCell, rc::Rc, time::Instant};
use gtk::prelude::*;
use crate::{task::TaskHandle, types::{LibraryGame, TaskEvent}};

pub struct Running
{
  index: usize,
  name: String,
  prefix: String,
  desktop: bool,
  handle: TaskHandle,
  started: Option<Instant>,
  cookie: Option<u32>,
  row: gtk::ListBoxRow,
  output: gtk::TextBuffer,
  log: gtk::Window,
}

#[derive(Clone, Default)]
pub struct Games(Rc<RefCell<Vec<Running>>>);
impl Games
{
  pub fn busy(&self) -> bool { !self.0.borrow().is_empty() }
  pub fn contains(&self, index: usize) -> bool { self.0.borrow().iter().any(|task| task.index == index) }
  pub fn cancel(&self, index: Option<usize>) { for task in self.0.borrow().iter() { if index.is_none_or(|index| index == task.index) { task.handle.cancel(); } } }
  pub fn elapsed(&self, index: usize) -> u64 { self.0.borrow().iter().find(|task| task.index == index).and_then(|task| task.started).map(|time| time.elapsed().as_secs()).unwrap_or(0) }
  pub fn start(&self, index: usize, game: LibraryGame, parent: &gtk::ApplicationWindow, list: &gtk::ListBox) -> Result<(), String>
  {
    if self.contains(index) { return Err("该游戏已经在运行".into()); }
    let desktop = &game.settings.execution;
    let desktop = !desktop.display.is_empty() || !desktop.resolution.is_empty() || desktop.reset_desktop || desktop.use_us_layout || desktop.disable_compositor;
    if self.busy() && (desktop || self.0.borrow().iter().any(|task| task.desktop))
    { return Err("已有游戏运行，不能并发修改全局桌面配置".into()); }
    let prefix = if game.settings.runner == "wine" { crate::util::expand_home(&game.settings.prefix)?.canonicalize().unwrap_or(crate::util::expand_home(&game.settings.prefix)?).to_string_lossy().into_owned() } else { String::new() };
    if !prefix.is_empty() && self.0.borrow().iter().any(|task| task.prefix == prefix) { return Err("同一 Wine prefix 已有游戏运行，请先停止该任务".into()); }
    let shell = super::widgets::WindowShell::new(parent, &format!("日志 · {}", game.name), 720, 560);
    let output = gtk::TextView::builder().editable(false).monospace(true).wrap_mode(gtk::WrapMode::WordChar).build();
    let buffer = output.buffer(); shell.content(&gtk::ScrolledWindow::builder().child(&output).vexpand(true).build());
    let row = gtk::ListBoxRow::new(); row.set_activatable(false); row.set_selectable(false);
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 12); super::margins(&content, 12);
    let title = gtk::Label::builder().label(&game.name).xalign(0.0).hexpand(true).build(); content.append(&title);
    let logs = gtk::Button::builder().icon_name("utilities-terminal-symbolic").tooltip_text("查看日志").build(); logs.add_css_class("flat");
    let dialog = shell.window.clone(); logs.connect_clicked(move |_| dialog.present()); content.append(&logs);
    let stop = gtk::Button::builder().icon_name("process-stop-symbolic").tooltip_text("终止任务").build(); stop.add_css_class("flat");
    let tasks = self.clone(); stop.connect_clicked(move |_| tasks.cancel(Some(index))); content.append(&stop); row.set_child(Some(&content)); list.append(&row);
    let cookie = if game.settings.execution.disable_screen_saver { parent.application().map(|app| app.inhibit(Some(parent), gtk::ApplicationInhibitFlags::IDLE, Some("游戏正在运行"))) } else { None };
    buffer.set_text(&format!("启动：{}\n", game.name));
    let handle = crate::game::launch(game.settings);
    self.0.borrow_mut().push(Running { index, name: game.name, prefix, desktop, handle, started: None, cookie, row, output: buffer, log: shell.window }); Ok(())
  }
  pub fn poll(&self, games: &Rc<RefCell<Vec<LibraryGame>>>, list: &gtk::ListBox, app: &gtk::Application, mut record: impl FnMut(&str), mut completed: impl FnMut(bool))
  {
    let mut tasks = self.0.borrow_mut(); let mut remove = Vec::new();
    for (position, task) in tasks.iter_mut().enumerate()
    {
      let mut done = false;
      for _ in 0..64
      {
        match task.handle.events.try_recv()
        {
          Ok(TaskEvent::ProcessStarted) => task.started = Some(Instant::now()),
          Ok(TaskEvent::ProcessStopped) => {
            if let Some(start) = task.started.take() && let Some(game) = games.borrow_mut().get_mut(task.index) { game.settings.playtime_seconds = game.settings.playtime_seconds.saturating_add(start.elapsed().as_secs()); }
          }
          Ok(TaskEvent::Log(message)) => { task.output.insert(&mut task.output.end_iter(), &message); record(&format!("[{}] {message}", task.name)); }
          Ok(TaskEvent::Finished(result)) => { let success = result.is_ok(); record(&format!("[{}] {}\n", task.name, result.unwrap_or_else(|error| error))); completed(success); done = true; break; }
          Err(std::sync::mpsc::TryRecvError::Disconnected) => { record(&format!("[{}] 后台任务断开\n", task.name)); completed(false); done = true; break; }
          Err(std::sync::mpsc::TryRecvError::Empty) => break,
          _ => {},
        }
      }
      if task.output.char_count() > 200_000 { task.output.delete(&mut task.output.start_iter(), &mut task.output.iter_at_offset(task.output.char_count() - 160_000)); }
      if done
      {
        if let Some(start) = task.started.take() && let Some(game) = games.borrow_mut().get_mut(task.index) { game.settings.playtime_seconds = game.settings.playtime_seconds.saturating_add(start.elapsed().as_secs()); }
        if let Some(cookie) = task.cookie.take() { app.uninhibit(cookie); } list.remove(&task.row); task.log.destroy(); remove.push(position);
      }
    }
    for position in remove.into_iter().rev() { tasks.remove(position); }
  }
}
