#[path = "library_filter.rs"] mod filter;
use std::{cell::RefCell, rc::Rc};
use gtk::{glib, prelude::*};
use crate::types::LibraryGame;
use filter::LibraryFilter;

const CARD_WIDTH: i32 = 190;
// Validated lower bound for two complete cards, including cell/view spacing.
// GTK may impose a larger minimum for other themes or font settings.
pub const MIN_LIBRARY_WIDTH: i32 = 466;

fn sidebar_label(text:&str)->gtk::Label
{
  let label=gtk::Label::builder().label(text).xalign(0.0).hexpand(true)
    .ellipsize(gtk::pango::EllipsizeMode::End).build();
  label.set_tooltip_text(Some(text));label
}

struct Row
{
  index: usize,
  id:String,
  name: String,
  runner: String,
  error: Option<String>,
  icon: String,
  full_icon: bool,
  favorite: bool,
  categories: Vec<String>,
}

#[derive(Clone)]
struct ViewStatus
{
  count: gtk::Label,
  display: gtk::Stack,
  title: gtk::Label,
  hint: gtk::Label,
}

impl ViewStatus
{
  fn update(&self, shown: u32, total: u32)
  {
    self.count.set_text(&crate::tr!("{shown} / {total} games", shown = shown, total = total));
    self.display.set_visible_child_name(if shown == 0 { "empty" } else { "games" });
    self.title.set_text(&if total == 0 { crate::tr!("Your library is empty") } else { crate::tr!("No games found") });
    self.hint.set_text(&if total == 0 { crate::tr!("Import your Lutris library or add a game using the button at the top left") } else { crate::tr!("Try different keywords or select another category in the sidebar") });
  }
}

#[derive(Clone)]
pub struct LibraryView
{
  pub widget: adw::OverlaySplitView,
  pub sidebar_toolbar: adw::ToolbarView,
  pub content_toolbar: adw::ToolbarView,
  pub content: gtk::Box,
  pub header_controls: gtk::Box,
  pub components: gtk::Button,
  pub preferences: gtk::Button,
  pub tasks_slot: gtk::Box,
  show_type: Rc<std::cell::Cell<bool>>,
  pages: gtk::Stack,
  context_action: ContextAction,
  reorder:Reorder,
  store: gtk::gio::ListStore,
  filtered: gtk::FilterListModel,
  selection: gtk::SingleSelection,
  grid: gtk::GridView,
  list: gtk::ListView,
  search: gtk::SearchEntry,
  categories: gtk::ListBox,
  custom: gtk::ListBox,
  selected_category: Rc<std::cell::Cell<i32>>,
  state: Rc<RefCell<LibraryFilter>>,
  filter: gtk::CustomFilter,
  status: ViewStatus,
}

type ContextAction = Rc<RefCell<Option<Box<dyn Fn(usize, &str)>>>>;

fn popup_context(host:&gtk::Widget,index:usize,favorite:bool,callback:&ContextAction,x:i32,y:i32)
{
  let model=gtk::gio::Menu::new();let menu=gtk::PopoverMenu::from_model(Some(&model));let actions=gtk::gio::SimpleActionGroup::new();host.insert_action_group("game",Some(&actions));
  let mut used=std::collections::BTreeSet::new();
  for (id,label) in [("details",crate::tr!("View Game Details")),("favorite",if favorite {crate::tr!("Remove from Favorites")}else{crate::tr!("Add to Favorites")}), ("categories",crate::tr!("Add to Categories…")),("move-up",crate::tr!("Move Up")),("move-down",crate::tr!("Move Down"))] {
    model.append(Some(&super::widgets::mnemonic(&label,&mut used)),Some(&format!("game.{id}")));let command=gtk::gio::SimpleAction::new(id,None);
    let (callback,closing)=(callback.clone(),menu.downgrade());command.connect_activate(move |_,_| {if let Some(menu)=closing.upgrade(){menu.popdown();}let callback=callback.clone();glib::idle_add_local_once(move ||{if let Some(callback)=callback.borrow().as_ref(){callback(index,id);}});});actions.add_action(&command);
  }
  menu.set_parent(host);menu.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x,y,1,1)));
  menu.connect_closed(|menu|{let menu=menu.clone();glib::idle_add_local_once(move ||{if menu.parent().is_some(){menu.unparent();}});});menu.popup();
}

type Reorder=Rc<RefCell<Option<Box<dyn Fn(&str,&str)>>>>;

