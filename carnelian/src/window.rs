//! The Studio window: header bar, pages and messages.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use studio_core::studio::launch::Launch;
use studio_core::studio::{MenuItem, Page, PageLabel, StudioWindow};

use crate::ask;
use crate::form_view::FormView;
use crate::performance::PerformanceWatch;
use crate::row_list::MenuMaker;
use crate::sound::Player;
use crate::studio::{Studio, StudioRef};

/// Size the window opens at, pixels.
const START_SIZE: (i32, i32) = (1440, 900);

/// The action of the menu's entries, with its group.
const COMMAND: &str = "command";
const WINDOW_GROUP: &str = "win";
const COMMAND_ACTION: &str = "win.command";

/// The group of the actions in a build button's menu, and the room between those buttons, pixels.
const TOOL_GROUP: &str = "tool";
const PRESS: &str = "press";
const TOOL_SPACING: i32 = 6;

/// Room around the message below a page, pixels.
const MESSAGE_MARGINS: (i32, i32) = (12, 4);

/// Time between two looks at the clock while something moves.
const TICK: Duration = Duration::from_millis(16);

/// Width of the list of files on the start page, pixels.
const RECENT_WIDTH: i32 = 560;

/// Before the place of a file in the menu of files opened last.
const RECENT: &str = "file.recent.";

/// The settings of the window: its size as "width height", and whether it fills the screen.
const SIZE_SETTING: &str = "carnelian/size";
const MAXIMIZED_SETTING: &str = "carnelian/maximized";

/// The commands on the header bar, with their icons. They are left out of the menu.
const HEADER: [(&str, &str); 4] = [
   ("file.open", "document-open-symbolic"),
   ("edit.undo", "edit-undo-symbolic"),
   ("edit.redo", "edit-redo-symbolic"),
   ("file.save", "document-save-symbolic"),
];

/// The window's parts that change.
struct StudioView {
   window: adw::ApplicationWindow,
   studio: StudioRef,
   title: adw::WindowTitle,
   header: adw::HeaderBar,
   buttons: Vec<(&'static str, gtk::Button)>,
   menu: gtk::MenuButton,
   /// The build's buttons.
   build_bar: gtk::Box,
   /// What happened last, below the page.
   message: gtk::Label,
   body: gtk::Stack,
   start: adw::StatusPage,
   player: Player,
   performance: PerformanceWatch,
   /// Runs while something moves by itself.
   clock: RefCell<Option<glib::SourceId>>,
   since: Instant,
   pages: RefCell<Option<adw::ViewStack>>,
   forms: RefCell<Vec<FormView>>,
   shortcuts: RefCell<Vec<MenuItem>>,
   opened: Cell<u64>,
}

/// Opens a window with what the command line names.
pub fn show(app: &adw::Application, launch: &Launch) {
   let studio = Studio::new();
   let view = StudioView::new(app, &studio);
   let (changed, hovered, commanded) = (Rc::downgrade(&view), Rc::downgrade(&view), Rc::downgrade(&view));
   studio.listen(
      move || changed.upgrade().into_iter().for_each(|view| view.refresh()),
      move || hovered.upgrade().into_iter().for_each(|view| view.follow_mouse()),
      move || commanded.upgrade().into_iter().for_each(|view| view.commit()),
   );

   // The window keeps its parts for as long as it is open.
   let kept = view.clone();
   view.window.connect_close_request(move |_| {
      if kept.studio.read(|window| window.is_closed()) {
         kept.remember_size();
         kept.stop_clock();
         return glib::Propagation::Proceed;
      }

      kept.commit();
      kept.studio.change(|window| window.request_close());
      glib::Propagation::Stop
   });

   studio.change(|window| window.launch(launch));

   // Files another program changed are asked about when the user comes back.
   let front = Rc::downgrade(&view);
   view.window.connect_is_active_notify(move |window| {
      if let Some(view) = front.upgrade().filter(|_| window.is_active()) {
         view.studio.change(StudioWindow::look_at_files);
      }
   });

   view.refresh();
   view.window.present();
   let started = studio.clone();
   glib::idle_add_local_once(move || started.read(|window| window.recorder().shown()));
}

impl StudioView {
   fn new(app: &adw::Application, studio: &StudioRef) -> Rc<Self> {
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

      let build_bar = gtk::Box::builder().spacing(TOOL_SPACING).visible(false).build();
      let menu = gtk::MenuButton::builder()
         .icon_name("open-menu-symbolic")
         .primary(true)
         .build();
      menu.set_tooltip_text(Some("Main menu"));
      header.pack_end(&menu);
      header.pack_end(&build_bar);

      let start = adw::StatusPage::builder()
         .icon_name("applications-engineering-symbolic")
         .title("Open a Game or a World")
         .description("A game's reference/project.json, or a world.json. Dropping the file here works too.")
         .build();
      let body = gtk::Stack::new();
      body.add_child(&start);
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
      let layout = adw::ToolbarView::new();
      layout.add_top_bar(&header);
      layout.set_content(Some(&body));
      layout.add_bottom_bar(&message);
      let (size, is_maximized) = studio.read(|window| {
         let known = window.settings().text(SIZE_SETTING);
         let known = known.as_deref().and_then(|text| text.split_once(' '));
         let size = known.and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
         (
            size.unwrap_or(START_SIZE),
            window.settings().text(MAXIMIZED_SETTING).is_some(),
         )
      });
      let window = adw::ApplicationWindow::builder()
         .application(app)
         .default_width(size.0)
         .default_height(size.1)
         .maximized(is_maximized)
         .content(&layout)
         .build();

      let command = gio::SimpleAction::new(COMMAND, Some(glib::VariantTy::STRING));
      let runner = studio.clone();
      command.connect_activate(move |_, id| {
         if let Some(id) = id.and_then(glib::Variant::get::<String>) {
            runner.command(&id);
         }
      });
      window.add_action(&command);
      add_about(&window);

      let drop = gtk::DropTarget::new(gio::File::static_type(), gdk::DragAction::COPY);
      let opener = studio.clone();
      drop.connect_drop(move |_, value, _, _| {
         let path = value.get::<gio::File>().ok().and_then(|file| file.path());
         path
            .iter()
            .for_each(|path| opener.change(|window| window.request_open(path)));
         path.is_some()
      });
      window.add_controller(drop);

      Rc::new(Self {
         performance: PerformanceWatch::new(studio, &window),
         window,
         studio: studio.clone(),
         title,
         header,
         buttons,
         menu,
         build_bar,
         message,
         body,
         start,
         player: Player::default(),
         clock: RefCell::default(),
         since: Instant::now(),
         pages: RefCell::default(),
         forms: RefCell::default(),
         shortcuts: RefCell::default(),
         opened: Cell::new(0),
      })
   }

