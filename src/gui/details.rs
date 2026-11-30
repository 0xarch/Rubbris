use gtk::prelude::*;
use crate::types::LibraryGame;

#[derive(Clone)]
pub struct GameDetails
{
  pub widget: gtk::Box,
  pub launch: gtk::Button,
  pub stop: gtk::Button,
  pub appearance: gtk::Button,
  pub edit: gtk::Button,
  pub wine_button: gtk::MenuButton,
  pub wine_actions: gtk::Box,
  pub back: gtk::Button,
  title: gtk::Label,
  info: gtk::Label,
  time: gtk::Label,
  banner: gtk::Picture,
  fallback: gtk::Box,
  scroll: gtk::ScrolledWindow,
}

#[path = "details_layout.rs"] mod layout;

impl GameDetails
{
  pub fn new() -> Self
  {
    let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let back = gtk::Button::builder().icon_name("go-previous-symbolic").tooltip_text(crate::tr!("Back to library").as_str()).build();
    let navigation = gtk::Box::new(gtk::Orientation::Horizontal, 12); super::margins(&navigation, 12); navigation.append(&back);
    let title = gtk::Label::new(None); title.set_xalign(0.0); title.set_ellipsize(gtk::pango::EllipsizeMode::End); title.add_css_class("library-title"); navigation.append(&title); widget.append(&navigation);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let banner = gtk::Picture::new(); banner.set_can_shrink(true); banner.set_content_fit(gtk::ContentFit::Cover); banner.set_hexpand(true);
    let hero = gtk::Overlay::new(); hero.set_size_request(-1, 280); hero.set_child(Some(&banner)); hero.add_css_class("game-banner");
    let fallback = gtk::Box::new(gtk::Orientation::Vertical, 10); fallback.set_halign(gtk::Align::Center); fallback.set_valign(gtk::Align::Center);
    let image = gtk::Image::from_icon_name("applications-games-symbolic"); image.set_pixel_size(96); fallback.append(&image); hero.add_overlay(&fallback);
    body.append(&hero);
    let reserved = gtk::Box::new(gtk::Orientation::Vertical, 0); reserved.set_size_request(-1, 84); body.append(&reserved);
    let statistics = gtk::Box::new(gtk::Orientation::Vertical, 8); super::margins(&statistics, 24);
    let heading = gtk::Label::new(Some(crate::tr!("Play Time").as_str())); heading.set_xalign(0.0); heading.add_css_class("heading");
    let time = gtk::Label::new(Some(crate::tr!("Not played yet").as_str())); time.set_xalign(0.0); time.add_css_class("library-title"); statistics.append(&heading); statistics.append(&time);
    let info = gtk::Label::new(None); info.set_xalign(0.0); info.set_wrap(true); info.add_css_class("dim-label"); statistics.append(&info); body.append(&statistics);
    for label in [crate::tr!("Game Activity").as_str(), crate::tr!("Game information").as_str(), crate::tr!("Other Content").as_str()]
    {
      let placeholder = gtk::Box::new(gtk::Orientation::Vertical, 16); super::margins(&placeholder, 24); placeholder.set_size_request(-1, 220); placeholder.add_css_class("detail-placeholder");
      let heading = gtk::Label::new(Some(label)); heading.set_xalign(0.0); heading.add_css_class("heading"); placeholder.append(&heading);
      let empty = gtk::Label::new(Some(crate::tr!("Reserved content area").as_str())); empty.set_vexpand(true); empty.add_css_class("dim-label"); placeholder.append(&empty); body.append(&placeholder);
    }
    let scroll = gtk::ScrolledWindow::builder().child(&body).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
    let overlay = gtk::Overlay::new(); overlay.set_child(Some(&scroll)); overlay.set_vexpand(true);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8); actions.add_css_class("detail-actions"); actions.set_size_request(-1, 84); actions.set_valign(gtk::Align::Start); actions.set_margin_top(280);
    let launch = gtk::Button::with_label(crate::tr!("Play").as_str()); launch.add_css_class("suggested-action"); let stop = gtk::Button::with_label(crate::tr!("Stop Game").as_str()); stop.set_sensitive(false); actions.append(&launch); actions.append(&stop);
    let wine_actions = gtk::Box::new(gtk::Orientation::Vertical, 0); let popover = gtk::Popover::new();
    let wine_button = gtk::MenuButton::builder().label(crate::tr!("Wine Tools").as_str()).popover(&popover).build(); actions.append(&wine_button);
    for button in [&launch, &stop] { button.set_valign(gtk::Align::Center); }
    wine_button.set_valign(gtk::Align::Center);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0); spacer.set_hexpand(true); actions.append(&spacer);
    let edit = gtk::Button::builder().icon_name("emblem-system-symbolic").tooltip_text(crate::tr!("Game Settings").as_str()).build();
    edit.add_css_class("circular"); edit.set_valign(gtk::Align::Center);
    let appearance = gtk::Button::builder().icon_name("view-reveal-symbolic").tooltip_text(crate::tr!("Game appearance").as_str()).build(); appearance.add_css_class("circular"); appearance.set_valign(gtk::Align::Center); actions.append(&appearance);
    actions.append(&edit); overlay.add_overlay(&actions); widget.append(&overlay);
    // Keep wheel/touchpad scrolling connected to the same page above the overlay.
    let controller = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let adjustment = scroll.vadjustment();
    controller.connect_scroll(move |controller, _, dy| {
      let distance = if controller.unit() == gtk::gdk::ScrollUnit::Wheel { dy * 48.0 } else { dy };
      adjustment.set_value((adjustment.value() + distance).clamp(adjustment.lower(), (adjustment.upper() - adjustment.page_size()).max(adjustment.lower())));
      gtk::glib::Propagation::Stop
    });
    actions.add_controller(controller);
    // Synchronize the reserved height during allocation, never from the scroll callback.
    let reserved_height = reserved.clone();
    actions.add_tick_callback(move |actions, _| {
      let height = actions.height();
      if height > 0 && reserved_height.height_request() != height { reserved_height.set_height_request(height); }
      gtk::glib::ControlFlow::Continue
    });
    let fading = hero.clone();
    scroll.vadjustment().connect_value_changed(move |adjustment| {
      let height = fading.height().max(280) as f64;
      let offset = adjustment.value();
      let (opacity, top) = layout::banner_position(height, offset);
      fading.set_opacity(opacity); actions.set_margin_top(top);
    });
    Self { widget, launch, stop, appearance, edit, wine_button, wine_actions, back, title, info, time, banner, fallback, scroll }
  }

  pub fn load(&self, game: &LibraryGame)
  {
    self.title.set_text(&game.name);
    let image = if game.settings.banner_path.is_empty() { None } else { gtk::gdk::Texture::from_file(&gtk::gio::File::for_path(&game.settings.banner_path)).ok() };
    self.banner.set_paintable(image.as_ref()); self.fallback.set_visible(image.is_none());
    self.update_time(game.settings.playtime_seconds);
    self.info.set_text(game.error.as_deref().unwrap_or(""));
    self.info.set_visible(game.error.is_some());
    self.wine_button.set_visible(game.settings.runner == "wine" && game.settings.steam_app_id.is_empty());
    self.scroll.vadjustment().set_value(0.0);
  }

  pub fn update_time(&self, seconds: u64) { self.time.set_text(&layout::format_playtime(seconds)); }
}
