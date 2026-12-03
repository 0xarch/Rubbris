use adw::prelude::*;
use std::{cell::RefCell,rc::Rc};
type PluginActionCallback=Rc<RefCell<Option<Box<dyn Fn(LibraryGame,crate::plugin_api::Action)>>>>;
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
  plugin_actions: gtk::Box,
  plugin_callback: PluginActionCallback,
  pub title: gtk::Label,
  info: gtk::Label,
  time: gtk::Label,
  banner: gtk::Picture,
  fallback: gtk::Box,
  scroll: gtk::ScrolledWindow,
  artwork_request:Rc<std::cell::Cell<u64>>,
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
    let plugin_actions=gtk::Box::new(gtk::Orientation::Vertical,8);super::margins(&plugin_actions,24);body.append(&plugin_actions);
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
    Self { plugin_actions,plugin_callback:Rc::new(RefCell::new(None)),widget, launch, stop, appearance, edit, wine_button, wine_actions, back, title, info, time, banner, fallback, scroll, artwork_request:Rc::new(std::cell::Cell::new(0)) }
  }

  pub fn load(&self, game: &LibraryGame)
  {
    while let Some(child)=self.plugin_actions.first_child() {self.plugin_actions.remove(&child);}
    if let Some(provider)=&game.settings.provider {
      let group=super::widgets::group(&crate::plugin::type_name(&provider.type_id),"");
      for action in crate::plugin::actions(&provider.type_id) {
        let button=gtk::Button::builder().icon_name("go-next-symbolic").tooltip_text(crate::plugin::text(&provider.plugin_id,&action.title)).build();
        group.add(&super::widgets::action(&crate::plugin::text(&provider.plugin_id,&action.title),"",&button));
        let callback=self.plugin_callback.clone();let game=game.clone();button.connect_clicked(move |_| {if let Some(callback)=callback.borrow().as_ref() {callback(game.clone(),action.clone());}});
      }
      self.plugin_actions.set_visible(!crate::plugin::actions(&provider.type_id).is_empty());self.plugin_actions.append(&group);
    } else {self.plugin_actions.set_visible(false);}
    self.title.set_text(&game.name);
    let request=self.artwork_request.get().wrapping_add(1);self.artwork_request.set(request);
    self.banner.set_paintable(None::<&gtk::gdk::Texture>);self.fallback.set_visible(true);
    let (banner,fallback,generation)=(self.banner.downgrade(),self.fallback.downgrade(),self.artwork_request.clone());
    super::images::load(game.settings.banner_path.clone(),1920,move |texture| {
      if generation.get()!=request {return;}
      if let (Some(banner),Some(fallback))=(banner.upgrade(),fallback.upgrade()) {banner.set_paintable(texture.as_ref());fallback.set_visible(texture.is_none());}
    });
    self.update_time(game.settings.playtime_seconds);
    let error=crate::plugin::unavailable(&game.settings).or_else(||game.error.clone());
    self.info.set_text(error.as_deref().unwrap_or(""));
    self.info.set_visible(error.is_some());
    self.wine_button.set_visible(game.settings.runner == "wine" && game.settings.provider.is_none());
    self.scroll.vadjustment().set_value(0.0);
  }

  pub fn connect_plugin_action(&self,callback:impl Fn(LibraryGame,crate::plugin_api::Action)+'static) {*self.plugin_callback.borrow_mut()=Some(Box::new(callback));}

  pub fn update_time(&self, seconds: u64) { self.time.set_text(&layout::format_playtime(seconds)); }
}