   /// Writes down the window's size for the next start.
   fn remember_size(&self) {
      let (w, h) = self.window.default_size();
      self.studio.read(|window| {
         window.settings().set_text(SIZE_SETTING, &format!("{w} {h}"));
         window.settings().set_text(
            MAXIMIZED_SETTING,
            if self.window.is_maximized() { "true" } else { "" },
         );
      });
   }

   /// Gives the page what the user typed into a field and did not leave yet.
   fn commit(&self) {
      // The command may end the recording, whose report tells about the window.
      if self.studio.read(|window| window.recorder().is_recording()) {
         self.performance.note_display();
      }

      let page = self.studio.read(StudioWindow::current);

      if let Some(form) = self.forms.borrow().get(page) {
         form.commit();
      }
   }

   /// Takes what the page gives once: sound, text for the clipboard; and starts or stops the clock.
   fn take_results(self: &Rc<Self>) {
      if let Some(change) = self.studio.take(StudioWindow::take_sound) {
         let weak = Rc::downgrade(self);
         let failed = move |problem: String| {
            if let Some(view) = weak.upgrade() {
               view.studio.change(|window| window.sound_failed(&problem));
            }
         };
         self.player.change(&change, failed);
      }

      if let Some(text) = self.studio.take(StudioWindow::take_copied) {
         self.window.clipboard().set_text(&text);
      }

      if let Some(path) = self.studio.take(StudioWindow::take_opened) {
         let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(path)));
         launcher.launch(Some(&self.window), gio::Cancellable::NONE, |_| {});
      }

      let is_moving = self.studio.read(StudioWindow::is_moving);

