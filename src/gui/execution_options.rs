use std::collections::BTreeMap;
use adw::prelude::*;
use crate::types::ExecutionOptions;

#[derive(Clone)]
enum Input { Text(gtk::Entry), Toggle(gtk::CheckButton) }

#[derive(Clone)]
pub struct ExecutionControls
{
  pub widget: gtk::Box,
  inputs: BTreeMap<&'static str, Input>,
}

impl ExecutionControls
{
  pub fn new() -> Self
  {
    let widget = gtk::Box::new(gtk::Orientation::Vertical, 14); 
    let hint = gtk::Label::new(Some("命令支持引号，不隐式执行 shell。需 shell 语法时显式指定 /bin/sh -c。X11 桌面选项不适用于 Wayland。"));
    hint.set_wrap(true); hint.set_xalign(0.0); hint.add_css_class("dim-label"); widget.append(&hint);
    let mut inputs = BTreeMap::new();
    for (heading, fields) in [
      ("命令与脚本", vec![
        ("prefix_command", "命令前缀", false), ("manual_command", "手动脚本", false),
        ("prelaunch_command", "启动前命令", false), ("prelaunch_wait", "等待启动前命令完成", true),
        ("postexit_command", "退出后命令", false), ("terminal", "在终端中运行", true), ("terminal_app", "终端程序和参数", false)]),
      ("CPU 与运行时", vec![
        ("single_cpu", "限制 CPU 数量", true), ("limit_cpu_count", "CPU 数量（默认 1）", false),
        ("disable_runtime", "禁用库运行时", true), ("prefer_system_libs", "优先使用系统库", true),
        ("use_sniper_runtime", "使用 Steam Sniper 运行时", true), ("sniper_program", "run-in-sniper 程序路径", false),
        ("gpu", "GPU（Mesa DRI_PRIME 值或 nvidia）", false), ("ld_preload", "预加载库（LD_PRELOAD）", false), ("ld_library_path", "附加动态库目录", false)]),
      ("语言、音频与输入", vec![
        ("locale", "语言环境（例如 zh_CN.UTF-8）", false), ("pulse_latency", "降低 PulseAudio 延迟", true),
        ("sdl_gamecontrollerconfig", "SDL 手柄映射或映射文件路径", false), ("sdl_video_fullscreen", "SDL 全屏显示器序号", false),
        ("antimicro_config", "AntiMicroX 配置路径", false), ("disable_screen_saver", "游戏运行时抑制屏保", true)]),
      ("进程管理", vec![
        ("include_processes", "纳入监控的进程名（空格分隔）", false), ("exclude_processes", "排除监控的进程名（空格分隔）", false),
        ("killswitch", "删除后停止游戏的文件路径", false)]),
      ("X11 桌面", vec![
        ("display", "仅启用指定显示器（off / primary / 显示器名称）", false), ("resolution", "桌面分辨率（off / 宽x高）", false),
        ("reset_desktop", "退出后恢复桌面显示设置", true), ("use_us_layout", "运行时切换 US 键盘布局", true),
        ("disable_compositor", "运行时暂停 KWin 合成器", true)]),
    ]
    {
      let section = super::widgets::group(heading, "");
      for (key, label, boolean) in fields
      {
        if boolean
        {
          let control = gtk::CheckButton::new(); section.add(&super::widgets::toggle(label, &control)); inputs.insert(key, Input::Toggle(control));
        }
        else
        {
          let control = super::entry(label); section.add(&super::field(label, &control)); inputs.insert(key, Input::Text(control));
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
      }
    }
  }

  pub fn read(&self) -> Result<ExecutionOptions, String>
  {
    let values: serde_json::Map<_, _> = self.inputs.iter().map(|(key, input)| ((*key).to_string(), match input
    {
      Input::Text(entry) => serde_json::Value::String(entry.text().to_string()),
      Input::Toggle(toggle) => serde_json::Value::Bool(toggle.is_active()),
    })).collect();
    serde_json::from_value(serde_json::Value::Object(values)).map_err(|e| e.to_string())
  }
}
