mod task_indicator { include!("task_indicator.rs"); }
use task_indicator::{Indicator, Symbol};
use std::{cell::{Cell, RefCell}, rc::Rc, time::Instant};
use gtk::prelude::*;

fn indicator_ring(symbol:Rc<Cell<Symbol>>,fraction:Rc<Cell<Option<f64>>>,phase:Rc<Cell<f64>>)->gtk::DrawingArea
{
  let draw_symbol=symbol;let draw_phase=phase;let state=fraction;
  let ring=gtk::DrawingArea::builder().content_width(24).content_height(24).build();
    ring.set_draw_func(move |area, cr, width, height| {
      let color = area.style_context().color();
      let x = width as f64 / 2.0; let y = height as f64 / 2.0;
      cr.set_line_width(2.5);
      cr.set_line_cap(gtk::cairo::LineCap::Round);
      if matches!(draw_symbol.get(), Symbol::Success | Symbol::Failure)
      {
        cr.set_source_rgba(color.red() as f64, color.green() as f64, color.blue() as f64, 1.0);
        cr.arc(x, y, 8.0, 0.0, std::f64::consts::TAU); let _ = cr.stroke();
        if draw_symbol.get() == Symbol::Success
        {
          cr.move_to(x - 4.0, y); cr.line_to(x - 1.0, y + 3.0); cr.line_to(x + 4.0, y - 3.0); let _ = cr.stroke();
        }
        else
        {
          cr.move_to(x, y - 4.0); cr.line_to(x, y); let _ = cr.stroke();
          cr.arc(x, y + 4.0, 1.0, 0.0, std::f64::consts::TAU); let _ = cr.fill();
        }
        return;
      }
      cr.set_source_rgba(color.red() as f64, color.green() as f64, color.blue() as f64, 0.2);
      cr.arc(x, y, 8.0, 0.0, std::f64::consts::TAU); let _ = cr.stroke();
      let (start, value): (f64, f64) = match state.get()
      {
        Some(value) => (-std::f64::consts::FRAC_PI_2, value),
        None => (draw_phase.get() * std::f64::consts::TAU, 0.28),
      };
      cr.set_source_rgba(color.red() as f64, color.green() as f64, color.blue() as f64, 1.0);
      cr.arc(x, y, 8.0, start, start + value.clamp(0.0, 1.0) * std::f64::consts::TAU); let _ = cr.stroke();
    });
  ring
}

struct Mirror
{
  button:gtk::Button,
  ring:gtk::DrawingArea,
  icon:gtk::Image,
  visual:gtk::Stack,
}

pub struct TaskPanel
{
  pub button: gtk::Button,
  pub window: gtk::Window,
  pub history_window: gtk::Window,
  pub log_window: gtk::Window,
  pub list: gtk::ListBox,
  current: gtk::TextBuffer,
  running_row: gtk::ListBoxRow,
  empty: gtk::Label,
  history: gtk::TextBuffer,
  recording: Cell<bool>,
  sequence: Cell<u64>,
  pub status: gtk::Label,
  pub progress: gtk::ProgressBar,
  pub stop: gtk::Button,
  ring: gtk::DrawingArea,
  fraction: Rc<Cell<Option<f64>>>,
  phase: Rc<Cell<f64>>,
  indicator: Rc<RefCell<Indicator>>,
  symbol: Rc<Cell<Symbol>>,
  icon: gtk::Image,
  visual: gtk::Stack,
  pub determinate: Cell<bool>,
  mirrors:RefCell<Vec<Mirror>>,
  summary: gtk::Label,
}

