//! The window in the Python editor's layout: the pages beside each other on the header bar, each in one piece.

use std::cell::{Cell, RefCell};
use std::time::Instant;

use adw::prelude::*;
use gtk::gio;
use studio_core::studio::{MenuItem, Page, PageLabel, StudioWindow};

use crate::commands::{ABOUT_ACTION, BuildBar, COMMAND, PREFERENCES_ACTION, WINDOW_GROUP, page_icon};
use crate::form_view::FormView;
use crate::row_list::MenuMaker;
use crate::start_page::StartPage;
use crate::studio::StudioRef;
use crate::window::{Shell, Told};

/// Room around the message below a page, pixels.
const MESSAGE_MARGINS: (i32, i32) = (12, 4);

/// The commands on the header bar, with their icons. They are left out of the menu.
const HEADER: [(&str, &str); 4] = [
   ("file.open", "document-open-symbolic"),
   ("edit.undo", "edit-undo-symbolic"),
   ("edit.redo", "edit-redo-symbolic"),
   ("file.save", "document-save-symbolic"),
];

/// The view's parts that change.
pub struct PythonView {
   window: adw::ApplicationWindow,
   widget: adw::ToolbarView,
   studio: StudioRef,
   title: adw::WindowTitle,
   header: adw::HeaderBar,
   buttons: Vec<(&'static str, gtk::Button)>,
   menu: gtk::MenuButton,
   build_bar: BuildBar,
   /// What happened last, below the page.
   message: gtk::Label,
   body: gtk::Stack,
   start: StartPage,
   pages: RefCell<Option<adw::ViewStack>>,
   forms: RefCell<Vec<FormView>>,
   shown: RefCell<Vec<MenuItem>>,
   opened: Cell<u64>,
}

impl PythonView {
   /// The view for a window.
   pub fn new(window: &adw::ApplicationWindow, studio: &StudioRef) -> Self {
      let header = adw::HeaderBar::new();
      let title = adw::WindowTitle::new("", "");
      header.set_title_widget(Some(&title));
      let mut buttons = Vec::new();

      for (id, icon) in HEADER {
         let button = gtk::Button::from_icon_name(icon);
         let studio = studio.clone();
         button.connect_clicked(move |_| studio.command(id));
         header.pack_start(&button);
         buttons.push((id, button));
      }

      let build_bar = BuildBar::new(studio);
      let menu = gtk::MenuButton::builder()
         .icon_name("open-menu-symbolic")
         .primary(true)
         .build();
      menu.set_tooltip_text(Some("Main menu"));
      header.pack_end(&menu);
      header.pack_end(&build_bar.widget);

      let start = StartPage::new(studio);
      let body = gtk::Stack::new();
      body.add_child(&start.widget);
      let message = gtk::Label::builder()
         .xalign(0.0)
         .ellipsize(gtk::pango::EllipsizeMode::End)
         .css_classes(["caption", "dimmed"])
         .margin_start(MESSAGE_MARGINS.0)
         .margin_end(MESSAGE_MARGINS.0)
         .margin_top(MESSAGE_MARGINS.1)
         .margin_bottom(MESSAGE_MARGINS.1)
         .visible(false)
         .build();
      let widget = adw::ToolbarView::new();
      widget.add_top_bar(&header);
      widget.set_content(Some(&body));
      widget.add_bottom_bar(&message);
      Self {
         window: window.clone(),
         widget,
         studio: studio.clone(),
         title,
         header,
         buttons,
         menu,
         build_bar,
         message,
         body,
         start,
         pages: RefCell::default(),
         forms: RefCell::default(),
         shown: RefCell::default(),
         opened: Cell::new(0),
      }
   }

   /// Makes the pages of a newly opened game.
   fn build_pages(&self) {
      let names = self.studio.read(|window| {
         window
            .pages()
            .iter()
            .map(|page| (page.id().to_string(), page.title().to_string()))
            .collect::<Vec<_>>()
      });
      let stack = adw::ViewStack::new();
      let mut forms = Vec::new();

      for (id, title) in &names {
         let form = FormView::new(&self.studio, true);
         // A page that needs more room than the window has scrolls; the window never grows with it.
         let scroller = gtk::ScrolledWindow::builder().child(&form.widget).build();
         stack.add_titled_with_icon(&scroller, Some(id), title, page_icon(id));
         forms.push(form);
      }

      let studio = self.studio.clone();
      stack.connect_visible_child_name_notify(move |stack| {
         let shown = stack.visible_child_name();
         let index = names
            .iter()
            .position(|(id, _)| Some(id.as_str()) == shown.as_deref());

         if let Some(index) = index.filter(|&index| index != studio.read(|window| window.current())) {
            studio.change(|window| window.show_page(index));
         }
      });

      if forms.len() > 1 {
         let switcher = adw::ViewSwitcher::builder()
            .stack(&stack)
            .policy(adw::ViewSwitcherPolicy::Wide)
            .build();
         self.header.set_title_widget(Some(&switcher));
      } else {
         self.header.set_title_widget(Some(&self.title));
      }

      if let Some(old) = self.pages.replace(Some(stack.clone())) {
         self.body.remove(&old);
      }

      self.body.add_child(&stack);
      self.body.set_visible_child(&stack);
      self.forms.replace(forms);
   }

