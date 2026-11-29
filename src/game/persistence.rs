use std::sync::Arc;
use crate::{storage::state::Store, task::{self, TaskHandle}, types::{AppData, TaskEvent}};

pub fn load(store: Arc<Store>, fallback: AppData) -> TaskHandle
{
  task::spawn(move |context| {
    let data = store.load()?.unwrap_or(fallback);
    context.events.send(TaskEvent::Loaded(Box::new(data))).map_err(|e| e.to_string())?;
    Ok("游戏库与设置已加载".into())
  })
}

pub fn save(store: Arc<Store>, data: AppData, fingerprint: String) -> TaskHandle
{
  task::spawn(move |context| {
    context.check()?;
    store.save(data)?;
    context.events.send(TaskEvent::Saved(fingerprint)).map_err(|e| e.to_string())?;
    Ok("游戏库与设置已保存".into())
  })
}
