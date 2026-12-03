//! StatusNotifierItem worker. This module does not access GTK or desktop widgets.
use std::{sync::mpsc::{self, Receiver, Sender}, thread, time::Duration};
use ksni::{blocking::TrayMethods, menu::StandardItem, Tray};
use crate::{context::AppContext, types::AppEvent};

enum Command
{
  Enabled(bool),
  Busy(bool),
  Games(Vec<TrayGame>),
  Shutdown,
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct TrayGame
{
  pub id:String,
  pub name:String,
  pub enabled:bool,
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
    if !enabled { self.context.tray_offline(crate::tr!("System tray disabled")); }
    let _ = self.commands.send(Command::Enabled(enabled));
  }

  pub fn set_games(&self,games:Vec<TrayGame>) {let _=self.commands.send(Command::Games(games));}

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
  let mut games=vec![];
  let mut previous_error = String::new();
  loop
  {
    if enabled && handle.is_none()
    {
      context.tray_starting();
      match (TrayItem { context: context.clone(), busy,games:games.clone() }).spawn()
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
          context.tray_offline(crate::tr!("System tray disabled"));
          previous_error.clear();
        }
      }
      Ok(Command::Busy(value)) =>
      {
        busy = value;
        if let Some(handle) = &handle { handle.update(|tray| tray.busy = busy); }
      }
      Ok(Command::Games(value))=> {
        games=value;
        if let Some(handle)=&handle {let current=games.clone();handle.update(move |tray|tray.games=current);}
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
      context.tray_offline(crate::tr!("System tray disconnected"));
      handle = None;
    }
  }
}

pub struct TrayItem
{
  pub context: AppContext,
  pub busy: bool,
  pub games:Vec<TrayGame>,
}

impl Tray for TrayItem
{
  fn id(&self) -> String { "rubbris".into() }

  fn title(&self) -> String
  {
    "Rubbris".into()
  }

  fn icon_name(&self) -> String { "rubbris".into() }

  fn icon_pixmap(&self) -> Vec<ksni::Icon>
  {
    let data = include_bytes!("../../packaging/assets/rubbris-tray.argb").to_vec();
    vec![ksni::Icon { width: 32, height: 32, data }]
  }

  fn tool_tip(&self) -> ksni::ToolTip
  {
    ksni::ToolTip { title: "Rubbris".into(), ..Default::default() }
  }

  fn activate(&mut self, _x: i32, _y: i32)
  {
    self.context.send(AppEvent::ShowWindow(ksni::current_xdg_activation_token()));
  }

  fn menu(&self) -> Vec<ksni::MenuItem<Self>>
  {
    let mut items=vec![StandardItem {label:crate::tr!("Show Window"),activate:Box::new(|tray:&mut Self|tray.activate(0,0)),..Default::default()}.into(),ksni::MenuItem::Separator];
    if self.games.is_empty() {items.push(StandardItem {label:crate::tr!("No Games"),enabled:false,..Default::default()}.into());}
    for game in &self.games {
      let id=game.id.clone();
      items.push(StandardItem {label:game.name.clone(),icon_name:"applications-games".into(),enabled:game.enabled,
        activate:Box::new(move |tray:&mut Self|tray.context.send(AppEvent::LaunchGame {id:id.clone(),token:ksni::current_xdg_activation_token()})),..Default::default()}.into());
    }
    items.extend([ksni::MenuItem::Separator,StandardItem {label:crate::tr!("Stop Current Tasks"),enabled:self.busy,activate:Box::new(|tray:&mut Self|tray.context.send(AppEvent::StopTask)),..Default::default()}.into(),StandardItem {label:crate::tr!("Quit Rubbris"),icon_name:"application-exit".into(),activate:Box::new(|tray:&mut Self|tray.context.send(AppEvent::Quit)),..Default::default()}.into()]);items
  }

  fn watcher_online(&self) { self.context.tray_online(); }

  fn watcher_offline(&self, reason: ksni::OfflineReason) -> bool
  {
    self.context.tray_offline(format!("{reason:?}"));
    true
  }
}
