fn main()
{
  for file in ["icons.gresource.xml", "rubbris.svg", "rubbris-symbolic.svg"]
  { println!("cargo:rerun-if-changed=packaging/assets/{file}"); }
  let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
  let status = std::process::Command::new("glib-compile-resources")
    .args(["--sourcedir=packaging/assets", "packaging/assets/icons.gresource.xml", "--target"])
    .arg(output.join("icons.gresource")).status().expect("glib-compile-resources is required");
  assert!(status.success(), "failed to compile icon resources");
}
