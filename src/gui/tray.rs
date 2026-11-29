//! StatusNotifierItem worker. This module does not access GTK or desktop widgets.
use std::{sync::mpsc::{self, Receiver, Sender}, thread, time::Duration};
use ksni::{blocking::TrayMethods, menu::StandardItem, Tray};
use crate::{context::AppContext, types::AppEvent};

enum Command
{
  Enabled(bool),
  Busy(bool),
  Shutdown,
}

pub struct TrayController
{
  commands: Sender<Command>,
  pub context: AppContext,
}

impl TrayController
{
  pub fn start() -> (Self, Receiver<AppEvent>)
  {
    let (events, receive) = mpsc::sync_channel(256);
    let context = AppContext::new(events);
    let (commands, receiver) = mpsc::channel();
    let worker_context = context.clone();
    thread::spawn(move || worker(receiver, worker_context));
    (Self { commands, context }, receive)
  }

  pub fn set_enabled(&self, enabled: bool)
  {
    if !enabled { self.context.tray_offline("托盘已禁用".into()); }
    let _ = self.commands.send(Command::Enabled(enabled));
  }

  pub fn set_busy(&self, busy: bool)
  {
    let _ = self.commands.send(Command::Busy(busy));
  }
}

impl Drop for TrayController
{
  fn drop(&mut self)
  {
    let _ = self.commands.send(Command::Shutdown);
  }
}

fn worker(receiver: Receiver<Command>, context: AppContext)
{
  let mut handle: Option<ksni::blocking::Handle<TrayItem>> = None;
  let mut enabled = false;
  let mut busy = false;
  let mut previous_error = String::new();
  loop
  {
    if enabled && handle.is_none()
    {
      context.tray_starting();
      match (TrayItem { context: context.clone(), busy }).spawn()
      {
        Ok(started) =>
        {
          context.tray_registered();
          previous_error.clear();
          handle = Some(started);
        }
        Err(error) =>
        {
          let reason = error.to_string();
          // Reconnection runs in the worker, not on GTK's main thread.
          if reason != previous_error { context.tray_offline(reason.clone()); }
          previous_error = reason;
        }
      }
    }
    match receiver.recv_timeout(Duration::from_secs(3))
    {
      Ok(Command::Enabled(value)) =>
      {
        enabled = value;
        if !enabled
        {
          if let Some(handle) = handle.take() { handle.shutdown().wait(); }
          context.tray_offline("托盘已禁用".into());
          previous_error.clear();
        }
      }
      Ok(Command::Busy(value)) =>
      {
        busy = value;
        if let Some(handle) = &handle { handle.update(|tray| tray.busy = busy); }
      }
      Ok(Command::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) =>
      {
        if let Some(handle) = &handle { handle.shutdown().wait(); }
        break;
      }
      Err(mpsc::RecvTimeoutError::Timeout) => {},
    }
    if handle.as_ref().is_some_and(|handle| handle.is_closed())
    {
      context.tray_offline("托盘连接已断开".into());
      handle = None;
    }
  }
}

pub struct TrayItem
{
  pub context: AppContext,
  pub busy: bool,
}

impl Tray for TrayItem
{
  fn id(&self) -> String { "rubbris".into() }

  fn title(&self) -> String
  {
    if self.busy { "Rubbris · 任务运行中" } else { "Rubbris · 就绪" }.into()
  }

  fn icon_name(&self) -> String { "applications-games".into() }

  fn icon_pixmap(&self) -> Vec<ksni::Icon>
  {
    // Self-contained ARGB fallback, independent of the host's icon theme.
    let mut data = vec![0u8; 32 * 32 * 4];
    for y in 4..28
    {
      for x in 4..28
      {
        let color = if (9..12).contains(&x) && (11..20).contains(&y)
          || (6..15).contains(&x) && (14..17).contains(&y)
          || (21..24).contains(&x) && (11..14).contains(&y)
          || (24..27).contains(&x) && (17..20).contains(&y)
        { [255, 240, 245, 255] } else { [255, 44, 90, 170] };
        data[(y * 32 + x) * 4..(y * 32 + x + 1) * 4].copy_from_slice(&color);
      }
    }
    vec![ksni::Icon { width: 32, height: 32, data }]
  }

  fn tool_tip(&self) -> ksni::ToolTip
  {
    ksni::ToolTip { title: self.title(), description: "显示窗口、停止当前任务或退出 Rubbris".into(), ..Default::default() }
  }

  fn activate(&mut self, _x: i32, _y: i32)
  {
    self.context.send(AppEvent::ShowWindow(ksni::current_xdg_activation_token()));
  }

  fn menu(&self) -> Vec<ksni::MenuItem<Self>>
  {
    vec![
      StandardItem {
        label: "显示窗口".into(),
        activate: Box::new(|tray: &mut Self| tray.activate(0, 0)),
        ..Default::default()
      }.into(),
      StandardItem {
        label: "停止当前任务".into(), enabled: self.busy,
        activate: Box::new(|tray: &mut Self| tray.context.send(AppEvent::StopTask)),
        ..Default::default()
      }.into(),
      ksni::MenuItem::Separator,
      StandardItem {
        label: "退出 Rubbris".into(), icon_name: "application-exit".into(),
        activate: Box::new(|tray: &mut Self| tray.context.send(AppEvent::Quit)),
        ..Default::default()
      }.into(),
    ]
  }

  fn watcher_online(&self) { self.context.tray_online(); }

  fn watcher_offline(&self, reason: ksni::OfflineReason) -> bool
  {
    self.context.tray_offline(format!("{reason:?}"));
    true
  }
}
