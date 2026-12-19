use std::{env, process::{Command, Stdio}, sync::OnceLock};

pub(super) fn esync_supported() -> bool
{
  // Wine can raise the soft limit up to the hard limit on its own.
  let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
  unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) == 0 && limit.rlim_max >= 524_288 }
}

pub(super) fn fsync_supported() -> bool
{
  // An empty futex_waitv is a nonblocking probe. Modern kernels return
  // EINVAL, pre-5.16 kernels without a backport return ENOSYS.
  unsafe { libc::syscall(libc::SYS_futex_waitv, 0usize, 0usize, 0usize, 0usize, 0usize); }
  if std::io::Error::last_os_error().raw_os_error() == Some(libc::EINVAL) { return true; }
  // Older patched kernels provided FUTEX_WAIT_MULTIPLE instead.
  [31, 13].into_iter().any(|op| {
    unsafe { libc::syscall(libc::SYS_futex, 0usize, op, 0usize, 0usize, 0usize, 0usize); }
    matches!(std::io::Error::last_os_error().raw_os_error(), Some(libc::EINVAL | libc::EFAULT))
  })
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Vulkan { Unknown, Missing, Legacy, Modern }

fn detect_vulkan() -> Vulkan
{
  // Keep the driver probe out of the GTK process. Missing optional tools
  // or an inconclusive probe must not disable the user's configured DXVK.
  if env::var_os("LUTRIS_NO_VKQUERY").is_some() { return Vulkan::Unknown; }
  let Ok(info) = crate::util::executable("vulkaninfo") else { return Vulkan::Unknown; };
  let Ok(timeout) = crate::util::executable("timeout") else { return Vulkan::Unknown; };
  let Ok(output) = Command::new(timeout).args(["-k", "1", "4"]).arg(info).arg("--summary")
    .env("LC_ALL", "C").env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY")
    .stdin(Stdio::null()).output() else { return Vulkan::Unknown; };
  if !output.status.success()
  {
    let error = String::from_utf8_lossy(&output.stderr);
    if ["ERROR_INCOMPATIBLE_DRIVER", "Found no drivers", "no valid GPUs", "libvulkan.so.1: cannot open"]
      .iter().any(|reason| error.contains(reason)) { return Vulkan::Missing; }
    return Vulkan::Unknown;
  }
  let text = String::from_utf8_lossy(&output.stdout);
  let version = |s: &str| {
    let mut parts = s.trim().split('.');
    Some((parts.next()?.parse::<u32>().ok()?, parts.next()?.parse::<u32>().ok()?))
  };
  let instance = text.lines().find_map(|line| version(line.strip_prefix("Vulkan Instance Version:")?));
  let gpu = text.lines().find_map(|line| version(line.trim().strip_prefix("apiVersion")?.trim().strip_prefix('=')?));
  if gpu.is_none() { return if text.contains("Devices:") { Vulkan::Missing } else { Vulkan::Unknown }; }
  if instance.into_iter().chain(gpu).any(|v| v < (1, 3)) { Vulkan::Legacy } else { Vulkan::Modern }
}

fn vulkan() -> Vulkan
{
  static CAPABILITY: OnceLock<Vulkan> = OnceLock::new();
  *CAPABILITY.get_or_init(detect_vulkan)
}

pub fn vulkan_supported() -> bool { vulkan() != Vulkan::Missing }
pub(super) fn legacy_vulkan() -> bool { vulkan() == Vulkan::Legacy }

// Only rule out builds with a known PE driver layout. System Wine may keep
// drivers in distribution-specific multiarch folders.
pub fn wayland_supported(files: &std::path::Path) -> bool
{
  let mut known = false;
  for lib in ["lib", "lib64"]
  {
    for arch in ["x86_64-windows", "i386-windows", "aarch64-windows"]
    {
      let path = files.join(lib).join("wine").join(arch);
      if path.join("winewayland.drv").is_file() { return true; }
      known |= path.is_dir();
    }
  }
  !known
}
