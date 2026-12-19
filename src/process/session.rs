// Wine launchers can leave an executable in a new session. Limit monitoring
// and cancellation to processes that inherited this particular launch marker.
use std::{fs, os::fd::{AsRawFd, FromRawFd, OwnedFd}, time::{Duration, Instant}};
use crate::types::LaunchSpec;

pub struct Session
{
  marker: String,
  include: Vec<String>,
  exclude: Vec<String>,
}

impl Session
{
  pub fn tag(command: &mut std::process::Command, spec: &LaunchSpec) -> Option<Self>
  {
    if !spec.environment.contains_key("WINEPREFIX") { return None; }
    let id = fs::read_to_string("/proc/sys/kernel/random/uuid").ok()?;
    command.env("RUBBRIS_WINE_SESSION", id.trim());
    Some(Self {
      marker: format!("RUBBRIS_WINE_SESSION={}", id.trim()),
      include: crate::util::arguments(&spec.execution.include_processes).unwrap_or_default(),
      exclude: crate::util::arguments(&spec.execution.exclude_processes).unwrap_or_default(),
    })
  }

  fn detached(&self, group: i32, stop: bool) -> Vec<OwnedFd>
  {
    let Ok(entries) = fs::read_dir("/proc") else { return Vec::new(); };
    let mut result = Vec::new();
    for entry in entries.flatten()
    {
      let Ok(pid) = entry.file_name().to_string_lossy().parse::<i32>() else { continue; };
      let path = entry.path();
      let Ok(stat) = fs::read_to_string(path.join("stat")) else { continue; };
      let Some((head, fields)) = stat.rsplit_once(") ") else { continue; };
      let Some((_, name)) = head.split_once('(') else { continue; };
      if fields.starts_with('Z') || fields.split_whitespace().nth(2).and_then(|v| v.parse().ok()) == Some(group) { continue; }
      let named = |value: &String| value.chars().take(15).eq(name.chars());
      let included = self.include.iter().any(named);
      if !included && !stop && (self.exclude.iter().any(named) || matches!(name,
        "wineserver" | "wineserver64" | "services.exe" | "winedevice.exe" | "rpcss.exe" |
        "explorer.exe" | "plugplay.exe" | "wineboot.exe" | "svchost.exe")) { continue; }
      let wine = fs::read_link(path.join("exe")).ok().is_some_and(|exe| {
        let filename = exe.file_name().unwrap_or_default().to_string_lossy();
        matches!(filename.as_ref(), "wine" | "wine64" | "wine-preloader" | "wine64-preloader")
          || filename.starts_with("pressure-vessel") || filename.starts_with("gamescope")
      });
      if !wine && !included && !name.to_ascii_lowercase().ends_with(".exe") { continue; }
      // Open before checking membership. A PID reused after the read cannot
      // redirect a stop request to a different application.
      let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0u32) };
      if fd < 0 { continue; }
      let fd = unsafe { OwnedFd::from_raw_fd(fd as i32) };
      if fs::read(path.join("environ")).is_ok_and(|bytes| bytes.split(|b| *b == 0).any(|s| s == self.marker.as_bytes()))
      {
        result.push(fd);
        if !stop { break; }
      }
    }
    result
  }

  pub fn active(&self, group: i32) -> bool { !self.detached(group, false).is_empty() }

  pub fn stop(&self, group: i32)
  {
    let signal = |fd: &OwnedFd, value: i32| unsafe {
      libc::syscall(libc::SYS_pidfd_send_signal, fd.as_raw_fd(), value, std::ptr::null::<libc::siginfo_t>(), 0u32)
    };
    let mut detached = self.detached(group, true);
    for fd in &detached { signal(fd, libc::SIGTERM); }
    let deadline = Instant::now() + Duration::from_secs(2);
    while !detached.is_empty() && Instant::now() < deadline
    {
      std::thread::sleep(Duration::from_millis(50));
      detached.retain(|fd| signal(fd, 0) == 0);
    }
    for fd in &detached { signal(fd, libc::SIGKILL); }
  }
}
