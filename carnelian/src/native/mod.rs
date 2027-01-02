//! The window as GNOME's own applications look and work: the game's pages and their parts in a sidebar, the page in
//! front with its tools above it, and panes at its sides.

pub mod arrange;
mod columns;
pub mod icons;
pub mod list_actions;
mod page_view;
mod sidebar;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use studio_core::studio::{MenuItem, Page, StudioWindow};

use self::page_view::PageView;
use self::sidebar::Sidebar;
use crate::commands::{ABOUT_ACTION, BuildBar, COMMAND, PREFERENCES_ACTION, SHORTCUTS_ACTION, WINDOW_GROUP};
use crate::row_list::MenuMaker;
use crate::start_page::StartPage;
use crate::studio::StudioRef;
use crate::window::{Shell, Told};

/// Width of the navigation list, pixels.
const SIDEBAR_WIDTH: f64 = 230.0;

/// Width from which the navigation list stands beside the page, and the least size of the window, pixels.
const WIDE: f64 = 960.0;
const LEAST_SIZE: (i32, i32) = (360, 300);

/// Width below which the header bar leaves out what the menus and keys do too, pixels.
const NARROW: f64 = 640.0;

/// Width of a page's help, in letters.
const HELP_LETTERS: i32 = 50;

/// Room around a page's help, pixels.
const HELP_MARGIN: i32 = 12;

/// Seconds a message stays, and one that offers to undo something.
const TOAST_TIME: u32 = 3;
const UNDO_TIME: u32 = 6;

/// The commands on the header bar, with their icons and what their tips say.
const HEADER: [(&str, &str, &str); 5] = [
   ("go.back", "go-previous-symbolic", "Back"),
   ("go.forward", "go-next-symbolic", "Forward"),
   ("edit.undo", "edit-undo-symbolic", "Undo"),
   ("edit.redo", "edit-redo-symbolic", "Redo"),
   (SAVE, "document-save-symbolic", "Save All"),
];

/// What the commands that go back and forward begin with, and the one that saves.
const TRAIL: &str = "go.";
const SAVE: &str = "file.save";

/// The command that undoes, and the one that shows the build's log.
const UNDO: &str = "edit.undo";
const SHOW_LOG: &str = "build.log";

/// Entries of the core's menus that stand elsewhere here: on the header bar, in the sidebar, in the window's frame.
const ELSEWHERE: [&str; 4] = ["edit.undo", "edit.redo", "file.save", "file.quit"];
const GO_MENU: &str = "Go";

/// The name of the start page in the stack of pages.
const START: &str = "start";

/// Keys of the view: for the search, the sidebar, the main menu and the pane at the end.
const SEARCH_KEYS: (gdk::Key, gdk::ModifierType) = (gdk::Key::k, gdk::ModifierType::CONTROL_MASK);
const SIDEBAR_KEYS: (gdk::Key, gdk::ModifierType) = (gdk::Key::F8, gdk::ModifierType::empty());
const MENU_KEYS: (gdk::Key, gdk::ModifierType) = (gdk::Key::F10, gdk::ModifierType::empty());
const PANE_KEYS: (gdk::Key, gdk::ModifierType) = (gdk::Key::F9, gdk::ModifierType::empty());

/// The view's parts that change.
pub struct NativeView {
   window: adw::ApplicationWindow,
   studio: StudioRef,
   widget: adw::BreakpointBin,
   toasts: adw::ToastOverlay,
   /// The navigation list beside the page.
   split: adw::OverlaySplitView,
   sidebar: Rc<Sidebar>,
   title: adw::WindowTitle,
   buttons: Vec<(&'static str, &'static str, gtk::Button)>,
   /// The buttons that go back and forward.
   trail: gtk::Box,
   sidebar_toggle: gtk::ToggleButton,
   pane_toggle: gtk::ToggleButton,
   help: gtk::MenuButton,
   help_text: gtk::Label,
   /// The main menu in the sidebar, and on the header bar while there is no sidebar.
   menus: [gtk::MenuButton; 2],
   build_bar: BuildBar,
   body: gtk::Stack,
   start: StartPage,
   views: RefCell<HashMap<String, Rc<PageView>>>,
   front: RefCell<Option<Rc<PageView>>>,
   /// Keeps the button of the pane at the end as the pane of the page in front.
   pane_link: RefCell<Option<glib::Binding>>,
   shown: RefCell<Vec<MenuItem>>,
   opened: Cell<u64>,
   has_places: Cell<bool>,
   /// What was told last, and the place the user was at then: elsewhere it says nothing.
   told: RefCell<(String, String)>,
   /// Whether the user wants the sidebar where there is room for it.
   wants_sidebar: Cell<bool>,
}

