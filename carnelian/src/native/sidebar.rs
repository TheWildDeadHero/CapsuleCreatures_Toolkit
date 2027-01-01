//! The navigation list: the game's pages, and below the page in front its parts. A search finds every place.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use studio_core::studio::Place;

use crate::commands::page_icon;

/// Pixels between an entry's icon and its title.
const SPACING: i32 = 12;

/// Room before the title of a part, pixels: below its page's title.
const PART_INDENT: i32 = 28;

/// Size of the dot beside what has unsaved changes, pixels.
const DOT_SIZE: i32 = 8;

/// The names of the lists in their stack.
const PLACES: &str = "places";
const FOUND: &str = "found";
const NOTHING: &str = "nothing";

/// Called with the id of the place to go to.
type Go = Rc<dyn Fn(&str)>;

/// The row of a page.
struct PageRow {
   id: String,
   title: String,
   row: gtk::ListBoxRow,
   dot: gtk::Image,
}

/// The sidebar.
pub struct Sidebar {
   /// What goes into the window.
   pub widget: adw::ToolbarView,
   title: adw::WindowTitle,
   search: gtk::SearchBar,
   entry: gtk::SearchEntry,
   stack: gtk::Stack,
   scroller: gtk::ScrolledWindow,
   list: gtk::ListBox,
   found: gtk::ListBox,
   go: Go,
   places: RefCell<Vec<Place>>,
   pages: RefCell<Vec<PageRow>>,
   /// The rows of the parts of the page in front, each with its place's id; a heading has none.
   parts: RefCell<Vec<(Option<String>, gtk::ListBoxRow)>>,
   shown_parts: RefCell<Vec<Place>>,
   /// The places found, in the order of their rows.
   results: RefCell<Vec<String>>,
   front: RefCell<String>,
   /// True while the list follows the window: its signals are not the user's.
   is_following: Cell<bool>,
}

impl Sidebar {
   /// A sidebar with the main menu's button. `go` takes the id of the place to go to.
   pub fn new(menu: &gtk::MenuButton, go: impl Fn(&str) + 'static) -> Rc<Self> {
      let title = adw::WindowTitle::new("", "");
      let header = adw::HeaderBar::builder().title_widget(&title).build();
      let toggle = gtk::ToggleButton::builder()
         .icon_name("system-search-symbolic")
         .tooltip_text("Search (Ctrl+K)")
         .build();
      header.pack_start(&toggle);
      header.pack_end(menu);
      let entry = gtk::SearchEntry::builder()
         .placeholder_text("Search pages")
         .hexpand(true)
         .build();
      let search = gtk::SearchBar::builder().child(&entry).build();
      search.connect_entry(&entry);
      toggle
         .bind_property("active", &search, "search-mode-enabled")
         .bidirectional()
         .build();
      let new_list = || {
         gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Browse)
            .css_classes(["navigation-sidebar"])
            .build()
      };
      let (list, found) = (new_list(), new_list());
      let scrolled = |list: &gtk::ListBox| {
         gtk::ScrolledWindow::builder()
            .child(list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build()
      };
      let scroller = scrolled(&list);
      let stack = gtk::Stack::new();
      stack.add_named(&scroller, Some(PLACES));
      stack.add_named(&scrolled(&found), Some(FOUND));
      let nothing = adw::StatusPage::builder()
         .icon_name("system-search-symbolic")
         .title("No Results Found")
         .css_classes(["compact"])
         .build();
      stack.add_named(&nothing, Some(NOTHING));
      let widget = adw::ToolbarView::new();
      widget.add_top_bar(&header);
      widget.add_top_bar(&search);
      widget.set_content(Some(&stack));
      let sidebar = Rc::new(Self {
         widget,
         title,
         search,
         entry,
         stack,
         scroller,
         list,
         found,
         go: Rc::new(go),
         places: RefCell::default(),
         pages: RefCell::default(),
         parts: RefCell::default(),
         shown_parts: RefCell::default(),
         results: RefCell::default(),
         front: RefCell::default(),
         is_following: Cell::default(),
      });
      sidebar.connect();
      sidebar
   }

