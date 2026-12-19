//! Minimal read-only SQLite adapter. Handles are scoped with RAII.
use std::{ffi::{CStr, CString, c_char, c_int, c_void}, path::Path, os::unix::ffi::OsStrExt};

#[link(name = "sqlite3")]
unsafe extern "C"
{
  fn sqlite3_open_v2(path: *const c_char, db: *mut *mut c_void, flags: c_int, vfs: *const c_char) -> c_int;
  fn sqlite3_close(db: *mut c_void) -> c_int;
  fn sqlite3_errmsg(db: *mut c_void) -> *const c_char;
  fn sqlite3_busy_timeout(db: *mut c_void, milliseconds: c_int) -> c_int;
  fn sqlite3_prepare_v2(db: *mut c_void, sql: *const c_char, length: c_int, statement: *mut *mut c_void, tail: *mut *const c_char) -> c_int;
  fn sqlite3_step(statement: *mut c_void) -> c_int;
  fn sqlite3_column_text(statement: *mut c_void, column: c_int) -> *const u8;
  fn sqlite3_finalize(statement: *mut c_void) -> c_int;
}
struct Database(*mut c_void);
impl Drop for Database { fn drop(&mut self) { unsafe { sqlite3_close(self.0); } } }
struct Statement(*mut c_void);
impl Drop for Statement { fn drop(&mut self) { unsafe { sqlite3_finalize(self.0); } } }
impl Database
{
  fn error(&self) -> String { unsafe { CStr::from_ptr(sqlite3_errmsg(self.0)).to_string_lossy().into_owned() } }
}

pub fn read_games(path: &Path) -> Result<Vec<[String; 9]>, String>
{
  let path = CString::new(path.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
  let mut pointer = std::ptr::null_mut();
  // SQLite owns returned handles until close/finalize. Text is copied before stepping.
  let result = unsafe { sqlite3_open_v2(path.as_ptr(), &mut pointer, 1, std::ptr::null()) };
  if pointer.is_null() { return Err(crate::tr!("Cannot allocate an SQLite connection")); }
  let db = Database(pointer);
  if result != 0 { return Err(db.error()); }
  unsafe { sqlite3_busy_timeout(db.0, 2000); }
  // Lutris renamed appid to service_id. Keep older databases readable even
  // when their schema predates playtime and platform metadata.
  let mut pointer = std::ptr::null_mut();
  let mut result = 1;
  for query in [
    c"SELECT name, runner, configpath, directory, executable, slug, playtime, service, service_id FROM games WHERE installed = 1 ORDER BY name COLLATE NOCASE",
    c"SELECT name, runner, configpath, directory, executable, slug, playtime, service, appid FROM games WHERE installed = 1 ORDER BY name COLLATE NOCASE",
    c"SELECT name, runner, configpath, directory, executable, slug, playtime, '', '' FROM games WHERE installed = 1 ORDER BY name COLLATE NOCASE",
    c"SELECT name, runner, configpath, directory, executable, '', 0, '', '' FROM games WHERE installed = 1 ORDER BY name COLLATE NOCASE",
  ]
  {
    result = unsafe { sqlite3_prepare_v2(db.0, query.as_ptr(), -1, &mut pointer, std::ptr::null_mut()) };
    if result == 0 { break; }
    if !pointer.is_null() { unsafe { sqlite3_finalize(pointer); } pointer = std::ptr::null_mut(); }
  }
  if result != 0 { return Err(db.error()); }
  let statement = Statement(pointer);
  let mut rows = vec![];
  loop
  {
    match unsafe { sqlite3_step(statement.0) }
    {
      100 => rows.push(std::array::from_fn(|column| unsafe
      {
        let text = sqlite3_column_text(statement.0, column as c_int);
        if text.is_null() { String::new() } else { CStr::from_ptr(text.cast()).to_string_lossy().into_owned() }
      })),
      101 => return Ok(rows),
      _ => return Err(db.error()),
    }
  }
}