fn menu_button() -> gtk::MenuButton {
   gtk::MenuButton::builder()
      .icon_name("open-menu-symbolic")
      .tooltip_text("Main Menu")
      .build()
}

fn toggle(icon: &str, tip: &str) -> gtk::ToggleButton {
   gtk::ToggleButton::builder()
      .icon_name(icon)
      .tooltip_text(tip)
      .build()
}

impl NativeView {
   /// The view for a window.
   pub fn new(window: &adw::ApplicationWindow, studio: &StudioRef) -> Rc<Self> {
      let menus = [menu_button(), menu_button()];
      let goer = studio.clone();
      let sidebar = Sidebar::new(&menus[0], move |place| goer.change(|window| window.go_to(place)));
      let title = adw::WindowTitle::new("", "");
      let header = adw::HeaderBar::builder().title_widget(&title).build();
      let sidebar_toggle = toggle("sidebar-show-symbolic", "Show Sidebar (F8)");
      header.pack_start(&sidebar_toggle);
      let buttons: Vec<_> = HEADER
         .into_iter()
         .map(|(id, icon, label)| {
            let button = gtk::Button::from_icon_name(icon);
            let studio = studio.clone();
            button.connect_clicked(move |_| studio.command(id));
            (id, label, button)
         })
         .collect();
      let help_text = gtk::Label::builder()
         .wrap(true)
         .max_width_chars(HELP_LETTERS)
         .xalign(0.0)
         .margin_top(HELP_MARGIN)
         .margin_bottom(HELP_MARGIN)
         .margin_start(HELP_MARGIN)
         .margin_end(HELP_MARGIN)
         .build();
      let help = gtk::MenuButton::builder()
         .icon_name("help-about-symbolic")
         .tooltip_text("About This Page")
         .popover(&gtk::Popover::builder().child(&help_text).build())
         .build();
      let pane_toggle = toggle("sidebar-show-right-symbolic", "Show Side Pane (F9)");
      let build_bar = BuildBar::new(studio);

      // What goes back stands at the start, saving and building at the end.
      let trail = gtk::Box::new(gtk::Orientation::Horizontal, 0);
      header.pack_start(&trail);

      for (id, _, button) in &buttons {
         if id.starts_with(TRAIL) {
            trail.append(button);
         } else if *id != SAVE {
            header.pack_start(button);
         }
      }

      header.pack_end(&menus[1]);
      header.pack_end(&pane_toggle);
      header.pack_end(&help);
      header.pack_end(&build_bar.widget);
      buttons
         .iter()
         .filter(|(id, ..)| *id == SAVE)
         .for_each(|(_, _, button)| header.pack_end(button));

      let start = StartPage::new(studio);
      let body = gtk::Stack::new();
      // A page is as large as it needs to be itself, not as the largest one.
      body.set_hhomogeneous(false);
      body.set_vhomogeneous(false);
      body.add_named(&start.widget, Some(START));
      let page = adw::ToolbarView::new();
      page.add_top_bar(&header);
      page.set_content(Some(&body));
      let split = adw::OverlaySplitView::builder()
         .sidebar(&sidebar.widget)
         .content(&page)
         .pin_sidebar(true)
         .min_sidebar_width(SIDEBAR_WIDTH)
         .max_sidebar_width(SIDEBAR_WIDTH)
         .build();
      let toasts = adw::ToastOverlay::new();
      toasts.set_child(Some(&split));
      let widget = adw::BreakpointBin::builder()
         .child(&toasts)
         .width_request(LEAST_SIZE.0)
         .height_request(LEAST_SIZE.1)
         .build();
      let view = Rc::new(Self {
         window: window.clone(),
         studio: studio.clone(),
         widget,
         toasts,
         split,
         sidebar,
         title,
         buttons,
         trail,
         sidebar_toggle,
         pane_toggle,
         help,
         help_text,
         menus,
         build_bar,
         body,
         start,
         views: RefCell::default(),
         front: RefCell::default(),
         pane_link: RefCell::default(),
         shown: RefCell::default(),
         opened: Cell::default(),
         has_places: Cell::default(),
         told: RefCell::default(),
         wants_sidebar: Cell::new(true),
      });
      view.add_breakpoints();
      view.connect();

      // Nothing is open yet.
      view.show_sidebar();
      view.show_sidebar_toggle(&view.split);
      view.help.set_visible(false);
      view.pane_toggle.set_visible(false);
      view
   }

