//! The window's state, shared by the controls.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::glib;
use studio_core::studio::{Canvas, Input, Page, Settings, StudioWindow};

/// Called after a change.
type Listener = RefCell<Option<Box<dyn Fn()>>>;

/// Tells whether something happened.
type Check = Box<dyn Fn() -> bool>;

/// The Studio window's state. Controls pass on what the user does; the window shows everything again soon after, once
/// for all the changes until then. Never at once: a change may come from a control the new form no longer holds.
pub struct Studio {
   window: RefCell<StudioWindow>,
   on_change: Listener,
   on_hover: Listener,
   before_command: Listener,
   is_waiting: Cell<bool>,
   /// The command that ran last, until it was answered.
   command: RefCell<Option<String>>,
   /// Tells whether the entry the user wanted to take away is gone.
   removal: RefCell<Option<Check>>,
}

/// The state as the controls keep it.
pub type StudioRef = Rc<Studio>;

impl Studio {
   /// The state of a window without a game.
   pub fn new() -> StudioRef {
      Rc::new(Self {
         window: RefCell::new(StudioWindow::with_settings(Settings::load())),
         on_change: RefCell::default(),
         on_hover: RefCell::default(),
         before_command: RefCell::default(),
         is_waiting: Cell::new(false),
         command: RefCell::default(),
         removal: RefCell::default(),
      })
   }

   /// Sets what runs after changes, and before a command so that it counts what the user is typing.
   pub fn listen(
      &self,
      on_change: impl Fn() + 'static,
      on_hover: impl Fn() + 'static,
      before_command: impl Fn() + 'static,
   ) {
      self.before_command.replace(Some(Box::new(before_command)));
      self.on_change.replace(Some(Box::new(on_change)));
      self.on_hover.replace(Some(Box::new(on_hover)));
   }

   /// Reads the state.
   pub fn read<T>(&self, action: impl FnOnce(&StudioWindow) -> T) -> T {
      action(&self.window.borrow())
   }

   /// Changes the state without showing it again: for what is taken once.
   pub fn take<T>(&self, action: impl FnOnce(&mut StudioWindow) -> T) -> T {
      action(&mut self.window.borrow_mut())
   }

   /// Changes the state and shows it again.
   pub fn change(self: &Rc<Self>, action: impl FnOnce(&mut StudioWindow)) {
      {
         let mut window = self.window.borrow_mut();
         action(&mut window);
         window.follow_wishes();
      }

      self.changed();
   }

   /// Runs an entry of the menus.
   pub fn command(self: &Rc<Self>, id: &str) {
      if let Some(listener) = self.before_command.borrow().as_ref() {
         listener();
      }

      self.command.replace(Some(id.to_string()));
      self.change(|window| window.command(id));
   }

   /// The command that ran since the last call.
   pub fn take_command(&self) -> Option<String> {
      self.command.take()
   }

   /// The user wants to take something away; `is_gone` tells later whether it is.
   pub fn expect_removal(&self, is_gone: impl Fn() -> bool + 'static) {
      self.removal.replace(Some(Box::new(is_gone)));
   }

   /// What undoing calls the removal the user asked for, once it happened (empty: it did not).
   pub fn take_removed(&self) -> String {
      let is_gone = self.removal.take().is_some_and(|is_gone| is_gone());
      let label = self.read(|window| window.page().and_then(Page::undo_label));
      label.filter(|_| is_gone).unwrap_or_default()
   }

   /// Shows everything again soon.
   pub fn changed(self: &Rc<Self>) {
      if !self.is_waiting.replace(true) {
         let studio = self.clone();
         glib::idle_add_local_once(move || {
            studio.is_waiting.set(false);

            if let Some(listener) = studio.on_change.borrow().as_ref() {
               listener();
            }
         });
      }
   }

   /// Passes on what the user did with an element.
   pub fn input(self: &Rc<Self>, id: &str, input: Input) {
      self.change(|window| {
         window.input(id, input);
      });
   }

   /// Uses a canvas of the page in front.
   pub fn canvas<T>(&self, id: &str, action: impl FnOnce(&mut dyn Canvas) -> T) -> Option<T> {
      self.window.borrow_mut().canvas(id, action)
   }

   /// Does something that often changes only what follows the mouse, and shows again what it changed.
   pub fn watch<T>(self: &Rc<Self>, action: impl FnOnce(&mut StudioWindow) -> T) -> T {
      let shown = |window: &StudioWindow| {
         (
            window.current(),
            window.revision(),
            window.page().map(Page::revision),
         )
      };
      let (result, is_changed) = {
         let mut window = self.window.borrow_mut();
         let before = shown(&window);
         let result = action(&mut window);
         window.follow_wishes();
         (result, shown(&window) != before)
      };

      if is_changed {
         self.changed();
      } else if let Some(listener) = self.on_hover.borrow().as_ref().filter(|_| !self.is_waiting.get()) {
         listener();
      }

      result
   }

   /// Does something with a canvas of the page in front, and shows again what it changed.
   pub fn use_canvas<T>(self: &Rc<Self>, id: &str, action: impl FnOnce(&mut dyn Canvas) -> T) -> Option<T> {
      self.watch(|window| window.canvas(id, action))
   }
}
