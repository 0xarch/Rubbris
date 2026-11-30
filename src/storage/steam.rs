use std::{collections::{BTreeMap, BTreeSet}, fs, io::Read, path::{Component, Path, PathBuf}};
use crate::{context::TaskContext, types::{GameSettings, LibraryGame}};

#[derive(Debug)]
enum Value { Text(String), Object(BTreeMap<String, Value>) }

fn parse(text: &str) -> Result<BTreeMap<String, Value>, String>
{
  let mut tokens = Vec::new(); let mut chars = text.chars().peekable();
  while let Some(c) = chars.next()
  {
    match c
    {
      c if c.is_whitespace() => {},
      '/' if chars.peek() == Some(&'/') => { for c in chars.by_ref() { if c == '\n' { break; } } },
      '{' | '}' => tokens.push(c.to_string()),
      '"' => {
        let mut value = String::new(); let mut closed = false;
        while let Some(c) = chars.next()
        {
          if c == '"' { closed = true; break; }
          if c == '\\' {
            let next = chars.next().ok_or_else(|| crate::tr!("Incomplete VDF escape sequence"))?;
            if !matches!(next, '\\' | '"') { value.push('\\'); } value.push(next);
          } else { value.push(c); }
        }
        if !closed { return Err(crate::tr!("Unterminated VDF quote")); } tokens.push(value);
      }
      _ => return Err(crate::tr!("Steam manifest contains unsupported unquoted content")),
    }
    if tokens.len() > 1_000_000 { return Err(crate::tr!("Too many VDF entries")); }
  }
  fn object(tokens: &[String], pos: &mut usize, depth: usize) -> Result<BTreeMap<String, Value>, String>
  {
    if depth > 32 { return Err(crate::tr!("VDF nesting exceeds the depth limit")); }
    let mut values = BTreeMap::new();
    while let Some(key) = tokens.get(*pos)
    {
      *pos += 1;
      if key == "}" { return if depth > 0 { Ok(values) } else { Err(crate::tr!("Unexpected closing brace in VDF")) }; }
      if key == "{" { return Err(crate::tr!("Missing VDF key")); }
      let value = tokens.get(*pos).ok_or_else(|| crate::tr!("Missing VDF value"))?; *pos += 1;
      let value = if value == "{" { Value::Object(object(tokens, pos, depth + 1)?) }
        else if value == "}" { return Err(crate::tr!("Missing VDF value")); } else { Value::Text(value.clone()) };
      if values.insert(key.to_ascii_lowercase(), value).is_some() { return Err(crate::tr!("Duplicate VDF key")); }
    }
    if depth != 0 { return Err(crate::tr!("Missing closing brace in VDF")); } Ok(values)
  }
  object(&tokens, &mut 0, 0)
}

fn read(path: &Path) -> Result<String, String>
{
  let file = fs::File::open(path).map_err(|e| e.to_string())?;
  let mut text = String::new(); file.take(32 * 1024 * 1024 + 1).read_to_string(&mut text).map_err(|e| e.to_string())?;
  if text.len() > 32 * 1024 * 1024 { return Err(crate::tr!("Steam configuration exceeds 32 MiB")); } Ok(text)
}

fn nested<'a>(object: &'a BTreeMap<String, Value>, path: &[&str]) -> Option<&'a BTreeMap<String, Value>>
{
  let mut current = object;
  for key in path { let Value::Object(next) = current.get(*key)? else { return None; }; current = next; }
  Some(current)
}

fn metadata(roots: &[PathBuf], context: &TaskContext) -> (BTreeMap<String, u64>, Vec<PathBuf>)
{
  let mut accounts = Vec::new();
  for root in roots
  {
    let Ok(entries) = fs::read_dir(root.join("userdata")) else { continue; };
    for entry in entries.take(1024).flatten()
    {
      if context.is_cancelled() { return (BTreeMap::new(), Vec::new()); }
      if entry.file_name().to_string_lossy().parse::<u64>().ok().filter(|id| *id > 0).is_none() { continue; }
      let config = entry.path().join("config/localconfig.vdf");
      if let Ok(time) = config.metadata().and_then(|m| m.modified()) { accounts.push((time, config)); }
    }
  }
  accounts.sort_by_key(|account| std::cmp::Reverse(account.0));
  let mut times = BTreeMap::new(); let mut grids = Vec::new();
  // Use one most recently updated local profile; never sum different accounts.
  if let Some((_, file)) = accounts.first()
  {
    if let Some(config) = file.parent() { grids.push(config.join("grid")); }
    match read(file).and_then(|text| parse(&text))
    {
      Ok(data) => {
        let apps = nested(&data, &["userlocalconfigstore", "software", "valve", "steam", "apps"])
          .or_else(|| nested(&data, &["userlocalconfigstore", "software", "valve", "steam", "applist"]));
        if let Some(apps) = apps
        {
          for (id, app) in apps
          {
            let Value::Object(fields) = app else { continue; };
            if let Some(Value::Text(minutes)) = fields.get("playtime")
              && let Ok(minutes) = minutes.parse::<u64>() { times.insert(id.clone(), minutes.saturating_mul(60)); }
          }
        }
      }
      Err(error) => context.log(crate::tr!("Skipping local Steam playtime: {error}\n", error = error)),
    }
  }
  (times, grids)
}