   /// What changes where the window is small.
   fn add_breakpoints(&self) {
      let narrower_than = |width: f64| {
         adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            width,
            adw::LengthUnit::Px,
         )
      };
      let medium = adw::Breakpoint::new(narrower_than(WIDE));
      medium.add_setter(&self.split, "collapsed", Some(&true.to_value()));
      self.widget.add_breakpoint(medium);

      // The last one that fits counts alone.
      let small = adw::Breakpoint::new(narrower_than(NARROW));
      small.add_setter(&self.split, "collapsed", Some(&true.to_value()));

      for (id, _, button) in &self.buttons {
         if matches!(*id, "go.forward" | "edit.redo") {
            small.add_setter(button, "visible", Some(&false.to_value()));
         }
      }

      small.add_setter(&self.build_bar.lists, "visible", Some(&false.to_value()));
      self.widget.add_breakpoint(small);
   }

   fn connect(self: &Rc<Self>) {
      self
         .split
         .bind_property("show-sidebar", &self.sidebar_toggle, "active")
         .bidirectional()
         .sync_create()
         .build();
      let weak = Rc::downgrade(self);
      self.split.connect_collapsed_notify(move |split| {
         if let Some(view) = weak.upgrade() {
            view.show_sidebar();
            view.show_sidebar_toggle(split);
         }
      });
      let weak = Rc::downgrade(self);
      self.split.connect_show_sidebar_notify(move |split| {
         if let Some(view) = weak.upgrade() {
            if !split.is_collapsed() && view.has_places.get() {
               view.wants_sidebar.set(split.shows_sidebar());
            }

            view.show_sidebar_toggle(split);
         }
      });

      let keys = gtk::ShortcutController::new();
      keys.set_scope(gtk::ShortcutScope::Managed);
      // Before the widget with the focus: a pane's divider takes F8 for itself.
      keys.set_propagation_phase(gtk::PropagationPhase::Capture);
      let add = |(key, held): (gdk::Key, gdk::ModifierType), run: fn(&Self)| {
         let weak = Rc::downgrade(self);
         let action = gtk::CallbackAction::new(move |_, _| {
            weak.upgrade().iter().for_each(|view| run(view));
            glib::Propagation::Stop
         });
         let trigger = gtk::KeyvalTrigger::new(key, held);
         keys.add_shortcut(gtk::Shortcut::new(Some(trigger), Some(action)));
      };
      add(SEARCH_KEYS, |view| {
         if view.has_places.get() {
            view.split.set_show_sidebar(true);
            view.sidebar.search();
         }
      });
      add(SIDEBAR_KEYS, |view| {
         if view.has_places.get() {
            view.split.set_show_sidebar(!view.split.shows_sidebar());
         }
      });
      add(MENU_KEYS, |view| {
         // The menu is in the sidebar, which may be away.
         if view.has_places.get() {
            view.split.set_show_sidebar(true);
         }

         view
            .menus
            .iter()
            .filter(|menu| menu.is_mapped())
            .for_each(|menu| menu.popup());
      });
      add(PANE_KEYS, |view| {
         if view.pane_toggle.is_sensitive() {
            view.pane_toggle.set_active(!view.pane_toggle.is_active());
         }
      });
      self.widget.add_controller(keys);
   }

   /// The sidebar stands beside the page where there is room, if the user wants it, and covers it on demand elsewhere.
   fn show_sidebar(&self) {
      let is_shown = self.has_places.get() && !self.split.is_collapsed() && self.wants_sidebar.get();
      self.split.set_show_sidebar(is_shown);
   }

   /// The button is there while there is a sidebar to show.
   fn show_sidebar_toggle(&self, split: &adw::OverlaySplitView) {
      let is_beside = split.shows_sidebar() && !split.is_collapsed();
      self
         .sidebar_toggle
         .set_visible(self.has_places.get() && !is_beside);
   }

   /// Shows the places and the page in front.
   fn show_page(self: &Rc<Self>) {
      let (places, place, layout, page) = self.studio.read(|window| {
         let page = window.page().map(|page| page.id().to_string());
         (
            window.places(),
            window.place(),
            window.layout(),
            page.unwrap_or_default(),
         )
      });
      let started = Instant::now();
      // The start page alone is no place to choose.
      let has_places = places.len() > 1;
      let game = self.studio.read(|window| window.title());
      let game = game
         .rsplitn(3, " - ")
         .nth(2)
         .unwrap_or("CapsuleCreatures Studio")
         .to_string();

      if self.has_places.replace(has_places) != has_places {
         self.show_sidebar();
         self.show_sidebar_toggle(&self.split);
      }

      self.menus[1].set_visible(!has_places);
      self.trail.set_visible(has_places);
      let front = places.iter().find(|shown| shown.id == place);
      // A form for a new game shows in the place of the page in front.
      let is_page = front.is_some_and(|front| front.page == page);
      let title = match front {
         Some(front) if is_page => front.title.clone(),
         _ => self
            .studio
            .read(|window| window.page().map(|page| page.title().to_string()))
            .unwrap_or_default(),
      };
      self.title.set_title(&title);

      if has_places {
         self.sidebar.show(&game, places, &place);
      }

      let Some(layout) = layout else {
         self.body.set_visible_child_name(START);
         self.follow_view(None);
         return;
      };
      let key = if is_page { place } else { page.clone() };
      let known = self.views.borrow().get(&key).cloned();
      let view = known.unwrap_or_else(|| {
         let made = PageView::new(&self.studio, &key);
         self.body.add_named(&made.widget, None);
         self.views.borrow_mut().insert(key, made.clone());
         made
      });
      view.show(&layout);
      self.body.set_visible_child(&view.widget);
      self.help.set_visible(!layout.help.is_empty());
      self.help_text.set_label(&layout.help);
      self.follow_view(Some(view));
      let what = format!("{page}: show the form's controls");
      self
         .studio
         .read(|window| window.recorder().took(&what, started.elapsed()));
   }

   /// Ties the button of the pane at the end to the page in front.
   fn follow_view(&self, view: Option<Rc<PageView>>) {
      let has_end = view.as_ref().is_some_and(|view| view.has_end());
      self.pane_toggle.set_visible(has_end);
      self.pane_toggle.set_sensitive(has_end);
      let is_same = match (self.front.borrow().as_ref(), &view) {
         (Some(old), Some(new)) => Rc::ptr_eq(old, new),
         (None, None) => true,
         _ => false,
      };

      if is_same {
         return;
      }

      if let Some(link) = self.pane_link.take() {
         link.unbind();
      }

      if let Some(view) = &view {
         let link = view
            .split
            .bind_property("show-sidebar", &self.pane_toggle, "active")
            .bidirectional()
            .sync_create()
            .build();
         self.pane_link.replace(Some(link));
      }

      if view.is_none() {
         self.help.set_visible(false);
      }

      self.front.replace(view);
   }

   /// Shows the header bar's buttons and the main menu.
   fn show_commands(&self) {
      let (menus, help) = self.studio.read(|window| (window.menus(), window.help()));
      let entries: Vec<MenuItem> = menus
         .iter()
         .flat_map(|menu| menu.items.clone())
         .chain(help.clone())
         .collect();

      if *self.shown.borrow() == entries {
         return;
      }

      if self.studio.read(|window| window.page().is_none()) {
         self.start.show(&menus);
      }

      for (id, label, button) in &self.buttons {
         let entry = entries.iter().find(|entry| entry.id == *id);
         button.set_sensitive(entry.is_some_and(|entry| entry.enabled));

         if let Some(entry) = entry {
            let label = if *id == UNDO || *id == "edit.redo" {
               &entry.label
            } else {
               *label
            };
            button.set_tooltip_text(Some(&format!("{label} ({})", entry.shortcut)));
         }
      }

      self.show_menu(&menus, &help);
      self.build_bar.show();
      self.shown.replace(entries);
   }

   /// The main menu: files first, then what the page in front adds, and the application's own entries last.
   fn show_menu(&self, menus: &[MenuItem], help: &[MenuItem]) {
      let model = gio::Menu::new();
      let mut maker = MenuMaker::new(WINDOW_GROUP, COMMAND);
      let mut inside = Vec::new();

      for (at, menu) in menus.iter().enumerate() {
         let left: Vec<MenuItem> = menu
            .items
            .iter()
            .filter(|item| !ELSEWHERE.contains(&item.id.as_str()))
            .cloned()
            .collect();

         if menu.label == GO_MENU
            || left
               .iter()
               .all(|item| item.id.is_empty() && item.items.is_empty())
         {
            continue;
         }

         if at == 0 {
            let used = left
               .iter()
               .filter(|item| !item.id.is_empty() && (item.enabled || item.id != "file.nothing"));
            model.append_section(None, &maker.menu(&used.cloned().collect::<Vec<_>>()));
         } else {
            inside.push(MenuItem::submenu(&menu.label, left));
         }
      }

      if !inside.is_empty() {
         model.append_section(None, &maker.menu(&inside));
      }

      model.append_section(None, &maker.menu(help));
      let own = gio::Menu::new();
      own.append(Some("Preferences"), Some(PREFERENCES_ACTION));
      own.append(Some("Keyboard Shortcuts"), Some(SHORTCUTS_ACTION));
      own.append(Some("About CapsuleCreatures Studio"), Some(ABOUT_ACTION));
      model.append_section(None, &own);
      let studio = self.studio.clone();
      maker.add_actions(&self.window, move |id| studio.command(id));
      self
         .menus
         .iter()
         .for_each(|button| button.set_menu_model(Some(&model)));
   }

   fn toast(&self, text: &str, time: u32, button: Option<(&str, &'static str)>) {
      let toast = adw::Toast::builder()
         .title(glib::markup_escape_text(text))
         .timeout(time)
         .build();

      if let Some((label, command)) = button {
         toast.set_button_label(Some(label));
         let studio = self.studio.clone();
         toast.connect_button_clicked(move |_| studio.command(command));
      }

      self.toasts.add_toast(toast);
   }
}

