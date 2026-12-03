pub use rubbris::{tr, mark, plugin_api, plugin_io};
#[path = "../plugin/mod.rs"] mod plugin;
pub use rubbris::i18n;
pub use rubbris::types;
pub use rubbris::context;
pub use rubbris::task;
#[path = "../process/mod.rs"] mod process;
#[path = "../game/mod.rs"] mod game;
#[path = "../gui/mod.rs"] mod gui;
#[path = "../service/mod.rs"] mod service;
#[path = "../runtime/mod.rs"] mod runtime;
#[path = "../net/mod.rs"] mod net;
#[path = "../storage/mod.rs"] mod storage;
pub use rubbris::util;

use gtk::prelude::*;

fn main()
{
  let _catalogs = match i18n::init()
  {
    Ok(catalogs) => Some(catalogs),
    Err(error) => { eprintln!("Translation initialization failed: {error}"); None },
  };
  let application = gtk::Application::builder()
    .application_id("io.github._0xarch.Rubbris")
    .build();
  application.connect_activate(gui::build);
  application.run();
}