impl TaskPanel
{
  pub fn new(parent: &gtk::ApplicationWindow) -> Self
  {
    let indicator = Rc::new(RefCell::new(Indicator::default()));
    let symbol = Rc::new(Cell::new(Symbol::Task));
    let fraction = Rc::new(Cell::new(Some(0.0)));
    let phase = Rc::new(Cell::new(0.0));
    let ring=indicator_ring(symbol.clone(),fraction.clone(),phase.clone());
    let icon = gtk::Image::from_icon_name("view-list-symbolic"); icon.set_pixel_size(20);
    let visual = gtk::Stack::new(); visual.add_named(&icon, Some("task")); visual.add_named(&ring, Some("indicator"));
    let summary = gtk::Label::new(Some(crate::tr!("Tasks").as_str())); summary.set_xalign(0.0); summary.set_hexpand(true); summary.set_ellipsize(gtk::pango::EllipsizeMode::End); summary.set_max_width_chars(20);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 9); row.append(&visual); row.append(&summary);
    let button = gtk::Button::builder().child(&row).tooltip_text(crate::tr!("View Tasks").as_str()).build();
    button.add_css_class("flat"); button.add_css_class("task-button");
    let shell = super::widgets::WindowShell::new(parent, crate::tr!("Tasks").as_str(), 720, 600);
    let window = shell.window.clone();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12); super::margins(&content, 12);
    let history_shell = super::widgets::WindowShell::new(parent, crate::tr!("Task History · Current Session").as_str(), 720, 600);
    let history_window = history_shell.window.clone(); history_window.set_transient_for(Some(&window));
    let history_view = gtk::TextView::builder().editable(false).monospace(true).wrap_mode(gtk::WrapMode::WordChar).build();
    let history = history_view.buffer(); super::margins(&history_view, 12);
    history_shell.content(&gtk::ScrolledWindow::builder().child(&history_view).vexpand(true).build());
    let history_button = gtk::Button::builder().icon_name("document-open-recent-symbolic").tooltip_text(crate::tr!("View task history").as_str()).build(); shell.header.pack_start(&history_button);
    let (history_dialog,source) = (history_window.clone(),window.clone()); history_button.connect_clicked(move |_| super::widgets::open_related(&history_dialog,&source));
    let log_shell = super::widgets::WindowShell::new(parent, crate::tr!("Task Log").as_str(), 720, 560);
    let log_window = log_shell.window.clone(); log_window.set_transient_for(Some(&window));
    let log_view = gtk::TextView::builder().editable(false).monospace(true).wrap_mode(gtk::WrapMode::WordChar).build();
    let current = log_view.buffer(); super::margins(&log_view, 12);
    log_shell.content(&gtk::ScrolledWindow::builder().child(&log_view).vexpand(true).build());
    let status = gtk::Label::new(Some(crate::tr!("No Running Tasks").as_str())); status.set_wrap(true); status.set_xalign(0.0); status.set_selectable(true); status.set_hexpand(true);
    let progress = gtk::ProgressBar::builder().show_text(true).visible(false).build();
    let stop = gtk::Button::builder().icon_name("process-stop-symbolic").tooltip_text(crate::tr!("Stop task").as_str()).valign(gtk::Align::Center).build(); stop.add_css_class("flat"); stop.set_sensitive(false);
    let logs = gtk::Button::builder().icon_name("utilities-terminal-symbolic").tooltip_text(crate::tr!("View Task Log").as_str()).valign(gtk::Align::Center).build(); logs.add_css_class("flat");
    let (dialog,source) = (log_window.clone(),window.clone()); logs.connect_clicked(move |_| super::widgets::open_related(&dialog,&source));
    let operation = gtk::Box::new(gtk::Orientation::Horizontal, 12); super::margins(&operation, 12);
    let text = gtk::Box::new(gtk::Orientation::Vertical, 8); text.set_hexpand(true); text.append(&status); text.append(&progress);
    operation.append(&text); operation.append(&logs); operation.append(&stop);
    let running_row = gtk::ListBoxRow::new(); running_row.set_activatable(false); running_row.set_selectable(false); running_row.set_child(Some(&operation)); running_row.set_visible(false);
    let list = gtk::ListBox::new(); list.set_selection_mode(gtk::SelectionMode::None); list.add_css_class("boxed-list"); list.append(&running_row);
    let empty = gtk::Label::new(Some(crate::tr!("No Running Tasks").as_str())); empty.add_css_class("dim-label"); super::margins(&empty, 24);
    content.append(&list); content.append(&empty);
    let acknowledged = indicator.clone();
    let weak_icon = icon.downgrade();
    let weak_ring = ring.downgrade();
    window.connect_visible_notify(move |window| {
      if window.is_visible()
      {
        acknowledged.borrow_mut().acknowledge();
        if let Some(icon) = weak_icon.upgrade() { icon.remove_css_class("task-failure"); }
        if let Some(ring) = weak_ring.upgrade() { ring.remove_css_class("task-failure"); }
      }
    });
    shell.content(&content);
    let dialog = window.clone(); button.connect_clicked(move |_| dialog.present());
    Self { mirrors:RefCell::new(vec![]), list, button, window, history_window, log_window, current, running_row, empty, history, recording: Cell::new(false), sequence: Cell::new(0), status, progress, stop, ring, fraction, phase, indicator, symbol, icon, visual, determinate: Cell::new(false), summary }
  }

  pub fn indicator_button(&self)->gtk::Button
  {
    let ring=indicator_ring(self.symbol.clone(),self.fraction.clone(),self.phase.clone());
    let icon=gtk::Image::from_icon_name("view-list-symbolic");let visual=gtk::Stack::new();visual.add_named(&icon,Some("task"));visual.add_named(&ring,Some("indicator"));
    let button=gtk::Button::builder().child(&visual).tooltip_text(crate::tr!("View Tasks")).build();button.add_css_class("flat");
    self.mirrors.borrow_mut().push(Mirror {button:button.clone(),ring,icon,visual});button
  }

  pub fn begin(&self)
  {
    if self.recording.replace(true) { return; }
    self.current.set_text("");
    self.sequence.set(self.sequence.get() + 1);
    let time = gtk::glib::DateTime::now_local().ok().and_then(|time| time.format("%H:%M:%S").ok()).map(|time| time.to_string()).unwrap_or_default();
    self.record(&crate::tr!("\n── Task {number} · {time} ──\n{status}\n", number = self.sequence.get(), time = time, status = self.status.text()));
  }

  pub fn record(&self, message: &str)
  {
    self.current.insert(&mut self.current.end_iter(), message);
    if self.current.char_count() > 1_000_000 { self.current.delete(&mut self.current.start_iter(), &mut self.current.iter_at_offset(self.current.char_count() - 800_000)); }
    self.history.insert(&mut self.history.end_iter(), message);
    if self.history.char_count() > 1_000_000 { self.history.delete(&mut self.history.start_iter(), &mut self.history.iter_at_offset(self.history.char_count() - 800_000)); }
  }

  pub fn finished(&self, success: bool)
  {
    self.record(&crate::tr!("\n[{result}] {status}\n", result = if success { crate::tr!("Completed") } else { crate::tr!("Failed") }, status = self.status.text()));
    self.recording.set(false);
    self.determinate.set(false);
    self.indicator.borrow_mut().finish(success, Instant::now());
  }

  pub fn cancelled(&self)
  {
    self.record(&crate::tr!("\n[Canceled] {status}\n",status=self.status.text()));self.recording.set(false);self.determinate.set(false);self.indicator.borrow_mut().cancel();
  }

  pub fn game_finished(&self, success: Option<bool>)
  {
    // A concurrent management task retains its own log and recording state.
    if let Some(success)=success {self.indicator.borrow_mut().finish(success, Instant::now());}else{self.indicator.borrow_mut().cancel();}
  }

  pub fn update(&self, busy: bool, games_busy: bool)
  {
    self.running_row.set_visible(busy); self.empty.set_visible(!busy && !games_busy);
    self.stop.set_sensitive(busy);
    self.summary.set_text(&if busy || games_busy { crate::tr!("Tasks in progress") } else { crate::tr!("Tasks") });
    if busy && !games_busy && self.progress.is_visible() && self.determinate.get()
    {
      self.fraction.set(Some(self.progress.fraction()));
    }
    else if busy || games_busy
    {
      let phase = (self.phase.get() + 0.015) % 1.0;
      self.phase.set(phase);
      self.fraction.set(None);
    }
    let (symbol, success, failure) = self.indicator.borrow().appearance(busy || games_busy, Instant::now());
    self.symbol.set(symbol);
    self.visual.set_visible_child_name(if symbol == Symbol::Task { "task" } else { "indicator" });
    for widget in [self.icon.upcast_ref::<gtk::Widget>(), self.ring.upcast_ref()]
    {
      if failure { widget.add_css_class("task-failure"); } else { widget.remove_css_class("task-failure"); }
      if success && !failure { widget.add_css_class("task-success"); } else { widget.remove_css_class("task-success"); }
    }
    let description=if busy || games_busy {if let Some(fraction)=self.fraction.get() {crate::tr!("Tasks · {percent}%",percent=(fraction*100.0).round())}else{crate::tr!("Tasks in Progress")}}else{crate::tr!("Tasks · {status}",status=self.status.text())};
    self.button.set_tooltip_text(Some(&description));super::widgets::accessible_label(&self.button,&description);super::widgets::accessible_label(&self.ring,&description);
    if symbol != Symbol::Task { self.ring.queue_draw(); }
    for mirror in self.mirrors.borrow().iter() {
      mirror.visual.set_visible_child_name(if symbol==Symbol::Task {"task"}else{"indicator"});
      for widget in [mirror.icon.upcast_ref::<gtk::Widget>(),mirror.ring.upcast_ref()] {
        if failure {widget.add_css_class("task-failure");}else{widget.remove_css_class("task-failure");}
        if success && !failure {widget.add_css_class("task-success");}else{widget.remove_css_class("task-success");}
      }
      mirror.button.set_tooltip_text(Some(&description));super::widgets::accessible_label(&mirror.button,&description);
      if symbol!=Symbol::Task {mirror.ring.queue_draw();}
    }
  }
}
