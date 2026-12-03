use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Symbol { Task, Progress, Success, Failure }

#[derive(Default)]
pub struct Indicator
{
  completed: Option<(bool, Instant)>,
  unread_failure: bool,
}

impl Indicator
{
  pub fn finish(&mut self, success: bool, now: Instant)
  {
    self.completed = Some((success, now));
    if !success { self.unread_failure = true; }
  }

  pub fn cancel(&mut self) {self.completed=None;}

  pub fn acknowledge(&mut self) { self.unread_failure = false; }

  pub fn appearance(&self, busy: bool, now: Instant) -> (Symbol, bool, bool)
  {
    if busy { return (Symbol::Progress, false, self.unread_failure); }
    let symbol = match self.completed
    {
      Some((true, time)) if now.duration_since(time) < Duration::from_secs(5) => Symbol::Success,
      Some((false, time)) if now.duration_since(time) < Duration::from_secs(15) => Symbol::Failure,
      _ => Symbol::Task,
    };
    (symbol, symbol == Symbol::Success, self.unread_failure)
  }
}
