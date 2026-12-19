use crate::{storage, task::{self, TaskHandle}, types::TaskEvent};

pub fn create() -> TaskHandle
{
  task::spawn(move |context| {
    let directory = storage::managed::create(&context)?;
    context.events.send(TaskEvent::ManagedCreated(directory)).map_err(|e| e.to_string())?;
    Ok(crate::tr!("Game data directory created; place game files in the files directory and select an executable"))
  })
}

pub fn remove(index: usize, directory: std::path::PathBuf) -> TaskHandle
{
  task::spawn(move |context| {
    storage::managed::trash(&directory, &context)?;
    context.events.send(TaskEvent::ManagedRemoved(index)).map_err(|e| e.to_string())?;
    Ok(crate::tr!("Game data moved to Trash and the library record removed"))
  })
}

pub fn install(name: String, setup: String, mut settings: crate::types::GameSettings) -> TaskHandle
{
  task::spawn(move |context| {
    use crate::{types::LibraryGame, util};
    let setup = util::expand_home(&setup)?;
    if !setup.is_absolute() || !setup.is_file() || !setup.extension().and_then(|s| s.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("msi"))
    { return Err(crate::tr!("Select the absolute path of an existing .exe or .msi installer")); }

    let directory = storage::managed::create(&context)?;
    context.log(crate::tr!("Installation data directory: {directory}\nWine prefix: {prefix}\n", directory = directory.display(), prefix = directory.join("prefix").display()));
    settings.source = "rubbris".into(); settings.runner = "wine".into();
    settings.managed_directory = directory.to_string_lossy().into_owned(); settings.prefix = directory.join("prefix").to_string_lossy().into_owned();
    let cached = directory.join("installer"); std::fs::create_dir(&cached).map_err(|e| e.to_string())?;
    let local = cached.join(setup.file_name().ok_or_else(|| crate::tr!("Invalid installer filename"))?); std::fs::copy(&setup, &local).map_err(|e| e.to_string())?;
    settings.executable = local.to_string_lossy().into_owned(); settings.working_directory = directory.join("files").to_string_lossy().into_owned();
    let result = super::prepare(&settings, &context).and_then(|spec| crate::process::run(spec, context.clone()));
    let mut draft = settings; draft.executable.clear();
    // Never save the installer itself as the game's launch target.
    context.events.send(TaskEvent::GameDraft(Box::new(LibraryGame { name, settings: draft, error: None }))).map_err(|e| e.to_string())?;
    result.map(|_| crate::tr!("Installer finished; select the game executable to finish adding the game"))
  })
}
