use std::collections::BTreeMap;
use adw::prelude::*;
use crate::types::ExecutionOptions;

#[derive(Clone)]
enum Input { Text(gtk::Entry), Toggle(gtk::Switch), Number(adw::SpinRow,i32) }

#[derive(Clone)]
pub struct ExecutionControls
{
  pub widget: gtk::Box,
  inputs: BTreeMap<&'static str, Input>,
}

impl ExecutionControls
{
  pub fn new(parent:&gtk::Window) -> Self
  {
    let widget = gtk::Box::new(gtk::Orientation::Vertical, 14);
    let hint = gtk::Label::new(Some(crate::tr!("Commands support quotes and do not implicitly invoke a shell. Specify /bin/sh -c for shell syntax. X11 desktop options do not apply to Wayland.").as_str()));
    hint.set_wrap(true); hint.set_xalign(0.0); hint.add_css_class("dim-label"); widget.append(&hint);
    let mut inputs = BTreeMap::new();
    for (heading, fields) in [
      (crate::tr!("Commands and Scripts").as_str(), vec![
        ("prefix_command", crate::tr!("Command prefix").as_str(), false), ("manual_command", crate::tr!("Manual script").as_str(), false),
        ("prelaunch_command", crate::tr!("Pre-launch command").as_str(), false), ("prelaunch_wait", crate::tr!("Wait for pre-launch command").as_str(), true),
        ("postexit_command", crate::tr!("Post-exit command").as_str(), false), ("terminal", crate::tr!("Run in a terminal").as_str(), true), ("terminal_app", crate::tr!("Terminal executable and arguments").as_str(), false)]),
      (crate::tr!("CPU and Runtime").as_str(), vec![
        ("single_cpu", crate::tr!("Limit CPU count").as_str(), true), ("limit_cpu_count", crate::tr!("CPU count (default: 1)").as_str(), false),
        ("disable_runtime", crate::tr!("Disable library runtime").as_str(), true), ("prefer_system_libs", crate::tr!("Prefer system libraries").as_str(), true),
        ("use_sniper_runtime", crate::tr!("Use Steam Sniper runtime").as_str(), true), ("sniper_program", crate::tr!("run-in-sniper executable path").as_str(), false),
        ("gpu", crate::tr!("GPU (Mesa DRI_PRIME value or nvidia)").as_str(), false), ("ld_preload", crate::tr!("Preloaded libraries (LD_PRELOAD)").as_str(), false), ("ld_library_path", crate::tr!("Additional library directories").as_str(), false)]),
      (crate::tr!("Language, Audio and Input").as_str(), vec![
        ("locale", crate::tr!("Locale (e.g. zh_CN.UTF-8)").as_str(), false), ("pulse_latency", crate::tr!("Reduce PulseAudio latency").as_str(), true),
        ("sdl_gamecontrollerconfig", crate::tr!("SDL controller mapping or mapping file path").as_str(), false), ("sdl_video_fullscreen", crate::tr!("SDL fullscreen display index").as_str(), false),
        ("antimicro_config", crate::tr!("AntiMicroX configuration path").as_str(), false), ("disable_screen_saver", crate::tr!("Inhibit screen saver while running").as_str(), true)]),
      (crate::tr!("Process Management").as_str(), vec![
        ("include_processes", crate::tr!("Monitored process names (space-separated)").as_str(), false), ("exclude_processes", crate::tr!("Excluded process names (space-separated)").as_str(), false),
        ("killswitch", crate::tr!("Stop game when this file is removed").as_str(), false)]),
      (crate::tr!("X11 Desktop").as_str(), vec![
        ("display", crate::tr!("Enable only this display (off / primary / display name)").as_str(), false), ("resolution", crate::tr!("Desktop resolution (off / widthxheight)").as_str(), false),
        ("reset_desktop", crate::tr!("Restore desktop display settings on exit").as_str(), true), ("use_us_layout", crate::tr!("Use US keyboard layout while running").as_str(), true),
        ("disable_compositor", crate::tr!("Suspend KWin compositor while running").as_str(), true)]),
    ]
    {
      let section = super::widgets::group(heading, "");
      for (key, label, boolean) in fields
      {
        if boolean
        {
          let control = gtk::Switch::new(); section.add(&super::widgets::toggle(label, &control)); inputs.insert(key, Input::Toggle(control));
        }
        else
        {
          if matches!(key,"limit_cpu_count"|"sdl_video_fullscreen") {
            let sentinel=if key=="limit_cpu_count" {0}else{-1};
            let control=adw::SpinRow::builder().title(label).subtitle(if sentinel==0 {crate::tr!("0 uses the default")}else{crate::tr!("−1 uses the default")}).adjustment(&gtk::Adjustment::new(sentinel as f64,sentinel as f64,if sentinel==0 {1024.0}else{64.0},1.0,10.0,0.0)).digits(0).build();
            section.add(&control);inputs.insert(key,Input::Number(control,sentinel));
          } else {
            let control=super::entry(label);let row=super::widgets::entry_row(label,&control);
            if matches!(key,"antimicro_config"|"killswitch"|"sniper_program") {super::append_file_button(parent,&row,&control,false);}
            section.add(&row);inputs.insert(key,Input::Text(control));
          }
        }
      }
      widget.append(&section);
    }
    Self { widget, inputs }
  }

  pub fn load(&self, options: &ExecutionOptions)
  {
    let value = serde_json::to_value(options).expect("ExecutionOptions is serializable");
    for (key, input) in &self.inputs
    {
      match input
      {
        Input::Text(entry) => entry.set_text(value[key].as_str().unwrap_or("")),
        Input::Toggle(toggle) => toggle.set_active(value[key].as_bool().unwrap_or(false)),
        Input::Number(row,sentinel)=>row.set_value(value[key].as_str().and_then(|value|value.parse::<i32>().ok()).unwrap_or(*sentinel) as f64),
      }
    }
  }

  pub fn read(&self) -> Result<ExecutionOptions, String>
  {
    let values: serde_json::Map<_, _> = self.inputs.iter().map(|(key, input)| ((*key).to_string(), match input
    {
      Input::Text(entry) => serde_json::Value::String(entry.text().to_string()),
      Input::Toggle(toggle) => serde_json::Value::Bool(toggle.is_active()),
      Input::Number(row,sentinel)=>serde_json::Value::String(if row.value() as i32==*sentinel {String::new()}else{(row.value() as i32).to_string()}),
    })).collect();
    serde_json::from_value(serde_json::Value::Object(values)).map_err(|e| e.to_string())
  }
}
