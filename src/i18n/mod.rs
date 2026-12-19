use std::ffi::{CStr, CString};

const EMBEDDED_CATALOGS: &[(&str, &[u8])] = &[
  ("zh_CN", include_bytes!(concat!(env!("OUT_DIR"), "/locale/zh_CN/LC_MESSAGES/rubbris.mo"))),
];

unsafe extern "C"
{
  fn bindtextdomain(domain: *const libc::c_char, directory: *const libc::c_char) -> *mut libc::c_char;
  fn bind_textdomain_codeset(domain: *const libc::c_char, codeset: *const libc::c_char) -> *mut libc::c_char;
  fn dgettext(domain: *const libc::c_char, message: *const libc::c_char) -> *mut libc::c_char;
}

#[must_use = "Keep the catalogs alive until the application exits"]
pub struct Catalogs
{
  _temporary: Option<tempfile::TempDir>,
}

// Call before GTK and background workers: gettext reads the process locale.
pub fn init() -> Result<Catalogs, String>
{
  unsafe { libc::setlocale(libc::LC_ALL, c"".as_ptr()); }
  let (directory, temporary) = if let Some(directory) = std::env::var_os("RUBBRIS_LOCALEDIR")
  {
    (std::path::PathBuf::from(directory), None)
  }
  else
  {
    // Embedded copies keep cargo run and relocatable installations equivalent.
    let temporary = tempfile::Builder::new().prefix("rubbris-locales-").tempdir().map_err(|error| error.to_string())?;
    for (language, bytes) in EMBEDDED_CATALOGS
    {
      let path = temporary.path().join(language).join("LC_MESSAGES");
      std::fs::create_dir_all(&path).map_err(|error| error.to_string())?;
      std::fs::write(path.join("rubbris.mo"), bytes).map_err(|error| error.to_string())?;
    }
    (temporary.path().to_path_buf(), Some(temporary))
  };
  use std::os::unix::ffi::OsStrExt;
  let directory = CString::new(directory.as_os_str().as_bytes()).map_err(|error| error.to_string())?;
  unsafe
  {
    if bindtextdomain(c"rubbris".as_ptr(), directory.as_ptr()).is_null()
      || bind_textdomain_codeset(c"rubbris".as_ptr(), c"UTF-8".as_ptr()).is_null()
    { return Err("Could not initialize gettext catalogs".into()); }
  }
  Ok(Catalogs { _temporary: temporary })
}

pub fn gettext(message: &str) -> String
{
  if message.is_empty() { return String::new(); }
  let Ok(input) = CString::new(message) else { return message.into(); };
  let translated = unsafe { dgettext(c"rubbris".as_ptr(), input.as_ptr()) };
  if translated.is_null() { message.into() }
  else { unsafe { CStr::from_ptr(translated) }.to_string_lossy().into_owned() }
}

// Substitute once: an argument containing another placeholder stays literal.
pub fn format(message: &str, arguments: &[(&str, String)]) -> String
{
  let translated = gettext(message);
  let mut result = String::with_capacity(translated.len());
  let mut rest = translated.as_str();
  while let Some(start) = rest.find('{')
  {
    result.push_str(&rest[..start]);
    let tail = &rest[start..];
    if let Some(end) = tail.find('}')
      && let Some((_, value)) = arguments.iter().find(|(name, _)| *name == &tail[1..end])
    { result.push_str(value); rest = &tail[end + 1..]; }
    else { result.push('{'); rest = &tail[1..]; }
  }
  result.push_str(rest);
  result
}

#[macro_export]
macro_rules! tr
{
  ($message:expr $(,)?) => { $crate::i18n::gettext($message) };
  ($message:expr, $($name:ident = $value:expr),+ $(,)?) => {
    $crate::i18n::format($message, &[$((stringify!($name), ($value).to_string())),+])
  };
}

// Mark deferred translations such as const table labels without evaluating gettext.
#[macro_export]
macro_rules! mark
{
  ($message:literal) => { $message };
}

pub fn bind_plugin(id: &str, directory: &std::path::Path) -> Result<(), String>
{
  use std::os::unix::ffi::OsStrExt;
  let domain=CString::new(format!("rubbris-plugin.{id}")).map_err(|e|e.to_string())?;
  let directory=CString::new(directory.as_os_str().as_bytes()).map_err(|e|e.to_string())?;
  unsafe {
    if bindtextdomain(domain.as_ptr(),directory.as_ptr()).is_null() || bind_textdomain_codeset(domain.as_ptr(),c"UTF-8".as_ptr()).is_null() {return Err("Failed to bind plugin translations".into());}
  }
  Ok(())
}

pub fn plugin_gettext(id: &str, message: &str) -> String
{
  if message.is_empty() { return String::new(); }
  let Ok(domain)=CString::new(format!("rubbris-plugin.{id}")) else {return message.into();};
  let Ok(input)=CString::new(message) else {return message.into();};
  let translated=unsafe {dgettext(domain.as_ptr(),input.as_ptr())};
  if translated.is_null() {message.into()} else {unsafe {CStr::from_ptr(translated)}.to_string_lossy().into_owned()}
}
