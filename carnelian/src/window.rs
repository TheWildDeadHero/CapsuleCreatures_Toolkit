//! The Studio window: what both of its views share. It asks for the view before anything is open for the first time.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use studio_core::studio::launch::Launch;
use studio_core::studio::{StudioWindow, View};

use crate::ask;
use crate::commands::{CommandKeys, PREFERENCES_ACTION, SHORTCUTS_ACTION, add_command_action};
use crate::native::NativeView;
use crate::onboarding;
use crate::performance::PerformanceWatch;
use crate::preferences;
use crate::python_view::PythonView;
use crate::shortcuts;
use crate::sound::Player;
use crate::studio::{Studio, StudioRef};

/// The application's name in the settings.
const SETTINGS_NAME: &str = "carnelian";

/// Size the window opens at, pixels.
const START_SIZE: (i32, i32) = (1440, 900);

/// Time between two looks at the clock while something moves.
const TICK: Duration = Duration::from_millis(16);

/// The settings of the window: its size as "width height", and whether it fills the screen.
const SIZE_SETTING: &str = "carnelian/size";
const MAXIMIZED_SETTING: &str = "carnelian/maximized";

/// The keys of the application's own dialogs.
const DIALOG_KEYS: [(&str, &str); 2] = [
   (PREFERENCES_ACTION, "<Control>comma"),
   (SHORTCUTS_ACTION, "<Control>question"),
];

/// The command that saves everything, and the one that is off while a build runs.
const SAVE: &str = "file.save";
const BUILD: &str = "build.start";

/// The notification that tells about the end of a build.
const BUILD_NOTIFICATION: &str = "build";

/// What happened, for a view to tell.
#[derive(Debug, Default)]
pub struct Told {
   /// What happened last.
   pub status: String,
   /// Whether it answers a command of the user.
   pub is_answer: bool,
   /// Whether a build ended.
   pub is_build_end: bool,
   /// What was taken away, as the command to undo is called (empty: nothing).
   pub removed: String,
}

/// A view of the window.
pub trait Shell {
   /// What goes into the window.
   fn widget(&self) -> gtk::Widget;

   /// Shows everything again.
   fn refresh(&self, title: &str);

   /// Tells what happened.
   fn tell(&self, told: &Told);

   /// Shows what follows the mouse.
   fn follow_mouse(&self);

   /// Gives the page what the user typed into a field and did not leave yet.
   fn commit(&self);
}

/// The window and what runs beside its view.
pub struct Window {
   window: adw::ApplicationWindow,
   studio: StudioRef,
   shell: RefCell<Option<Rc<dyn Shell>>>,
   view: Cell<Option<View>>,
   /// What the command line names, until the view is chosen.
   launch: RefCell<Option<Launch>>,
   keys: CommandKeys,
   player: Player,
   performance: PerformanceWatch,
   /// Runs while something moves by itself.
   clock: RefCell<Option<glib::SourceId>>,
   since: Instant,
   /// What was told last.
   status: RefCell<String>,
   is_building: Cell<bool>,
}

/// Opens a window with what the command line names.
pub fn show(app: &adw::Application, launch: &Launch) {
   let studio = Studio::new();
   let view = Window::new(app, &studio, launch);
   let (changed, hovered, commanded) = (Rc::downgrade(&view), Rc::downgrade(&view), Rc::downgrade(&view));
   studio.listen(
      move || changed.upgrade().into_iter().for_each(|view| view.refresh()),
      move || hovered.upgrade().into_iter().for_each(|view| view.follow_mouse()),
      move || commanded.upgrade().into_iter().for_each(|view| view.commit()),
   );

   // The window keeps its parts for as long as it is open.
   let kept = view.clone();
   view.window.connect_close_request(move |_| {
      // Nothing is open before the view is chosen: the question comes again at the next start.
      if kept.view.get().is_none() || kept.studio.read(StudioWindow::is_closed) {
         kept.remember_size();
         kept.stop_clock();
         return glib::Propagation::Proceed;
      }

      kept.commit();
      kept.studio.change(StudioWindow::request_close);
      glib::Propagation::Stop
   });

   // Files another program changed are asked about when the user comes back.
   let front = Rc::downgrade(&view);
   view.window.connect_is_active_notify(move |window| {
      if let Some(view) = front
         .upgrade()
         .filter(|view| window.is_active() && view.view.get().is_some())
      {
         view.studio.change(StudioWindow::look_at_files);
      }
   });

   match studio.take(|window| window.use_chosen_view(SETTINGS_NAME)) {
      Some(chosen) => view.start(chosen),
      None => view.ask_view(),
   }

   view.window.present();
   let started = studio.clone();
   glib::idle_add_local_once(move || started.read(|window| window.recorder().shown()));
}

impl Window {
   fn new(app: &adw::Application, studio: &StudioRef, launch: &Launch) -> Rc<Self> {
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
         .title("CapsuleCreatures Studio")
         .build();
      Rc::new(Self {
         performance: PerformanceWatch::new(studio, &window),
         window,
         studio: studio.clone(),
         shell: RefCell::default(),
         view: Cell::default(),
         launch: RefCell::new(Some(launch.clone())),
         keys: CommandKeys::default(),
         player: Player::default(),
         clock: RefCell::default(),
         since: Instant::now(),
         status: RefCell::default(),
         is_building: Cell::default(),
      })
   }

