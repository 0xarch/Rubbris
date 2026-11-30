use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::SyncSender};
use crate::types::TaskEvent;

#[derive(Clone)]
pub struct TaskContext
{
  pub cancelled: Arc<AtomicBool>,
  pub events: SyncSender<TaskEvent>,
}

impl TaskContext
{
  pub fn is_cancelled(&self) -> bool
  {
    self.cancelled.load(Ordering::Relaxed)
  }

  pub fn check(&self) -> Result<(), String>
  {
    if self.is_cancelled() { Err(crate::tr!("Task cancelled")) } else { Ok(()) }
  }

  pub fn progress(&self, label: &str, current: u64, total: Option<u64>)
  {
    let _ = self.events.try_send(TaskEvent::Progress { label: label.into(), current, total });
  }

  pub fn log(&self, message: String)
  {
    // Bound queued output so a verbose game cannot exhaust UI memory.
    let _ = self.events.try_send(TaskEvent::Log(message));
  }
}

/// Cross-thread application events. No GTK objects cross this boundary.
#[derive(Clone)]
pub struct AppContext
{
  events: std::sync::mpsc::SyncSender<crate::types::AppEvent>,
  tray_state: Arc<std::sync::atomic::AtomicU8>,
}

impl AppContext
{
  pub fn new(events: std::sync::mpsc::SyncSender<crate::types::AppEvent>) -> Self
  {
    Self { events, tray_state: Arc::new(std::sync::atomic::AtomicU8::new(0)) }
  }

  pub fn send(&self, event: crate::types::AppEvent)
  {
    let _ = self.events.try_send(event);
  }

  pub fn tray_available(&self) -> bool
  {
    self.tray_state.load(Ordering::Acquire) == 1
  }

  pub fn tray_starting(&self)
  {
    self.tray_state.store(0, Ordering::Release);
  }

  pub fn tray_registered(&self)
  {
    // A watcher-offline callback may have arrived before spawn() returned.
    if self.tray_state.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_ok()
    {
      self.send(crate::types::AppEvent::TrayChanged(String::new()));
    }
  }

  pub fn tray_online(&self)
  {
    self.tray_state.store(1, Ordering::Release);
    self.send(crate::types::AppEvent::TrayChanged(String::new()));
  }

  pub fn tray_offline(&self, reason: String)
  {
    self.tray_state.store(2, Ordering::Release);
    self.send(crate::types::AppEvent::TrayChanged(reason));
  }
}
