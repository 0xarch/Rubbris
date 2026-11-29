use std::{path::Path, process::{Command, ExitCode}};

fn run(root: &Path, script: &str, args: &[&str]) -> Result<(), String>
{
  let status = Command::new("bash").arg(root.join(script)).args(args).current_dir(root)
    .status().map_err(|error| error.to_string())?;
  if status.success() { Ok(()) } else { Err(format!("{script} failed: {status}")) }
}

fn main() -> ExitCode
{
  let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace root");
  let command = std::env::args().nth(1).unwrap_or_else(|| "help".into());
  let result = match command.as_str()
  {
    "release" => run(root, "scripts/build/build.sh", &["release"]),
    "release-package" => run(root, "scripts/build/release.sh", &[]),
    "release-arch" => run(root, "scripts/build/release.sh", &["arch"]),
    "release-debian" => run(root, "scripts/build/release.sh", &["debian"]),
    "release-ubuntu" => run(root, "scripts/build/release.sh", &["ubuntu"]),
    "release-fedora" => run(root, "scripts/build/release.sh", &["fedora"]),
    _ => { eprintln!("Commands: cargo release | cargo release-package | cargo release-arch | cargo release-debian | cargo release-ubuntu | cargo release-fedora"); return ExitCode::FAILURE; }
  };
  match result { Ok(()) => ExitCode::SUCCESS, Err(error) => { eprintln!("{error}"); ExitCode::FAILURE } }
}
