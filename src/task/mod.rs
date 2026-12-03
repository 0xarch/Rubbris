use std::{sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver}}, thread};
use crate::{context::TaskContext, types::TaskEvent};

pub struct TaskHandle
{
  cancelled: Arc<AtomicBool>,
  pub events: Receiver<TaskEvent>,
}

impl TaskHandle
{
  pub fn is_cancelled(&self)->bool {self.cancelled.load(Ordering::Relaxed)}

  pub fn cancel(&self)
  {
    self.cancelled.store(true, Ordering::Relaxed);
  }
}

impl Drop for TaskHandle
{
  fn drop(&mut self)
  {
    self.cancel();
  }
}

pub fn spawn(work: impl FnOnce(TaskContext) -> Result<String, String> + Send + 'static) -> TaskHandle
{
  let (sender, events) = mpsc::sync_channel(256);
  let cancelled = Arc::new(AtomicBool::new(false));
  let context = TaskContext { cancelled: cancelled.clone(), events: sender };
  thread::spawn(move ||
  {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(context.clone())))
      .unwrap_or_else(|_| Err(crate::tr!("Background task terminated unexpectedly")));
    let _ = context.events.send(TaskEvent::Finished(result));
  });
  TaskHandle { cancelled, events }
}