      if !is_moving {
         self.stop_clock();
      } else if self.clock.borrow().is_none() {
         let weak = Rc::downgrade(self);
         let timer = glib::timeout_add_local(TICK, move || {
            let Some(view) = weak.upgrade() else {
               return glib::ControlFlow::Break;
            };
            let now = u64::try_from(view.since.elapsed().as_millis()).unwrap_or_default();
            view.studio.watch(|window| window.tick(now));
            glib::ControlFlow::Continue
         });
         self.clock.replace(Some(timer));
      }
   }

   fn stop_clock(&self) {
      if let Some(timer) = self.clock.take() {
         timer.remove();
      }
   }

   /// Shows what a game can be opened with, and the files opened last.
   fn show_start(&self, menus: &[MenuItem]) {
      let body = gtk::Box::builder()
         .orientation(gtk::Orientation::Vertical)
         .spacing(24)
         .halign(gtk::Align::Center)
         .build();
      let buttons = gtk::Box::builder().spacing(12).halign(gtk::Align::Center).build();
      body.append(&buttons);

      // The first menu is File: what can be done without a game is on the page too.
      let file = menus
         .first()
         .map(|menu| menu.items.as_slice())
         .unwrap_or_default();
      let commands = file.iter().take_while(|item| !item.id.is_empty());

      for item in commands.filter(|item| item.enabled && item.items.is_empty()) {
         let button = gtk::Button::builder()
            .label(&item.label)
            .css_classes(["pill"])
            .build();

         if item.id == "file.open" {
            button.add_css_class("suggested-action");
         }

         let (studio, id) = (self.studio.clone(), item.id.clone());
         button.connect_clicked(move |_| studio.command(&id));
         buttons.append(&button);
      }

      let recent: Vec<&MenuItem> = file
         .iter()
         .flat_map(|item| &item.items)
         .filter(|item| item.id.starts_with(RECENT))
         .collect();

      if !recent.is_empty() {
         let list = adw::PreferencesGroup::builder()
            .title("Opened Recently")
            .width_request(RECENT_WIDTH)
            .build();

         for item in recent {
            let path = PathBuf::from(&item.label);
            // A game's manifest is in the game's folder "reference".
            let folder = path
               .ancestors()
               .skip(1)
               .filter_map(|folder| folder.file_name())
               .find(|name| *name != "reference")
               .unwrap_or_default();
            let row = adw::ActionRow::builder()
               .title(glib::markup_escape_text(&folder.to_string_lossy()))
               .subtitle(glib::markup_escape_text(&item.label))
               .subtitle_lines(1)
               .activatable(true)
               .build();
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            let (studio, id) = (self.studio.clone(), item.id.clone());
            row.connect_activated(move |_| studio.command(&id));
            list.add(&row);
         }

         body.append(&list);
      }

      self.start.set_child(Some(&body));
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

   fn follow_mouse(self: &Rc<Self>) {
      let (page, elements) = self.studio.read(|window| {
         (
            window.current(),
            window.page().map(Page::hover_elements).unwrap_or_default(),
         )
      });

      if let Some(form) = self.forms.borrow().get(page) {
         form.update(&elements);
      }

      self.take_results();
   }

   /// Shows everything again.
   fn refresh(self: &Rc<Self>) {
      let (is_closed, opened, title) = self
         .studio
         .read(|window| (window.is_closed(), window.opened(), window.title()));

      if is_closed {
         self.window.close();
         return;
      }

      if opened != self.opened.replace(opened) {
         self.build_pages();
      }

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

      self.show_page_labels();
      self.performance.follow();
      self.window.set_title(Some(&title));
      let (name, app) = title.rsplit_once(" - ").unwrap_or((&title, ""));
      self.title.set_title(name);
      self.title.set_subtitle(app);
      self.show_commands();

      let status = self.studio.take(|window| window.status().to_string());

      self.message.set_text(&status);
      self.message.set_tooltip_text(Some(&status));
      self.message.set_visible(!status.is_empty());
      self.take_results();

      if let Some(question) = self.studio.take(|window| window.take_ask()) {
         ask::ask(&self.studio, question, &self.window);
      }
   }

   /// Shows the build's buttons on the header bar: what it makes is in a menu beside each.
   fn show_build_tools(&self) {
      let tools = self.studio.read(StudioWindow::tools);
      self.build_bar.set_visible(!tools.is_empty());

      while self.build_bar.observe_children().n_items() as usize > tools.len() {
         self
            .build_bar
            .last_child()
            .iter()
            .for_each(|child| self.build_bar.remove(child));
      }

      for (at, tool) in tools.iter().enumerate() {
         let known = self.build_bar.observe_children().item(at as u32);
         let button = known.and_downcast::<adw::SplitButton>();
         let plain = self
            .build_bar
            .observe_children()
            .item(at as u32)
            .and_downcast::<gtk::Button>();
         let icon = build_icon(&tool.id);
         let (studio, id) = (self.studio.clone(), tool.id.clone());

         if tool.items.is_empty() {
            let button = plain.unwrap_or_else(|| {
               let made = gtk::Button::from_icon_name(icon);
               made.connect_clicked(move |_| studio.command(&id));
               self.build_bar.append(&made);
               made
            });
            button.set_sensitive(tool.enabled);
            button.set_tooltip_text(Some(&tool.tip));
            continue;
         }

         let studio_of_press = studio;
         let button = button.unwrap_or_else(|| {
            let made = adw::SplitButton::builder().icon_name(icon).build();
            made.set_action_name(Some(&format!("{TOOL_GROUP}.{PRESS}")));
            self.build_bar.append(&made);
            made
         });
         let group = gio::SimpleActionGroup::new();
         let run = gio::SimpleAction::new(COMMAND, Some(glib::VariantTy::STRING));
         let studio = self.studio.clone();
         run.connect_activate(move |_, id| {
            if let Some(id) = id.and_then(glib::Variant::get::<String>) {
               studio.command(&id);
            }
         });
         group.add_action(&run);

         // Only the button waits for a build to end; its choices do not.
         let press = gio::SimpleAction::new(PRESS, None);
         press.set_enabled(tool.enabled);
         press.connect_activate(move |_, _| studio_of_press.command(&id));
         group.add_action(&press);
         let mut maker = MenuMaker::new(TOOL_GROUP, COMMAND);
         let menu = maker.menu(&tool.items);
         let studio = self.studio.clone();
         maker.add_actions(&group, move |id| studio.command(id));
         button.insert_action_group(TOOL_GROUP, Some(&group));
         button.set_menu_model(Some(&menu));
         button.set_tooltip_text(Some(&tool.tip));
      }
   }

   /// Shows the header bar's buttons, the menu and the keys.
   fn show_commands(&self) {
      let menus = self.studio.read(|window| window.menus());
      let help = self.studio.read(|window| window.help());
      let entries: Vec<MenuItem> = menus
         .iter()
         .flat_map(|menu| menu.items.clone())
         .chain(help.clone())
         .collect();

      if *self.shortcuts.borrow() == entries {
         return;
      }

      if self.forms.borrow().is_empty() {
         self.show_start(&menus);
      }

      for (id, button) in &self.buttons {
         if let Some(entry) = entries.iter().find(|entry| entry.id == *id) {
            button.set_sensitive(entry.enabled);
            button.set_tooltip_text(Some(&format!("{} ({})", entry.label, entry.shortcut)));
         }
      }

      if let Some(app) = self.window.application() {
         // The keys of a page that is no longer in front do nothing.
         for entry in self
            .shortcuts
            .borrow()
            .iter()
            .filter(|entry| !entry.shortcut.is_empty())
         {
            let action = gio::Action::print_detailed_name(COMMAND_ACTION, Some(&entry.id.to_variant()));
            app.set_accels_for_action(&action, &[]);
         }

         for entry in entries.iter().filter(|entry| !entry.shortcut.is_empty()) {
            let action = gio::Action::print_detailed_name(COMMAND_ACTION, Some(&entry.id.to_variant()));
            let keys = accelerator(&entry.shortcut);
            let keys: &[&str] = if entry.enabled { &[&keys] } else { &[] };
            app.set_accels_for_action(&action, keys);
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
      about.append(Some("About CapsuleCreatures Studio"), Some("win.about"));
      model.append_section(None, &about);
      let studio = self.studio.clone();
      maker.add_actions(&self.window, move |id| studio.command(id));
      self.menu.set_menu_model(Some(&model));
      self.show_build_tools();
      self.shortcuts.replace(entries);
   }
}

/// "Ctrl+Shift+Z" as GTK writes it.
fn accelerator(keys: &str) -> String {
   let mut parts: Vec<&str> = keys.split('+').collect();
   let key = parts.pop().unwrap_or_default();
   let modifiers: String = parts.iter().map(|part| format!("<{part}>")).collect();
   format!("{modifiers}{key}")
}

/// The icon of a command of the build.
fn build_icon(id: &str) -> &'static str {
   match id {
      "build.start" => "applications-engineering-symbolic",
      "build.debug" => "media-playback-start-symbolic",
      _ => "media-playback-stop-symbolic",
   }
}

/// The icon of a page.
fn page_icon(id: &str) -> &'static str {
   match id {
      "world" => "mark-location-symbolic",
      "assets" => "image-x-generic-symbolic",
      "scripts" => "utilities-terminal-symbolic",
      "battle" => "applications-games-symbolic",
      "project" => "preferences-system-symbolic",
      "build" => "applications-engineering-symbolic",
      "audio" => "audio-x-generic-symbolic",
      "bestiary" => "view-list-symbolic",
      _ => "text-x-generic-symbolic",
   }
}

fn add_about(window: &adw::ApplicationWindow) {
   let about = gio::SimpleAction::new("about", None);
   let parent = window.downgrade();
   about.connect_activate(move |_, _| {
      let dialog = adw::AboutDialog::builder()
         .application_name("CapsuleCreatures Studio")
         .application_icon("applications-engineering-symbolic")
         .version(env!("CARGO_PKG_VERSION"))
         .comments("Edits CapsuleCreatures games")
         .license_type(gtk::License::Mpl20)
         .build();
      dialog.present(parent.upgrade().as_ref());
   });
   window.add_action(&about);
}
