use std::sync::Arc;
use crate::{storage::state::Store, task::{self, TaskHandle}, types::{AppData, TaskEvent}};

pub fn load(store: Arc<Store>, fallback: AppData) -> TaskHandle
{
  task::spawn(move |context| {
    let mut data = store.load()?.unwrap_or(fallback);
    for game in &mut data.games {crate::plugin::ensure_id(&mut game.settings);}
    crate::plugin::discover(&data, &context)?;
    context.events.send(TaskEvent::Loaded(Box::new(data))).map_err(|e| e.to_string())?;
    Ok(crate::tr!("Library and settings loaded"))
  })
}

pub fn save(store: Arc<Store>, data: AppData, fingerprint: String) -> TaskHandle
{
  task::spawn(move |context| {
    context.check()?;
    store.save(data)?;
    context.events.send(TaskEvent::Saved(fingerprint)).map_err(|e| e.to_string())?;
    Ok(crate::tr!("Library and settings saved"))
  })
}
