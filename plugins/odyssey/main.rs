#[path="../classic/mod.rs"] mod classic;
fn main()
{
  if let Err(error)=rubbris::plugin_sdk::serve(include_str!("manifest.json"),classic::prepare) {eprintln!("{error}");std::process::exit(1);}
}