   fn connect(self: &Rc<Self>) {
      let weak = Rc::downgrade(self);
      self.list.connect_row_selected(move |_, row| {
         if let (Some(sidebar), Some(row)) = (weak.upgrade(), row)
            && !sidebar.is_following.get()
         {
            sidebar.follow_row(row);
         }
      });
      let weak = Rc::downgrade(self);
      self.found.connect_row_activated(move |_, row| {
         weak
            .upgrade()
            .into_iter()
            .for_each(|sidebar| sidebar.open_result(row.index()));
      });
      let weak = Rc::downgrade(self);
      self.entry.connect_search_changed(move |_| {
         weak.upgrade().into_iter().for_each(|sidebar| sidebar.find());
      });
      let weak = Rc::downgrade(self);
      self.entry.connect_activate(move |_| {
         if let Some(sidebar) = weak.upgrade() {
            let at = sidebar.found.selected_row().map_or(0, |row| row.index());
            sidebar.open_result(at);
         }
      });

      // The arrows choose among what was found while the cursor stays in the field.
      let keys = gtk::EventControllerKey::new();
      keys.set_propagation_phase(gtk::PropagationPhase::Capture);
      let found = self.found.clone();
      keys.connect_key_pressed(move |_, key, _, _| {
         let step = match key {
            gdk::Key::Down => 1,
            gdk::Key::Up => -1,
            _ => return glib::Propagation::Proceed,
         };
         let at = found.selected_row().map_or(0, |row| row.index() + step);

         if let Some(row) = found.row_at_index(at) {
            found.select_row(Some(&row));
         }

         glib::Propagation::Stop
      });
      self.entry.add_controller(keys);
   }

   /// Opens the search.
   pub fn search(&self) {
      self.search.set_search_mode(true);
      self.entry.grab_focus();
   }

   /// Goes where the user chose in the list. A page's own row leads to the part that was in front last.
   fn follow_row(&self, row: &gtk::ListBoxRow) {
      let part = self
         .parts
         .borrow()
         .iter()
         .find(|(_, own)| own == row)
         .and_then(|(id, _)| id.clone());
      let page = || {
         self
            .pages
            .borrow()
            .iter()
            .find(|page| page.row == *row)
            .map(|page| page.id.clone())
      };

      if let Some(id) = part.or_else(page) {
         (self.go)(&id);
      }
   }

   fn open_result(&self, at: i32) {
      let id = usize::try_from(at)
         .ok()
         .and_then(|at| self.results.borrow().get(at).cloned());

      if let Some(id) = id {
         self.search.set_search_mode(false);
         (self.go)(&id);
      }
   }

   /// Shows the places that fit what is typed.
   fn find(&self) {
      let wanted = self.entry.text().trim().to_lowercase();

      if wanted.is_empty() {
         self.stack.set_visible_child_name(PLACES);
         return;
      }

      let places = self.places.borrow();
      let page_title = |place: &Place| {
         let page = places
            .iter()
            .find(|page| !page.is_part && page.page == place.page);
         page.map(|page| page.title.clone()).unwrap_or_default()
      };
      let has_parts = |place: &Place| places.iter().any(|part| part.is_part && part.page == place.page);
      self.found.remove_all();
      let mut results = Vec::new();

      // What begins with the word comes first, then what is on a page that does. A page with parts is found by them.
      let mut fitting: Vec<&Place> = places
         .iter()
         .filter(|place| place.is_part || !has_parts(place))
         .filter(|place| {
            let all = format!("{} {} {}", place.title, place.group, page_title(place));
            wanted
               .split_whitespace()
               .all(|word| all.to_lowercase().contains(word))
         })
         .collect();
      let begins = |title: &str| title.to_lowercase().starts_with(&wanted);
      fitting.sort_by_key(|place| (!begins(&place.title), !begins(&page_title(place))));

      for place in fitting {
         let mut context = if place.is_part {
            page_title(place)
         } else {
            String::new()
         };

         if !place.group.is_empty() {
            context = format!("{context}, {}", place.group);
         }

         self.found.append(&result_row(place, &context));
         results.push(place.id.clone());
      }

      let shown = if results.is_empty() { NOTHING } else { FOUND };
      self.found.select_row(self.found.row_at_index(0).as_ref());
      self.stack.set_visible_child_name(shown);
      self.results.replace(results);
   }

   /// Shows the places and where the user is.
   pub fn show(self: &Rc<Self>, name: &str, places: Vec<Place>, front: &str) {
      self.title.set_title(name);
      self.is_following.set(true);
      let pages: Vec<&Place> = places.iter().filter(|place| !place.is_part).collect();
      let is_same = {
         let known = self.pages.borrow();
         known.len() == pages.len()
            && known
               .iter()
               .zip(&pages)
               .all(|(row, page)| row.id == page.id && row.title == page.title)
      };

      if !is_same {
         self.list.remove_all();
         self.parts.borrow_mut().clear();
         self.shown_parts.borrow_mut().clear();
         self
            .pages
            .replace(pages.iter().map(|page| page_row(page)).collect());
         self
            .pages
            .borrow()
            .iter()
            .for_each(|page| self.list.append(&page.row));
      }

      for (row, page) in self.pages.borrow().iter().zip(&pages) {
         row.dot.set_visible(page.is_dirty);
         row.row.set_tooltip_text(Some(&page.tip));
      }

      self.show_parts(&places, front);
      self.places.replace(places);
      self.select(front);
      self.is_following.set(false);
   }

