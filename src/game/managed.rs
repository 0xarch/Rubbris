use crate::{storage, task::{self, TaskHandle}, types::TaskEvent};

pub fn create() -> TaskHandle
{
  task::spawn(move |context| {
    let directory = storage::managed::create(&context)?;
    context.events.send(TaskEvent::ManagedCreated(directory)).map_err(|e| e.to_string())?;
    Ok("游戏数据目录已创建，可将游戏文件放入 files 目录后选择可执行程序".into())
  })
}

pub fn remove(index: usize, directory: std::path::PathBuf) -> TaskHandle
{
  task::spawn(move |context| {
    storage::managed::trash(&directory, &context)?;
    context.events.send(TaskEvent::ManagedRemoved(index)).map_err(|e| e.to_string())?;
    Ok("游戏数据已移至回收站，游戏记录已移除".into())
  })
}

pub fn install(name: String, setup: String, mut settings: crate::types::GameSettings) -> TaskHandle
{
  task::spawn(move |context| {
    use crate::{types::LibraryGame, util};
    let setup = util::expand_home(&setup)?;
    if !setup.is_absolute() || !setup.is_file() || !setup.extension().and_then(|s| s.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("msi"))
    { return Err("请选择现有 .exe 或 .msi 安装程序的绝对路径".into()); }

    let directory = storage::managed::create(&context)?;
    context.log(format!("安装数据目录：{}\nWine prefix：{}\n", directory.display(), directory.join("prefix").display()));
    settings.source = "rubbris".into(); settings.runner = "wine".into();
    settings.managed_directory = directory.to_string_lossy().into_owned(); settings.prefix = directory.join("prefix").to_string_lossy().into_owned();
    let cached = directory.join("installer"); std::fs::create_dir(&cached).map_err(|e| e.to_string())?;
    let local = cached.join(setup.file_name().ok_or("安装文件名称无效")?); std::fs::copy(&setup, &local).map_err(|e| e.to_string())?;
    settings.executable = local.to_string_lossy().into_owned(); settings.working_directory = directory.join("files").to_string_lossy().into_owned();
    let result = super::prepare(&settings).and_then(|spec| crate::process::run(spec, context.clone()));
    let mut draft = settings; draft.executable.clear();
    // Never save the installer itself as the game's launch target.
    context.events.send(TaskEvent::GameDraft(Box::new(LibraryGame { name, settings: draft, error: None }))).map_err(|e| e.to_string())?;
    result.map(|_| "安装程序已结束，请选择游戏可执行程序完成添加".into())
  })
}