   /// Shows the pages' titles, with a star where there are unsaved changes, and what is open in them as their tips.
   fn show_page_labels(&self) {
      let pages = self.pages.borrow();
      let Some(stack) = pages.as_ref() else {
         return;
      };
      let labels: Vec<(String, PageLabel)> = self.studio.read(|window| {
         let ids = window.pages().iter().map(|page| page.id().to_string());
         ids.enumerate()
            .filter_map(|(index, id)| Some((id, window.page_label(index)?)))
            .collect()
      });
      // The switcher has a button for each page, in order, and no tips of its own.
      let switcher = self.header.title_widget().and_downcast::<adw::ViewSwitcher>();
      let mut button = switcher.and_then(|switcher| switcher.first_child());

      for (id, label) in labels {
         if let Some(child) = stack.child_by_name(&id) {
            stack.page(&child).set_title(Some(&label.title));
         }

         if let Some(shown) = button {
            shown.set_tooltip_text(Some(&label.tip));
            button = shown.next_sibling();
         }
      }
   }

   /// Shows the header bar's buttons and the menu.
   fn show_commands(&self) {
      let menus = self.studio.read(|window| window.menus());
      let help = self.studio.read(|window| window.help());
      let entries: Vec<MenuItem> = menus
         .iter()
         .flat_map(|menu| menu.items.clone())
         .chain(help.clone())
         .collect();

      if *self.shown.borrow() == entries {
         return;
      }

      if self.forms.borrow().is_empty() {
         self.start.show(&menus);
      }

      for (id, button) in &self.buttons {
         if let Some(entry) = entries.iter().find(|entry| entry.id == *id) {
            button.set_sensitive(entry.enabled);
            button.set_tooltip_text(Some(&format!("{} ({})", entry.label, entry.shortcut)));
         }
      }

      let is_on_header = |item: &MenuItem| HEADER.iter().any(|(id, _)| *id == item.id);
      let model = gio::Menu::new();
      let mut maker = MenuMaker::new(WINDOW_GROUP, COMMAND);

      // The first menu is File. The others open from it: together they would be higher than the window.
      let mut inside = Vec::new();

      for (at, menu) in menus.iter().enumerate() {
         let left: Vec<MenuItem> = menu
            .items
            .iter()
            .filter(|item| !is_on_header(item))
            .cloned()
            .collect();

         if at > 0 && !left.is_empty() {
            inside.push(MenuItem::submenu(&menu.label, left));
         } else if left.iter().any(|item| !item.id.is_empty()) {
            model.append_section(None, &maker.menu(&left));
         }
      }

      model.append_section(None, &maker.menu(&inside));

      let about = maker.menu(&help);
      about.append(Some("Preferences"), Some(PREFERENCES_ACTION));
      about.append(Some("About CapsuleCreatures Studio"), Some(ABOUT_ACTION));
      model.append_section(None, &about);
      let studio = self.studio.clone();
      maker.add_actions(&self.window, move |id| studio.command(id));
      self.menu.set_menu_model(Some(&model));
      self.build_bar.show();
      self.shown.replace(entries);
   }

   /// Shows the page in front.
   fn show_page(&self) {
      let (page, id, form) = self.studio.read(|window| {
         // A form for a new game shows in the place of the page in front.
         let id = window
            .pages()
            .get(window.current())
            .map(|page| page.id().to_string());
         (window.current(), id.unwrap_or_default(), window.form())
      });

      if let (Some(shown), Some(form)) = (self.forms.borrow().get(page), form) {
         if let Some(stack) = self.pages.borrow().as_ref() {
            stack.set_visible_child_name(&id);
         }

         let started = Instant::now();
         shown.show(&form);
         let what = format!("{id}: show the form's controls");
         self
            .studio
            .read(|window| window.recorder().took(&what, started.elapsed()));
      }
   }
}

impl Shell for PythonView {
   fn widget(&self) -> gtk::Widget {
      self.widget.clone().upcast()
   }

   fn refresh(&self, title: &str) {
      let opened = self.studio.read(StudioWindow::opened);

      if opened != self.opened.replace(opened) {
         self.build_pages();
      }

      self.show_page();
      self.show_page_labels();
      let (name, app) = title.rsplit_once(" - ").unwrap_or((title, ""));
      self.title.set_title(name);
      self.title.set_subtitle(app);
      self.show_commands();
   }

   fn tell(&self, told: &Told) {
      self.message.set_text(&told.status);
      self.message.set_tooltip_text(Some(&told.status));
      self.message.set_visible(!told.status.is_empty());
   }

   fn follow_mouse(&self) {
      let (page, elements) = self.studio.read(|window| {
         (
            window.current(),
            window.page().map(Page::hover_elements).unwrap_or_default(),
         )
      });

      if let Some(form) = self.forms.borrow().get(page) {
         form.update(&elements);
      }
   }

   fn commit(&self) {
      let page = self.studio.read(StudioWindow::current);

      if let Some(form) = self.forms.borrow().get(page) {
         form.commit();
      }
   }
}
