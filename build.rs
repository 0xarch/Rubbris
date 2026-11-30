fn main()
{
  for file in ["icons.gresource.xml", "rubbris.svg", "rubbris-symbolic.svg"]
  { println!("cargo:rerun-if-changed=packaging/assets/{file}"); }
  let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
  println!("cargo:rerun-if-changed=po");
  const LANGUAGES: &[&str] = &["zh_CN"];
  for language in LANGUAGES
  {
    let directory = output.join("locale").join(language).join("LC_MESSAGES");
    std::fs::create_dir_all(&directory).expect("locale output directory");
    let status = std::process::Command::new("msgfmt")
      .args(["--check", "--check-format", "-o"]).arg(directory.join("rubbris.mo"))
      .arg(format!("po/{language}.po")).status().expect("GNU gettext msgfmt is required");
    assert!(status.success(), "failed to compile {language} translations");
  }
  let status = std::process::Command::new("glib-compile-resources")
    .args(["--sourcedir=packaging/assets", "packaging/assets/icons.gresource.xml", "--target"])
    .arg(output.join("icons.gresource")).status().expect("glib-compile-resources is required");
  assert!(status.success(), "failed to compile icon resources");
}