fn artwork(id: &str, caches: &[PathBuf], grids: &[PathBuf], banner: bool, context: &TaskContext) -> String
{
  let custom = if banner { vec![format!("{id}_hero"), format!("{id}_wide")] }
    else { vec![format!("{id}p"), id.to_owned(), format!("{id}_icon")] };
  let names = if banner { vec!["library_hero", "header", "library_600x900"] }
    else { vec!["icon", "library_600x900", "header", "capsule_231x87"] };
  let extensions = ["png", "jpg", "jpeg", "webp", "ico"];
  for grid in grids
  {
    for name in &custom { for ext in extensions { let file = grid.join(format!("{name}.{ext}")); if file.is_file() { return file.to_string_lossy().into_owned(); } } }
  }
  for name in names
  {
    for cache in caches
    {
      for ext in extensions
      {
        for file in [cache.join(format!("{id}_{name}.{ext}")), cache.join(id).join(format!("{name}.{ext}"))]
        { if file.is_file() { return file.to_string_lossy().into_owned(); } }
      }
      // Current Steam caches also use content-hash names within per-App-ID directories.
      if let Ok(entries) = fs::read_dir(cache.join(id))
      {
        let mut matches = Vec::new();
        for entry in entries.take(4096).flatten()
        {
          if context.is_cancelled() { return String::new(); }
          let file = entry.path();
          let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
          if (stem.starts_with(&format!("{name}_")) || stem.ends_with(&format!("_{name}")))
            && file.extension().and_then(|s| s.to_str()).is_some_and(|ext| extensions.contains(&ext)) && file.is_file() { matches.push(file); }
        }
        matches.sort(); if let Some(file) = matches.first() { return file.to_string_lossy().into_owned(); }
      }
    }
  }
  String::new()
}

pub fn import(roots: Vec<PathBuf>, context: &TaskContext) -> Result<Vec<LibraryGame>, String>
{
  let mut libraries = BTreeSet::new(); let mut caches = Vec::new(); let mut steam_roots = BTreeSet::new();
  for root in roots
  {
    context.check()?;
    let Ok(root) = root.canonicalize() else { continue; };
    if !steam_roots.insert(root.clone()) { continue; }
    libraries.insert(root.clone()); caches.push(root.join("appcache/librarycache"));
    for config in [root.join("steamapps/libraryfolders.vdf"), root.join("config/libraryfolders.vdf")]
    {
      if !config.exists() { continue; }
      match read(&config).and_then(|text| super::discovery::library_paths(&text))
      {
        Ok(paths) => for path in paths { if let Ok(path) = path.canonicalize() { libraries.insert(path); } },
        Err(error) => context.log(crate::tr!("Skipping Steam library configuration: {error}\n", error = error)),
      }
    }
    if libraries.len() > 512 { return Err(crate::tr!("Steam library count exceeds 512")); }
  }
  let (playtimes, grids) = metadata(&steam_roots.into_iter().collect::<Vec<_>>(), context);
  context.check()?;
  let mut games = Vec::new(); let mut seen = BTreeSet::new();
  for library in libraries
  {
    context.check()?;
    let apps = library.join("steamapps");
    let entries = match fs::read_dir(&apps) { Ok(entries) => entries, Err(_) => continue };
    for (index, entry) in entries.enumerate()
    {
      context.check()?; if index >= 20_000 { return Err(crate::tr!("Steam library directory exceeds the entry limit")); }
      let entry = entry.map_err(|e| e.to_string())?; let name = entry.file_name(); let name = name.to_string_lossy();
      let Some(id) = name.strip_prefix("appmanifest_").and_then(|s| s.strip_suffix(".acf")) else { continue; };
      if id.parse::<u32>().ok().filter(|id| *id > 0).is_none() { continue; }
      let result = (|| -> Result<Option<LibraryGame>, String> {
        let data = parse(&read(&entry.path())?)?;
        let Some(Value::Object(app)) = data.get("appstate") else { return Err(crate::tr!("Missing AppState")); };
        let text = |key: &str| match app.get(key) { Some(Value::Text(value)) => value.as_str(), _ => "" };
        if text("appid") != id { return Err(crate::tr!("App ID does not match the filename")); }
        let flags = text("stateflags").parse::<u32>().unwrap_or(0);
        if flags & 4 == 0 { return Ok(None); }
        let folder = Path::new(text("installdir"));
        if folder.components().count() != 1 || !matches!(folder.components().next(), Some(Component::Normal(_))) { return Err(crate::tr!("Invalid installation directory")); }
        if !apps.join("common").join(folder).is_dir() { return Ok(None); }
        let title = text("name").trim(); if title.is_empty() { return Err(crate::tr!("Game name is empty")); }
        Ok(Some(LibraryGame { name: title.into(), error: None, settings: GameSettings {
          source: "steam".into(), runner: "linux".into(), executable: "steam".into(), arguments: format!("-applaunch {id}"), steam_app_id: id.into(),
          icon_path: artwork(id, &caches, &grids, false, context), banner_path: artwork(id, &caches, &grids, true, context),
          playtime_seconds: playtimes.get(id).copied().unwrap_or(0), ..Default::default()
        } }))
      })();
      match result
      {
        Ok(Some(game)) if seen.insert(id.to_owned()) => games.push(game),
        Err(error) => context.log(crate::tr!("Skipping Steam manifest {name}: {error}\n", name = name, error = error)),
        _ => {},
      }
    }
  }
  games.sort_by_key(|game| game.name.to_lowercase()); Ok(games)
}
