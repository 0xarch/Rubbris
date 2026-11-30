#[path = "library_filter.rs"] mod filter;
use std::{cell::RefCell, rc::Rc};
use gtk::{glib, prelude::*};
use crate::types::LibraryGame;
use filter::LibraryFilter;

const CARD_WIDTH: i32 = 190;
// Validated lower bound for two complete cards, including cell/view spacing.
// GTK may impose a larger minimum for other themes or font settings.
pub const MIN_LIBRARY_WIDTH: i32 = 466;

struct Row
{
  index: usize,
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

fn factory(grid: bool, selection: gtk::SingleSelection, context_action: ContextAction, show_type: Rc<std::cell::Cell<bool>>) -> gtk::SignalListItemFactory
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
    let gesture = gtk::GestureClick::new(); gesture.set_button(3);
    let weak_item = item.downgrade(); let weak_card = card.downgrade();
    let (selection, context_action) = (selection.clone(), context_action.clone());
    gesture.connect_pressed(move |gesture, _, x, y| {
      let (Some(item), Some(card)) = (weak_item.upgrade(), weak_card.upgrade()) else { return; };
      selection.set_selected(item.position());
      let Some(object) = item.item().and_then(|o| o.downcast::<glib::BoxedAnyObject>().ok()) else { return; };
      let index = object.borrow::<Row>().index;
      // Parent menus to a stable view, not a recycled/clipped card. Refreshing
      // favorites or opening details can unbind the card during activation.
      let Some(host) = card.ancestor(gtk::GridView::static_type()).or_else(|| card.ancestor(gtk::ListView::static_type())) else { return; };
      let Some(point) = card.compute_point(&host, &gtk::graphene::Point::new(x as f32, y as f32)) else { return; };
      let model = gtk::gio::Menu::new();
      let menu = gtk::PopoverMenu::from_model(Some(&model));
      let actions = gtk::gio::SimpleActionGroup::new(); host.insert_action_group("game", Some(&actions));
      for (id, label) in [("details", crate::tr!("View game details")), ("favorite", if object.borrow::<Row>().favorite { crate::tr!("Remove from favorites") } else { crate::tr!("Favorites") }), ("categories", crate::tr!("Add to categories"))]
      {
        model.append(Some(&label), Some(&format!("game.{id}")));
        let command = gtk::gio::SimpleAction::new(id, None); let callback = context_action.clone(); let closing = menu.downgrade();
        command.connect_activate(move |_, _| {
          if let Some(menu) = closing.upgrade() { menu.popdown(); }
          let callback = callback.clone();
          gtk::glib::idle_add_local_once(move || { if let Some(callback) = callback.borrow().as_ref() { callback(index, id); } });
        }); actions.add_action(&command);
      }
      menu.set_parent(&host); menu.set_pointing_to(Some(&gtk::gdk::Rectangle::new(point.x() as i32, point.y() as i32, 1, 1)));
      menu.connect_closed(|menu| {
        // PopoverMenu can close before dispatching its selected action. Keep the
        // widget hierarchy alive until that dispatch has returned to the loop.
        let menu = menu.clone(); gtk::glib::idle_add_local_once(move || { if menu.parent().is_some() { menu.unparent(); } });
      }); gesture.set_state(gtk::EventSequenceState::Claimed); menu.popup();
    });
    gesture.set_propagation_phase(gtk::PropagationPhase::Bubble);
    card.add_controller(gesture);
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
    let labels = card.last_child().expect("labels").downcast::<gtk::Box>().expect("labels box");
    let title = labels.first_child().expect("title").downcast::<gtk::Label>().expect("title label");
    let runner = labels.last_child().expect("runner").downcast::<gtk::Label>().expect("runner label");
    let image = card.first_child().expect("image").downcast::<gtk::Image>().expect("image widget");
    let texture = if row.icon.is_empty() { None } else { gtk::gdk::Texture::from_file(&gtk::gio::File::for_path(&row.icon)).ok() };
    let full = grid && row.full_icon && texture.is_some();
    background.set_paintable(if full { texture.as_ref() } else { None });
    image.set_visible(!full); labels.set_valign(if full { gtk::Align::End } else { gtk::Align::Fill });
    labels.set_vexpand(full);
    if full { card.add_css_class("full-icon-card"); } else { card.remove_css_class("full-icon-card"); }
    if let Some(texture) = texture { image.set_paintable(Some(&texture)); } else { image.set_icon_name(Some("applications-games-symbolic")); }
    title.set_text(&row.name);
    let kind = match row.runner.as_str() { "linux" => crate::tr!("Native application"), "wine" => crate::tr!("Wine"), "steam" => crate::tr!("Steam"), other => other.into() };
    runner.set_text(&if show_type.get() { if row.error.is_some() { crate::tr!("{kind} · Check configuration", kind = kind) } else { kind } } else { crate::tr!("Check configuration") });
    runner.set_visible(show_type.get() || row.error.is_some());
    card.set_tooltip_text(Some(&row.error.clone().unwrap_or_else(|| row.name.clone())));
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
    let show_type = Rc::new(std::cell::Cell::new(false));
    let grid = gtk::GridView::new(Some(selection.clone()), Some(factory(true, selection.clone(), context_action.clone(), show_type.clone())));
    grid.set_min_columns(2); grid.set_max_columns(8); grid.add_css_class("library-grid");
    let list = gtk::ListView::new(Some(selection.clone()), Some(factory(false, selection.clone(), context_action.clone(), show_type.clone())));
    list.add_css_class("library-list");
    let views = gtk::Stack::new();
    views.add_named(&gtk::ScrolledWindow::builder().child(&grid).vexpand(true).build(), Some("grid"));
    views.add_named(&gtk::ScrolledWindow::builder().child(&list).vexpand(true).build(), Some("list"));
    let empty = gtk::Box::new(gtk::Orientation::Vertical, 16);
    empty.set_halign(gtk::Align::Center); empty.set_valign(gtk::Align::Center);
    let image = gtk::Image::from_icon_name("applications-games-symbolic"); image.set_pixel_size(72); image.add_css_class("dim-label");
    let empty_title = gtk::Label::new(Some(&crate::tr!("Your library is empty"))); empty_title.add_css_class("empty-title");
    let empty_hint = gtk::Label::new(Some(&crate::tr!("Import your Lutris library or add a game using the button at the top left"))); empty_hint.add_css_class("dim-label"); empty_hint.set_wrap(true);
    empty.append(&image); empty.append(&empty_title); empty.append(&empty_hint);
    let display = gtk::Stack::new(); display.set_vexpand(true);
    display.add_named(&views, Some("games")); display.add_named(&empty, Some("empty")); display.set_visible_child_name("empty");
    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 0); sidebar.set_size_request(190, -1); sidebar.add_css_class("library-sidebar");
    let heading = gtk::Label::new(Some(&crate::tr!("Library"))); heading.set_xalign(0.0); heading.add_css_class("section-heading"); sidebar.append(&heading);
    let categories = gtk::ListBox::new(); categories.set_tooltip_text(Some(&crate::tr!("Library filters"))); categories.add_css_class("navigation-sidebar"); categories.set_activate_on_single_click(true);
    for (icon, label) in [("view-grid-symbolic", crate::tr!("All games")), ("computer-symbolic", crate::tr!("Native games")), ("application-x-executable-symbolic", crate::tr!("Wine games")), ("steam-symbolic", crate::tr!("Steam games")), ("starred-symbolic", crate::tr!("Favorites"))]
    {
      let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
      content.append(&gtk::Image::from_icon_name(icon));
      let title = gtk::Label::builder().label(&label).xalign(0.0).hexpand(true).build(); content.append(&title);
      let row = gtk::ListBoxRow::new(); row.set_child(Some(&content)); row.set_focus_on_click(false); categories.append(&row);
    }
    categories.select_row(categories.row_at_index(0).as_ref()); sidebar.append(&categories);
    let custom = gtk::ListBox::new(); custom.add_css_class("navigation-sidebar");
    sidebar.append(&custom);
    let category_state = state.clone(); let category_filter = filter.clone();
    custom.connect_row_activated(move |_, row| {
      category_state.borrow_mut().category = row.widget_name().strip_prefix("category:").filter(|s| !s.is_empty()).map(str::to_owned);
      category_filter.changed(gtk::FilterChange::Different);
    });
    let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0); spacer.set_vexpand(true); sidebar.append(&spacer);
    let footer = gtk::Box::new(gtk::Orientation::Vertical, 4); footer.add_css_class("sidebar-footer"); sidebar.append(&footer);
    let tasks_slot = gtk::Box::new(gtk::Orientation::Vertical, 0); footer.append(&tasks_slot);
    footer.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let components = gtk::Button::new(); components.add_css_class("flat");
    let preferences = gtk::Button::new(); preferences.add_css_class("flat"); footer.append(&components); footer.append(&preferences);

    for (button, icon, text) in [(&components, "system-software-install-symbolic", crate::tr!("Components and runtimes")), (&preferences, "emblem-system-symbolic", crate::tr!("Settings"))]
    {
      let row = gtk::Box::new(gtk::Orientation::Horizontal, 12); super::margins(&row, 4);
      row.append(&gtk::Image::from_icon_name(icon)); let label = gtk::Label::new(Some(&text)); label.set_hexpand(true); label.set_xalign(0.0); row.append(&label); button.set_child(Some(&row));
    }
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0); content.set_hexpand(true);
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 12); super::margins(&toolbar, 14);
    let header_controls = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let heading = gtk::Label::new(Some(&crate::tr!("All games"))); heading.add_css_class("library-title"); toolbar.append(&heading);
    let count = gtk::Label::new(Some(&crate::tr!("0 games"))); count.add_css_class("dim-label"); toolbar.append(&count);
    let search = gtk::SearchEntry::builder().placeholder_text(crate::tr!("Search games")).hexpand(true).width_request(100).build(); header_controls.append(&search);
    let grid_button = gtk::ToggleButton::builder().icon_name("view-grid-symbolic").tooltip_text(crate::tr!("Grid view")).active(true).build();
    let list_button = gtk::ToggleButton::builder().icon_name("view-list-symbolic").tooltip_text(crate::tr!("List view")).build(); list_button.set_group(Some(&grid_button));
    let view_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 0);  view_buttons.add_css_class("linked"); view_buttons.append(&grid_button); view_buttons.append(&list_button); header_controls.append(&view_buttons);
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
      category_state.borrow_mut().runner = match index { 1 => Some("linux".into()), 2 => Some("wine".into()), 3 => Some("steam".into()), _ => None };
      category_state.borrow_mut().favorite = index == 4;
      heading.set_text(&match index { 1 => crate::tr!("Native games"), 2 => crate::tr!("Wine games"), 3 => crate::tr!("Steam games"), 4 => crate::tr!("Favorites"), _ => crate::tr!("All games") });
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
    widget.set_min_sidebar_width(200.0); widget.set_max_sidebar_width(260.0);
    widget.set_sidebar(Some(&sidebar_toolbar));
    widget.set_content(Some(&content_toolbar));
    Self { widget, sidebar_toolbar, content_toolbar, content, header_controls, components, preferences, tasks_slot, show_type, pages, context_action, store, filtered, selection, grid, list, search, categories, custom, selected_category, state, filter, status }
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
      content.append(&gtk::Label::builder().label(if name.is_empty() { crate::tr!("All categories") } else { name.clone() }).xalign(0.0).build()); row.set_child(Some(&content)); self.custom.append(&row);
      if selected.as_deref().unwrap_or("") == name { self.custom.select_row(Some(&row)); }
    }
  }

  pub fn focus_search(&self) { self.search.grab_focus(); }

  pub fn add_details(&self, widget: &impl IsA<gtk::Widget>) { self.pages.add_named(widget, Some("details")); }

  pub fn show_details(&self) { self.pages.set_visible_child_name("details"); }

  pub fn show_library(&self) { self.pages.set_visible_child_name("library"); }

  pub fn connect_context(&self, callback: impl Fn(usize, &str) + 'static) { *self.context_action.borrow_mut() = Some(Box::new(callback)); }

  pub fn refresh(&self, games: &[LibraryGame])
  {
    let selected = self.selected();
    let rows: Vec<_> = games.iter().enumerate().map(|(index, game)| glib::BoxedAnyObject::new(Row {
      index, name: game.name.clone(), runner: if game.settings.steam_app_id.is_empty() { game.settings.runner.clone() } else { "steam".into() }, error: game.error.clone(), icon: game.settings.icon_path.clone(), full_icon: game.settings.full_icon_card, favorite: game.settings.favorite, categories: game.settings.categories.clone(),
    })).collect();
    self.store.splice(0, self.store.n_items(), &rows);
    self.status.update(self.filtered.n_items(), self.store.n_items());
    if let Some(index) = selected { self.select(index); }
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