fn factory(grid: bool, selection: gtk::SingleSelection, context_action: ContextAction, reorder:Reorder, show_type: Rc<std::cell::Cell<bool>>) -> gtk::SignalListItemFactory
{
  let factory = gtk::SignalListItemFactory::new();
  factory.connect_setup(move |_, object| {
    let item = object.downcast_ref::<gtk::ListItem>().expect("list item");
    let card = gtk::Box::new(if grid { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal }, 12);
    card.add_css_class(if grid { "game-card" } else { "game-row" });
    let image = gtk::Image::from_icon_name("applications-games-symbolic");
    image.set_pixel_size(if grid { 64 } else { 32 });
    if grid { image.set_margin_top(12); image.set_margin_bottom(12); }
    let labels = gtk::Box::new(gtk::Orientation::Vertical, 5);
    labels.set_hexpand(true);
    let title = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(22).build();
    title.add_css_class("game-name");
    let runner = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
    runner.add_css_class("dim-label");
    labels.append(&title); labels.append(&runner);
    card.append(&image); card.append(&labels);
    let overlay = gtk::Overlay::new();
    let background = gtk::Picture::new(); background.set_halign(gtk::Align::Fill); background.set_valign(gtk::Align::Fill); background.set_can_shrink(true); background.set_content_fit(gtk::ContentFit::Cover);
    overlay.set_child(Some(&background)); overlay.add_overlay(&card); overlay.set_measure_overlay(&card, true); overlay.set_clip_overlay(&card, true);
    let warning=gtk::Box::new(gtk::Orientation::Horizontal,0);warning.set_widget_name("game-unavailable");warning.set_halign(gtk::Align::End);warning.set_valign(gtk::Align::Start);warning.set_can_target(false);warning.add_css_class("game-unavailable");warning.append(&gtk::Image::from_icon_name("dialog-warning-symbolic"));warning.set_visible(false);overlay.add_overlay(&warning);
    overlay.set_overflow(gtk::Overflow::Hidden);
    if grid
    {
      overlay.add_css_class("game-card-clip");
      let square = gtk::AspectFrame::new(0.5, 0.5, 1.0, false);
      // AspectFrame constrains its child, not its own GridView allocation.
      // Paint only that constrained child so the visible surface stays square.
      let surface = gtk::Box::new(gtk::Orientation::Vertical, 0);
      surface.add_css_class("card"); surface.add_css_class("game-card-surface");
      overlay.set_hexpand(true); overlay.set_vexpand(true); surface.append(&overlay);
      square.set_size_request(CARD_WIDTH, CARD_WIDTH); square.set_child(Some(&surface)); item.set_child(Some(&square));
    }
    else { item.set_child(Some(&overlay)); }
    let drag=gtk::DragSource::builder().actions(gtk::gdk::DragAction::MOVE).build();let source=item.downgrade();
    drag.connect_prepare(move |_,_,_| {let object=source.upgrade()?.item()?.downcast::<glib::BoxedAnyObject>().ok()?;let id=object.borrow::<Row>().id.clone();Some(gtk::gdk::ContentProvider::for_value(&id.to_value()))});overlay.add_controller(drag);
    let drop=gtk::DropTarget::new(String::static_type(),gtk::gdk::DragAction::MOVE);let (target,callback)=(item.downgrade(),reorder.clone());
    drop.connect_drop(move |_,value,_,_| {
      let Ok(source)=value.get::<String>() else {return false;};let Some(object)=target.upgrade().and_then(|item|item.item()).and_downcast::<glib::BoxedAnyObject>() else {return false;};let destination=object.borrow::<Row>().id.clone();
      if source==destination {return false;}let callback=callback.clone();glib::idle_add_local_once(move ||{if let Some(callback)=callback.borrow().as_ref(){callback(&source,&destination);}});true
    });overlay.add_controller(drop);
    let gesture = gtk::GestureClick::new(); gesture.set_button(3);
    let weak_item = item.downgrade(); let weak_card = card.downgrade();
    let (click_selection, click_action) = (selection.clone(), context_action.clone());
    gesture.connect_pressed(move |gesture, _, x, y| {
      let (Some(item), Some(card)) = (weak_item.upgrade(), weak_card.upgrade()) else { return; };
      click_selection.set_selected(item.position());
      let Some(object) = item.item().and_then(|o| o.downcast::<glib::BoxedAnyObject>().ok()) else { return; };
      let index = object.borrow::<Row>().index;
      // Parent menus to a stable view, not a recycled/clipped card. Refreshing
      // favorites or opening details can unbind the card during activation.
      let Some(host) = card.ancestor(gtk::GridView::static_type()).or_else(|| card.ancestor(gtk::ListView::static_type())) else { return; };
      let Some(point) = card.compute_point(&host, &gtk::graphene::Point::new(x as f32, y as f32)) else { return; };
      popup_context(&host,index,object.borrow::<Row>().favorite,&click_action,point.x() as i32,point.y() as i32);
      gesture.set_state(gtk::EventSequenceState::Claimed);
    });
    gesture.set_propagation_phase(gtk::PropagationPhase::Bubble);
    card.add_controller(gesture);
    let long_press=gtk::GestureLongPress::new();long_press.set_touch_only(true);let (selected,callback,item,area)=(selection.clone(),context_action.clone(),item.downgrade(),card.downgrade());
    long_press.connect_pressed(move |_,x,y| {
      let (Some(item),Some(card))=(item.upgrade(),area.upgrade()) else {return;};selected.set_selected(item.position());
      let Some(object)=item.item().and_downcast::<glib::BoxedAnyObject>() else {return;};
      let Some(host)=card.ancestor(gtk::GridView::static_type()).or_else(||card.ancestor(gtk::ListView::static_type())) else {return;};
      if let Some(point)=card.compute_point(&host,&gtk::graphene::Point::new(x as f32,y as f32)) {let row=object.borrow::<Row>();popup_context(&host,row.index,row.favorite,&callback,point.x() as i32,point.y() as i32);}
    });card.add_controller(long_press);
  });
  factory.connect_bind(move |_, object| {
    let item = object.downcast_ref::<gtk::ListItem>().expect("list item");
    let object = item.item().expect("row").downcast::<glib::BoxedAnyObject>().expect("row data");
    let row = object.borrow::<Row>();
    let child = item.child().expect("card widget");
    let overlay = if grid { child.downcast::<gtk::AspectFrame>().expect("square").child().expect("square surface").first_child().expect("surface content") } else { child };
    let overlay = overlay.downcast::<gtk::Overlay>().expect("card overlay");
    let background = overlay.child().expect("background").downcast::<gtk::Picture>().expect("picture");
    let card = background.next_sibling().expect("card").downcast::<gtk::Box>().expect("card box");
    if let Some(warning)=card.next_sibling() {warning.set_visible(row.error.is_some());warning.set_tooltip_text(row.error.as_deref());super::widgets::accessible_label(&warning,&row.error.clone().unwrap_or_default());}
    let labels = card.last_child().expect("labels").downcast::<gtk::Box>().expect("labels box");
    let title = labels.first_child().expect("title").downcast::<gtk::Label>().expect("title label");
    let runner = labels.last_child().expect("runner").downcast::<gtk::Label>().expect("runner label");
    let image = card.first_child().expect("image").downcast::<gtk::Image>().expect("image widget");
    background.set_paintable(None::<&gtk::gdk::Texture>);image.set_icon_name(Some("applications-games-symbolic"));
    image.set_visible(true);labels.set_valign(gtk::Align::Fill);labels.set_vexpand(false);card.remove_css_class("full-icon-card");
    card.set_tooltip_text(Some(&row.error.clone().unwrap_or_else(|| row.name.clone())));
    let (weak_item,bound)=(item.downgrade(),object.clone().upcast::<glib::Object>());
    let (image,background,labels,card)=(image.downgrade(),background.downgrade(),labels.downgrade(),card.downgrade());
    let full_icon=row.full_icon;
    super::images::load(row.icon.clone(),512,move |texture| {
      let Some(item)=weak_item.upgrade() else {return;};
      if item.item().as_ref()!=Some(&bound) {return;}
      let (Some(image),Some(background),Some(labels),Some(card))=(image.upgrade(),background.upgrade(),labels.upgrade(),card.upgrade()) else {return;};
      let full=grid && full_icon && texture.is_some();
      background.set_paintable(if full {texture.as_ref()} else {None});image.set_visible(!full);
      labels.set_valign(if full {gtk::Align::End} else {gtk::Align::Fill});labels.set_vexpand(full);
      if full {card.add_css_class("full-icon-card");}else{card.remove_css_class("full-icon-card");}
      if let Some(texture)=texture {image.set_paintable(Some(&texture));}
    });
    title.set_text(&row.name);
    let kind = match row.runner.as_str() { "linux" => crate::tr!("Native application"), "wine" => crate::tr!("Wine"), other => crate::plugin::type_name(other) };
    runner.set_text(&if show_type.get() { if row.error.is_some() { crate::tr!("{kind} · Check configuration", kind = kind) } else { kind } } else { crate::tr!("Check configuration") });
    runner.set_visible(show_type.get() || row.error.is_some());
  });
  factory
}