/// "Remove layer" as what happened.
fn told_removed(label: &str) -> String {
   for (verb, done) in [("Remove", "Removed"), ("Delete", "Deleted")] {
      if let Some(what) = label.strip_prefix(verb) {
         return format!("{done}{what}");
      }
   }

   label.to_string()
}

impl Shell for Rc<NativeView> {
   fn widget(&self) -> gtk::Widget {
      self.widget.clone().upcast()
   }

   fn refresh(&self, _title: &str) {
      let opened = self.studio.read(StudioWindow::opened);

      // Another game: nothing of the old pages stays.
      if opened != self.opened.replace(opened) {
         self.follow_view(None);

         for view in self.views.take().into_values() {
            self.body.remove(&view.widget);
         }
      }

      self.show_page();
      self.show_commands();

      if let Some(view) = self.front.borrow().as_ref() {
         view.note_end(view.split.shows_sidebar());
      }
   }

   fn tell(&self, told: &Told) {
      let (file, place) = self.studio.read(|window| {
         let label = window.page_label(window.current());
         (label.map(|label| label.tip).unwrap_or_default(), window.place())
      });

      if self.told.borrow().0 != told.status {
         self.told.replace((told.status.clone(), place.clone()));
      }

      let line = if told.status.is_empty() || self.told.borrow().1 != place {
         &file
      } else {
         &told.status
      };
      self.title.set_subtitle(line);
      self
         .title
         .set_tooltip_text(Some(line).filter(|line| !line.is_empty()).map(String::as_str));

      if !told.removed.is_empty() {
         self.toast(&told_removed(&told.removed), UNDO_TIME, Some(("Undo", UNDO)));
      } else if told.is_build_end {
         self.toast(&told.status, UNDO_TIME, Some(("Show Log", SHOW_LOG)));
      } else if told.is_answer {
         self.toast(&told.status, TOAST_TIME, None);
      }
   }

   fn follow_mouse(&self) {
      let elements = self
         .studio
         .read(|window| window.page().map(Page::hover_elements).unwrap_or_default());

      if let Some(view) = self.front.borrow().as_ref() {
         view.follow_mouse(&elements);
      }
   }

   fn commit(&self) {
      let front = self.front.borrow().clone();
      front.into_iter().for_each(|view| view.commit());
   }
}