   /// Asks for the view: nothing else can be done until it is chosen.
   fn ask_view(self: &Rc<Self>) {
      let weak = Rc::downgrade(self);
      let page = onboarding::page(move |chosen| {
         if let Some(view) = weak.upgrade() {
            view
               .studio
               .take(|window| window.choose_view(SETTINGS_NAME, chosen));
            view.start(chosen);
         }
      });
      self.window.set_content(Some(&page));
   }

   /// Shows the window in a view for the first time, and opens what the command line names.
   fn start(self: &Rc<Self>, chosen: View) {
      self.add_actions();
      self.show_view(chosen);

      if let Some(launch) = self.launch.take() {
         self.studio.change(|window| window.launch(&launch));
      }

      self.refresh();
   }

   /// What the menus and the keys run, and what can be dropped on the window.
   fn add_actions(self: &Rc<Self>) {
      add_command_action(&self.window, &self.studio);
      add_about(&self.window);
      let add = |name: &str, run: fn(&Rc<Self>)| {
         let action = gio::SimpleAction::new(name, None);
         let weak = Rc::downgrade(self);
         action.connect_activate(move |_, _| weak.upgrade().iter().for_each(run));
         self.window.add_action(&action);
      };
      add("preferences", Self::show_preferences);
      add("shortcuts", |view| {
         shortcuts::show(&view.studio, &view.window);
      });

      if let Some(app) = self.window.application() {
         for (action, keys) in DIALOG_KEYS {
            app.set_accels_for_action(action, &[keys]);
         }
      }

      let drop = gtk::DropTarget::new(gio::File::static_type(), gdk::DragAction::COPY);
      let opener = self.studio.clone();
      drop.connect_drop(move |_, value, _, _| {
         let path = value.get::<gio::File>().ok().and_then(|file| file.path());
         path
            .iter()
            .for_each(|path| opener.change(|window| window.request_open(path)));
         path.is_some()
      });
      self.window.add_controller(drop);
   }

   /// Puts a view into the window. The pages, their changes and what is open stay as they are.
   fn show_view(&self, chosen: View) {
      let shell: Rc<dyn Shell> = match chosen {
         View::Native => Rc::new(NativeView::new(&self.window, &self.studio)),
         View::Python => Rc::new(PythonView::new(&self.window, &self.studio)),
      };
      self.window.set_content(Some(&shell.widget()));
      self.shell.replace(Some(shell));
      self.view.set(Some(chosen));
   }

   fn show_preferences(self: &Rc<Self>) {
      let weak = Rc::downgrade(self);
      let choose = move |chosen: View| {
         if let Some(view) = weak.upgrade().filter(|view| view.view.get() != Some(chosen)) {
            view.commit();
            view
               .studio
               .change(|window| window.choose_view(SETTINGS_NAME, chosen));
            view.show_view(chosen);
         }
      };
      preferences::show(self.view.get().unwrap_or_default(), &self.window, choose);
   }

   /// The view that is shown.
   fn shell(&self) -> Option<Rc<dyn Shell>> {
      self.shell.borrow().clone()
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

      self.shell().into_iter().for_each(|shell| shell.commit());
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

   fn follow_mouse(self: &Rc<Self>) {
      self.shell().into_iter().for_each(|shell| shell.follow_mouse());
      self.take_results();
   }

   /// Shows everything again.
   fn refresh(self: &Rc<Self>) {
      let (is_closed, title) = self.studio.read(|window| (window.is_closed(), window.title()));

      if is_closed {
         self.window.close();
         return;
      }

      let Some(shell) = self.shell() else {
         return;
      };
      shell.refresh(&title);
      self.performance.follow();
      self.window.set_title(Some(&title));
      self.show_keys();
      let question = self.studio.take(StudioWindow::take_ask);
      let told = self.news(question.is_some());
      shell.tell(&told);

      if told.is_build_end && !self.window.is_active() {
         self.notify(&told.status);
      }

      self.take_results();

      if let Some(question) = question {
         ask::ask(&self.studio, question, &self.window);
      }
   }

   fn show_keys(&self) {
      if let Some(app) = self.window.application() {
         let entries = self.studio.read(|window| {
            let menus = window.menus().into_iter().flat_map(|menu| menu.items);
            menus.chain(window.help()).collect::<Vec<_>>()
         });
         self.keys.show(&app, &entries);
      }
   }

   /// What happened since the window was shown last. What a question is about did not happen yet.
   fn news(&self, is_asking: bool) -> Told {
      let status = self.studio.take(|window| window.status().to_string());
      let is_building = self.studio.read(|window| {
         let tools = window.tools();
         tools.iter().any(|tool| tool.id == BUILD && !tool.enabled)
      });
      let is_build_end = self.is_building.replace(is_building) && !is_building;
      let is_new = self.status.replace(status.clone()) != status;
      let command = self.studio.take_command();

      // Saving again tells the same again.
      let is_answer = command.is_some_and(|command| is_new || command == SAVE) && !status.is_empty();
      Told {
         status,
         is_answer: is_answer && !is_build_end,
         is_build_end,
         removed: if is_asking {
            String::new()
         } else {
            self.studio.take_removed()
         },
      }
   }

   /// Tells on the desktop that a build ended, for a user who works elsewhere meanwhile.
   fn notify(&self, status: &str) {
      if let Some(app) = self.window.application() {
         app.send_notification(Some(BUILD_NOTIFICATION), &gio::Notification::new(status));
      }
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