   /// Shows the parts of the page in front below it.
   fn show_parts(&self, places: &[Place], front: &str) {
      let page = places
         .iter()
         .find(|place| place.id == front)
         .map(|place| place.page.clone());
      let parts: Vec<Place> = places
         .iter()
         .filter(|place| place.is_part && Some(&place.page) == page.as_ref())
         .map(|place| Place {
            is_dirty: false,
            ..place.clone()
         })
         .collect();

      if *self.shown_parts.borrow() == parts {
         return;
      }

      for (_, row) in self.parts.take() {
         self.list.remove(&row);
      }

      let above = self
         .pages
         .borrow()
         .iter()
         .find(|row| Some(&row.id) == page.as_ref())
         .map(|page| page.row.index());
      let mut at = above.unwrap_or(-1) + 1;
      let mut rows = Vec::new();
      let mut group = String::new();

      for part in &parts {
         if part.group != group {
            group.clone_from(&part.group);
            let heading = heading_row(&group);
            self.list.insert(&heading, at);
            rows.push((None, heading));
            at += 1;
         }

         let row = part_row(part);
         self.list.insert(&row, at);
         rows.push((Some(part.id.clone()), row));
         at += 1;
      }

      self.parts.replace(rows);
      self.shown_parts.replace(parts);
   }

   /// Marks where the user is, and brings it into view if it is new.
   fn select(self: &Rc<Self>, front: &str) {
      let part = self
         .parts
         .borrow()
         .iter()
         .find(|(id, _)| id.as_deref() == Some(front))
         .map(|(_, row)| row.clone());
      let page = || {
         self
            .pages
            .borrow()
            .iter()
            .find(|page| page.id == front)
            .map(|page| page.row.clone())
      };
      let row = part.or_else(page);
      self.list.select_row(row.as_ref());

      if self.front.replace(front.to_string()) == front {
         return;
      }

      // The row has its place after the next frame.
      let weak = Rc::downgrade(self);
      glib::idle_add_local_once(move || {
         if let (Some(sidebar), Some(row)) = (weak.upgrade(), row) {
            let place = row.compute_bounds(&sidebar.list);
            let adjustment = sidebar.scroller.vadjustment();

            if let Some(place) = place {
               let top = f64::from(place.y());
               adjustment.clamp_page(top, top + f64::from(place.height()));
            }
         }
      });
   }
}

/// A title that is cut off where it is too long.
fn title_label(text: &str) -> gtk::Label {
   gtk::Label::builder()
      .label(text)
      .xalign(0.0)
      .hexpand(true)
      .ellipsize(gtk::pango::EllipsizeMode::End)
      .build()
}

fn page_row(page: &Place) -> PageRow {
   let dot = gtk::Image::builder()
      .icon_name("media-record-symbolic")
      .pixel_size(DOT_SIZE)
      .tooltip_text("Unsaved Changes")
      .css_classes(["accent"])
      .build();
   let body = gtk::Box::builder().spacing(SPACING).build();
   body.append(&gtk::Image::from_icon_name(page_icon(&page.id)));
   body.append(&title_label(&page.title));
   body.append(&dot);
   PageRow {
      id: page.id.clone(),
      title: page.title.clone(),
      row: gtk::ListBoxRow::builder().child(&body).build(),
      dot,
   }
}

fn part_row(part: &Place) -> gtk::ListBoxRow {
   let title = title_label(&part.title);
   title.set_margin_start(PART_INDENT);
   gtk::ListBoxRow::builder()
      .child(&title)
      .tooltip_text(&part.tip)
      .css_classes(["part"])
      .build()
}

fn heading_row(title: &str) -> gtk::ListBoxRow {
   let label = title_label(title);
   label.set_css_classes(&["caption-heading", "dimmed"]);
   label.set_margin_start(PART_INDENT);
   gtk::ListBoxRow::builder()
      .child(&label)
      .selectable(false)
      .activatable(false)
      .focusable(false)
      .css_classes(["group-heading"])
      .build()
}

fn result_row(place: &Place, context: &str) -> gtk::ListBoxRow {
   let names = gtk::Box::new(gtk::Orientation::Vertical, 0);
   names.append(&title_label(&place.title));

   if !context.is_empty() {
      let below = title_label(context);
      below.set_css_classes(&["caption", "dimmed"]);
      names.append(&below);
   }

   let body = gtk::Box::builder().spacing(SPACING).build();
   body.append(&gtk::Image::from_icon_name(page_icon(&place.page)));
   body.append(&names);
   gtk::ListBoxRow::builder().child(&body).build()
}