impl LibraryView
{
  pub fn new() -> Self
  {
    let store = gtk::gio::ListStore::new::<glib::BoxedAnyObject>();
    let state = Rc::new(RefCell::new(LibraryFilter::default()));
    let filter_state = state.clone();
    let filter = gtk::CustomFilter::new(move |object| {
      let row = object.downcast_ref::<glib::BoxedAnyObject>().expect("row").borrow::<Row>();
      filter_state.borrow().matches(&row.name, &row.runner, row.favorite, &row.categories)
    });
    let filtered = gtk::FilterListModel::new(Some(store.clone()), Some(filter.clone()));
    filtered.set_incremental(false);
    let selection = gtk::SingleSelection::new(Some(filtered.clone()));
    selection.set_autoselect(false); selection.set_can_unselect(true);
    let context_action: ContextAction = Rc::new(RefCell::new(None));
    let reorder:Reorder=Rc::new(RefCell::new(None));
    let show_type = Rc::new(std::cell::Cell::new(false));
    let grid = gtk::GridView::new(Some(selection.clone()), Some(factory(true, selection.clone(), context_action.clone(), reorder.clone(), show_type.clone())));
    grid.set_min_columns(2); grid.set_max_columns(8); grid.add_css_class("library-grid");
    let list = gtk::ListView::new(Some(selection.clone()), Some(factory(false, selection.clone(), context_action.clone(), reorder.clone(), show_type.clone())));
    list.add_css_class("library-list");
    let views = gtk::Stack::new();
    views.add_named(&gtk::ScrolledWindow::builder().child(&grid).vexpand(true).build(), Some("grid"));
    views.add_named(&gtk::ScrolledWindow::builder().child(&list).vexpand(true).build(), Some("list"));
    for host in [grid.clone().upcast::<gtk::Widget>(),list.clone().upcast::<gtk::Widget>()] {
      let keys=gtk::EventControllerKey::new();keys.set_propagation_phase(gtk::PropagationPhase::Capture);let (selection,callback,widget)=(selection.clone(),context_action.clone(),host.downgrade());
      keys.connect_key_pressed(move |_,key,_,modifiers| {
        if key!=gtk::gdk::Key::Menu && !(key==gtk::gdk::Key::F10 && modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK)) {return glib::Propagation::Proceed;}
        let Some(host)=widget.upgrade() else {return glib::Propagation::Proceed;};
        let Some(object)=selection.selected_item().and_downcast::<glib::BoxedAnyObject>() else {return glib::Propagation::Proceed;};let row=object.borrow::<Row>();
        popup_context(&host,row.index,row.favorite,&callback,host.width()/2,host.height()/2);glib::Propagation::Stop
      });host.add_controller(keys);
    }
    let empty = gtk::Box::new(gtk::Orientation::Vertical, 16);
    empty.set_halign(gtk::Align::Center); empty.set_valign(gtk::Align::Center);
    let image = gtk::Image::from_icon_name("applications-games-symbolic"); image.set_pixel_size(72); image.add_css_class("dim-label");
    let empty_title = gtk::Label::new(Some(&crate::tr!("Your library is empty"))); empty_title.add_css_class("empty-title");
    let empty_hint = gtk::Label::new(Some(&crate::tr!("Import your Lutris library or add a game using the button at the top left"))); empty_hint.add_css_class("dim-label"); empty_hint.set_wrap(true);
    empty.append(&image); empty.append(&empty_title); empty.append(&empty_hint);
    let display = gtk::Stack::new(); display.set_vexpand(true);
    display.add_named(&views, Some("games")); display.add_named(&empty, Some("empty")); display.set_visible_child_name("empty");
    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 0); sidebar.set_size_request(190, -1); sidebar.add_css_class("library-sidebar");
    let navigation=gtk::Box::new(gtk::Orientation::Vertical,0);
    let heading = gtk::Label::new(Some(&crate::tr!("Library"))); heading.set_xalign(0.0); heading.add_css_class("section-heading"); navigation.append(&heading);
    let categories = gtk::ListBox::new(); categories.set_tooltip_text(Some(&crate::tr!("Library filters"))); categories.add_css_class("navigation-sidebar"); categories.set_activate_on_single_click(true);
    for (icon, label) in [("view-grid-symbolic", crate::tr!("All games")), ("computer-symbolic", crate::tr!("Native games")), ("application-x-executable-symbolic", crate::tr!("Wine games")), ("starred-symbolic", crate::tr!("Favorites"))]
    {
      let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
      content.append(&gtk::Image::from_icon_name(icon));
      let title = sidebar_label(&label); content.append(&title);
      let row = gtk::ListBoxRow::new(); row.set_child(Some(&content)); row.set_focus_on_click(false); categories.append(&row);
    }
    categories.select_row(categories.row_at_index(0).as_ref()); navigation.append(&categories);
    let custom = gtk::ListBox::new(); custom.add_css_class("navigation-sidebar");
    navigation.append(&custom);
    let category_state = state.clone(); let category_filter = filter.clone();
    custom.connect_row_activated(move |_, row| {
      category_state.borrow_mut().category = row.widget_name().strip_prefix("category:").filter(|s| !s.is_empty()).map(str::to_owned);
      category_filter.changed(gtk::FilterChange::Different);
    });
    let scroll=gtk::ScrolledWindow::builder().child(&navigation).vexpand(true)
      .hscrollbar_policy(gtk::PolicyType::Never).vscrollbar_policy(gtk::PolicyType::Automatic)
      .propagate_natural_width(false).propagate_natural_height(false).build();
    sidebar.append(&scroll);
    let footer = gtk::Box::new(gtk::Orientation::Vertical, 4); footer.add_css_class("sidebar-footer"); sidebar.append(&footer);
    let tasks_slot = gtk::Box::new(gtk::Orientation::Vertical, 0); footer.append(&tasks_slot);
    footer.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let components = gtk::Button::new(); components.add_css_class("flat");
    let preferences = gtk::Button::new(); preferences.add_css_class("flat"); footer.append(&components); footer.append(&preferences);

    for (button, icon, text) in [(&components, "system-software-install-symbolic", crate::tr!("Components and runtimes")), (&preferences, "emblem-system-symbolic", crate::tr!("Settings"))]
    {
      let row = gtk::Box::new(gtk::Orientation::Horizontal, 12); super::margins(&row, 4);
      row.append(&gtk::Image::from_icon_name(icon)); let label = sidebar_label(&text); row.append(&label); button.set_child(Some(&row));
    }
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0); content.set_hexpand(true);
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 12); super::margins(&toolbar, 14);
    let header_controls = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let heading = gtk::Label::new(Some(&crate::tr!("All games"))); heading.add_css_class("library-title"); heading.set_ellipsize(gtk::pango::EllipsizeMode::End); heading.set_hexpand(true); heading.set_xalign(0.0); toolbar.append(&heading);
    let count = gtk::Label::new(Some(&crate::tr!("0 games"))); count.add_css_class("dim-label"); toolbar.append(&count);
    let search = gtk::SearchEntry::builder().placeholder_text(crate::tr!("Search games")).hexpand(true).width_request(100).build(); header_controls.append(&search);
    let grid_button = gtk::ToggleButton::builder().icon_name("view-grid-symbolic").tooltip_text(crate::tr!("Grid view")).active(true).build();
    let list_button = gtk::ToggleButton::builder().icon_name("view-list-symbolic").tooltip_text(crate::tr!("List view")).build(); list_button.set_group(Some(&grid_button));
    let view_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6); view_buttons.append(&grid_button); view_buttons.append(&list_button); header_controls.append(&view_buttons);
    let stack = views.clone(); grid_button.connect_toggled(move |button| { if button.is_active() { stack.set_visible_child_name("grid"); } });
    list_button.connect_toggled(move |button| { if button.is_active() { views.set_visible_child_name("list"); } });
    let (search_state, search_filter) = (state.clone(), filter.clone());
    search.connect_search_changed(move |entry| { search_state.borrow_mut().query = entry.text().to_string(); search_filter.changed(gtk::FilterChange::Different); });
    let selected_category = Rc::new(std::cell::Cell::new(0));
    let active_category = selected_category.clone();
    let (category_state, category_filter) = (state.clone(), filter.clone());
    categories.connect_row_activated(move |list, row| {
      let index = row.index();
      active_category.set(index);
      category_state.borrow_mut().runner = match index { 1 => Some("linux".into()), 2 => Some("wine".into()), _ => row.widget_name().strip_prefix("type:").map(str::to_owned) };
      category_state.borrow_mut().favorite = index == 3;
      heading.set_text(&match index { 1 => crate::tr!("Native games"), 2 => crate::tr!("Wine games"), 3 => crate::tr!("Favorites"), _ => row.widget_name().strip_prefix("type:").map(crate::plugin::type_name).unwrap_or_else(||crate::tr!("All games")) });
      list.select_row(Some(row));
      category_filter.changed(gtk::FilterChange::Different);
    });
    // Focus restoration during split-view layout changes must not select a new location.
    let active_category = selected_category.clone();
    categories.connect_row_selected(move |list, row| {
      let index = active_category.get();
      if row.map(|row| row.index()) != Some(index) { list.select_row(list.row_at_index(index).as_ref()); }
    });
    let status = ViewStatus { count, display: display.clone(), title: empty_title, hint: empty_hint };
    let source = store.clone();
    let changed_status = status.clone();
    filtered.connect_items_changed(move |model, _, _, _| changed_status.update(model.n_items(), source.n_items()));
    let library_page = gtk::Box::new(gtk::Orientation::Vertical, 0); library_page.append(&toolbar); library_page.append(&display);
    let pages = gtk::Stack::new(); pages.set_vexpand(true); pages.add_named(&library_page, Some("library")); content.append(&pages);
    let category_pages = pages.clone(); categories.connect_row_activated(move |_, _| category_pages.set_visible_child_name("library"));
    let sidebar_toolbar = adw::ToolbarView::new(); sidebar_toolbar.set_content(Some(&sidebar));
    let content_toolbar = adw::ToolbarView::new(); content_toolbar.set_content(Some(&content));
    let widget = adw::OverlaySplitView::new();
    widget.set_sidebar_width_unit(adw::LengthUnit::Px);
    widget.set_min_sidebar_width(200.0);widget.set_max_sidebar_width(320.0);
    widget.set_sidebar_width_fraction(0.30);
    let previous=std::cell::Cell::new(None);
    widget.add_tick_callback(move|split,_| {
      let size=(split.width(),split.is_collapsed());
      if size.0>0 && previous.get()!=Some(size) {
        previous.set(Some(size));
        let width=f64::from(size.0);
        let maximum=if size.1 {(width*0.70).min(320.0)} else {(width*0.30).min(width-f64::from(MIN_LIBRARY_WIDTH)).min(320.0)};
        split.set_max_sidebar_width(maximum.max(200.0));
      }
      glib::ControlFlow::Continue
    });
    widget.set_sidebar(Some(&sidebar_toolbar));
    widget.set_content(Some(&content_toolbar));
    Self { widget, sidebar_toolbar, content_toolbar, content, header_controls, components, preferences, tasks_slot, show_type, pages, context_action, reorder, store, filtered, selection, grid, list, search, categories, custom, selected_category, state, filter, status }
  }

  pub fn set_show_game_type(&self, show: bool)
  {
    let selected = self.selected();
    self.show_type.set(show);
    let count = self.store.n_items();
    if count > 0 { self.store.items_changed(0, count, count); }
    if let Some(index) = selected { self.select(index); }
  }

  pub fn category_choices(&self, names: &[String])
  {
    let selected = self.state.borrow().category.clone();
    while let Some(child) = self.custom.first_child() { self.custom.remove(&child); }
    for name in std::iter::once(&String::new()).chain(names.iter())
    {
      let row = gtk::ListBoxRow::new(); row.set_widget_name(&format!("category:{name}")); row.set_focus_on_click(false);
      let content = gtk::Box::new(gtk::Orientation::Horizontal, 8); content.append(&gtk::Image::from_icon_name("folder-symbolic"));
      content.append(&sidebar_label(&if name.is_empty() {crate::tr!("All categories")} else {name.clone()})); row.set_child(Some(&content)); self.custom.append(&row);
      if selected.as_deref().unwrap_or("") == name { self.custom.select_row(Some(&row)); }
    }
  }

  pub fn focus_search(&self) { self.search.grab_focus(); }

  pub fn add_details(&self, widget: &impl IsA<gtk::Widget>) { self.pages.add_named(widget, Some("details")); }

  pub fn connect_details(&self,callback:impl Fn(bool)+'static)
  {
    self.pages.connect_visible_child_name_notify(move |pages|callback(pages.visible_child_name().as_deref()==Some("details")));
  }

  pub fn show_details(&self) { self.pages.set_visible_child_name("details"); }

  pub fn show_library(&self) { self.pages.set_visible_child_name("library"); }

  pub fn connect_reorder(&self,callback:impl Fn(&str,&str)+'static) {*self.reorder.borrow_mut()=Some(Box::new(callback));}

  pub fn connect_context(&self, callback: impl Fn(usize, &str) + 'static) { *self.context_action.borrow_mut() = Some(Box::new(callback)); }

  pub fn refresh(&self, games: &[LibraryGame])
  {
    let selected = self.selected();
    let rows: Vec<_> = games.iter().enumerate().map(|(index, game)| glib::BoxedAnyObject::new(Row {
      index, id:game.settings.game_id.clone(), name: game.name.clone(), runner: game.settings.runner.clone(), error: crate::plugin::unavailable(&game.settings).or_else(||game.error.clone()), icon: game.settings.icon_path.clone(), full_icon: game.settings.full_icon_card, favorite: game.settings.favorite, categories: game.settings.categories.clone(),
    })).collect();
    self.store.splice(0, self.store.n_items(), &rows);
    self.status.update(self.filtered.n_items(), self.store.n_items());
    let kinds=games.iter().map(|game|game.settings.runner.as_str()).collect::<std::collections::BTreeSet<_>>();
    let mut child=self.categories.first_child();
    while let Some(row)=child {let next=row.next_sibling();if let Some(kind)=row.widget_name().strip_prefix("type:") {row.set_visible(kinds.contains(kind) || self.state.borrow().runner.as_deref()==Some(kind));}child=next;}
    if let Some(index) = selected { self.select(index); }
  }

  pub fn plugin_types(&self)
  {
    for kind in crate::plugin::game_types() {
      let row=gtk::ListBoxRow::new();row.set_widget_name(&format!("type:{}",kind.id));row.set_focus_on_click(false);
      let content=gtk::Box::new(gtk::Orientation::Horizontal,8);
      content.append(&gtk::Image::from_icon_name(&kind.icon));
      let title=sidebar_label(&crate::plugin::type_name(&kind.id));content.append(&title);row.set_child(Some(&content));self.categories.append(&row);
    }
  }

  pub fn selected(&self) -> Option<usize>
  {
    self.selection.selected_item().and_then(|object| object.downcast::<glib::BoxedAnyObject>().ok()).map(|object| object.borrow::<Row>().index)
  }

  pub fn select(&self, index: usize)
  {
    for position in 0..self.filtered.n_items()
    {
      let object = self.filtered.item(position).expect("row").downcast::<glib::BoxedAnyObject>().expect("row data");
      if object.borrow::<Row>().index == index { self.selection.set_selected(position); return; }
    }
  }

  pub fn reveal(&self, index: usize)
  {
    self.state.borrow_mut().query.clear();
    self.state.borrow_mut().runner = None;
    self.state.borrow_mut().favorite = false; self.selected_category.set(0);
    self.state.borrow_mut().category = None; self.custom.unselect_all();
    self.search.set_text("");
    if let Some(row) = self.categories.row_at_index(0) { self.categories.emit_by_name::<()>("row-activated", &[&row]); }
    self.filter.changed(gtk::FilterChange::Different);
    self.select(index);
  }

  pub fn clear_selection(&self)
  {
    self.selection.set_selected(gtk::INVALID_LIST_POSITION);
  }

  pub fn connect_selected(&self, callback: impl Fn(Option<usize>) + 'static)
  {
    self.selection.connect_selected_item_notify(move |selection| {
      let index = selection.selected_item().and_then(|object| object.downcast::<glib::BoxedAnyObject>().ok())
        .map(|object| object.borrow::<Row>().index);
      callback(index);
    });
  }

  pub fn connect_activate(&self, callback: impl Fn() + 'static)
  {
    let callback = Rc::new(callback);
    let (selection, action) = (self.selection.clone(), callback.clone());
    self.grid.connect_activate(move |_, position| { selection.set_selected(position); action(); });
    let selection = self.selection.clone();
    self.list.connect_activate(move |_, position| { selection.set_selected(position); callback(); });
  }
}
