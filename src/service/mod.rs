use crate::{storage, task::{self, TaskHandle}, types::TaskEvent};

pub fn import_steam(root: String) -> TaskHandle
{
  task::spawn(move |context| {
    let roots = if root.trim().is_empty() { storage::discovery::locations("", "")?.steam }
      else {
        let root = crate::util::expand_home(root.trim())?;
        if !root.is_absolute() || !root.join("steamapps").is_dir() { return Err(crate::tr!("Select a Steam root directory containing steamapps")); }
        vec![root]
      };
    let games = storage::steam::import(roots, &context)?;
    let count = games.len();
    context.events.send(TaskEvent::Library(games)).map_err(|e| e.to_string())?;
    Ok(crate::tr!("Loaded {count} locally installed Steam entries", count = count))
  })
}
