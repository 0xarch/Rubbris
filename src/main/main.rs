#[path = "../i18n/mod.rs"] mod i18n;
#[path = "../types/mod.rs"] mod types;
#[path = "../context/mod.rs"] mod context;
#[path = "../task/mod.rs"] mod task;
#[path = "../process/mod.rs"] mod process;
#[path = "../game/mod.rs"] mod game;
#[path = "../gui/mod.rs"] mod gui;
#[path = "../service/mod.rs"] mod service;
#[path = "../runtime/mod.rs"] mod runtime;
#[path = "../net/mod.rs"] mod net;
#[path = "../storage/mod.rs"] mod storage;
#[path = "../util/mod.rs"] mod util;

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
