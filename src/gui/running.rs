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
  title: gtk::Label,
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
  fn prefix(settings: &crate::types::GameSettings) -> Result<String, String>
  {
    let path = if settings.runner == "wine" { crate::util::wine::prefix(settings)? }
      else if let Some(prefix) = settings.provider.as_ref().and_then(|p| p.data.get("prefix")).and_then(serde_json::Value::as_str).filter(|v| !v.is_empty())
      { crate::util::expand_home(prefix)? }
      else { return Ok(String::new()); };
    Ok(path.canonicalize().unwrap_or(path).to_string_lossy().into_owned())
  }
  pub fn using_prefix(&self, settings: &crate::types::GameSettings) -> bool
  {
    Self::prefix(settings).is_ok_and(|path| !path.is_empty() && self.0.borrow().iter().any(|task| task.prefix == path))
  }
  pub fn start(&self, index: usize, mut game: LibraryGame, parent: &gtk::ApplicationWindow, list: &gtk::ListBox) -> Result<(), String>
  {
    if let Some(error)=crate::plugin::unavailable(&game.settings) {return Err(error);}
    if self.contains(index) { return Err(crate::tr!("This game is already running")); }
    if game.settings.provider.is_some() {game.settings=crate::plugin::launch_settings(&game.settings)?;}
    let desktop = &game.settings.execution;
    let desktop = !desktop.display.is_empty() || !desktop.resolution.is_empty() || desktop.reset_desktop || desktop.use_us_layout || desktop.disable_compositor;
    if self.busy() && (desktop || self.0.borrow().iter().any(|task| task.desktop))
    { return Err(crate::tr!("A game is running. Global desktop settings cannot be changed concurrently")); }
    let prefix = Self::prefix(&game.settings)?;
    if !prefix.is_empty() && self.0.borrow().iter().any(|task| task.prefix == prefix) { return Err(crate::tr!("A game is using this Wine prefix. Stop that task first")); }
    let shell = super::widgets::WindowShell::new(parent, &crate::tr!("Log · {name}", name = game.name), 720, 560);
    let output = gtk::TextView::builder().editable(false).monospace(true).wrap_mode(gtk::WrapMode::WordChar).build();
    let buffer = output.buffer(); shell.content(&gtk::ScrolledWindow::builder().child(&output).vexpand(true).build());
    let row = gtk::ListBoxRow::new(); row.set_activatable(false); row.set_selectable(false);
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 12); super::margins(&content, 12);
    let title = gtk::Label::builder().label(&game.name).xalign(0.0).hexpand(true).build(); content.append(&title);
    let logs = gtk::Button::builder().icon_name("utilities-terminal-symbolic").tooltip_text(crate::tr!("View logs").as_str()).build(); logs.add_css_class("flat");
    let (dialog,source) = (shell.window.clone(),list.downgrade()); logs.connect_clicked(move |_| {if let Some(source)=source.upgrade().and_then(|list|list.root()).and_downcast::<gtk::Window>() {super::widgets::open_related(&dialog,&source);}else{dialog.present();}}); content.append(&logs);
    let stop = gtk::Button::builder().icon_name("process-stop-symbolic").tooltip_text(crate::tr!("Stop task").as_str()).build(); stop.add_css_class("flat");
    let tasks = self.clone(); stop.connect_clicked(move |_| tasks.cancel(Some(index))); content.append(&stop); row.set_child(Some(&content)); list.append(&row);
    let cookie = if game.settings.execution.disable_screen_saver { parent.application().map(|app| app.inhibit(Some(parent), gtk::ApplicationInhibitFlags::IDLE, Some(crate::tr!("Game is running").as_str()))) } else { None };
    buffer.set_text(&crate::tr!("Starting: {name}\n", name = game.name));
    let handle = crate::game::launch(game.settings);
    self.0.borrow_mut().push(Running { index, name: game.name, prefix, desktop, handle, started: None, cookie, row, title, output: buffer, log: shell.window }); Ok(())
  }
  pub fn poll(&self, games: &Rc<RefCell<Vec<LibraryGame>>>, list: &gtk::ListBox, app: &gtk::Application, mut record: impl FnMut(&str), mut completed: impl FnMut(Option<bool>))
  {
    let mut tasks = self.0.borrow_mut(); let mut remove = Vec::new();
    for (position, task) in tasks.iter_mut().enumerate()
    {
      let mut done = false;
      for _ in 0..64
      {
        match task.handle.events.try_recv()
        {
          Ok(TaskEvent::ProcessStarted) => { task.started = Some(Instant::now()); task.title.set_text(&task.name); }
          Ok(TaskEvent::Progress { label, .. }) => {
            if label.is_empty() { task.title.set_text(&task.name); }
            else { task.title.set_text(&format!("{} · {label}", task.name)); }
          }
          Ok(TaskEvent::ProcessStopped) => {
            if let Some(start) = task.started.take() && let Some(game) = games.borrow_mut().get_mut(task.index) { game.settings.playtime_seconds = game.settings.playtime_seconds.saturating_add(start.elapsed().as_secs()); }
          }
          Ok(TaskEvent::Log(message)) => { task.output.insert(&mut task.output.end_iter(), &message); record(&crate::tr!("[{name}] {message}", name = task.name, message = message)); }
          Ok(TaskEvent::Finished(result)) => { let success = result.is_ok(); record(&crate::tr!("[{name}] {result}\n", name = task.name, result = result.unwrap_or_else(|error| error))); completed(if task.handle.is_cancelled() {None}else{Some(success)}); done = true; break; }
          Err(std::sync::mpsc::TryRecvError::Disconnected) => { record(&crate::tr!("[{name}] Background task disconnected\n", name = task.name)); completed(Some(false)); done = true; break; }
          Err(std::sync::mpsc::TryRecvError::Empty) => break,
          _ => {},
        }
      }
      if task.output.char_count() > 200_000 { task.output.delete(&mut task.output.start_iter(), &mut task.output.iter_at_offset(task.output.char_count() - 160_000)); }
      if done
      {
        if let Some(start) = task.started.take() && let Some(game) = games.borrow_mut().get_mut(task.index) { game.settings.playtime_seconds = game.settings.playtime_seconds.saturating_add(start.elapsed().as_secs()); }
        if let Some(cookie) = task.cookie.take() { app.uninhibit(cookie); } list.remove(&task.row); if task.log.is_visible() {task.log.close();} task.log.destroy(); remove.push(position);
      }
    }
    for position in remove.into_iter().rev() { tasks.remove(position); }
  }
}
