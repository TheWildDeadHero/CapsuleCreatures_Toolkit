//! A plugin's panel as a page or a tab, and as a panel of the Battle page.

use std::rc::Rc;

use super::python_view::{Deed, PythonView};
use crate::error::Outcome;
use crate::plugins::registry::Panel as PanelInfo;
use crate::studio::GameRef;
use crate::studio::battle::{BattleSession, Desk, Panel};
use crate::studio::form::{Element, Input};
use crate::studio::page::{Answer, Ask, Page};

/// A plugin's panel as a page.
pub struct PythonPage {
   game: GameRef,
   view: PythonView,
   changes: u64,
   status: Option<String>,
   ask: Option<Ask>,
}

impl PythonPage {
   /// The page for a panel.
   pub fn new(game: &GameRef, panel: PanelInfo) -> Self {
      Self {
         game: Rc::clone(game),
         view: PythonView::new(panel),
         changes: 0,
         status: None,
         ask: None,
      }
   }

   fn take(&mut self, deed: Deed) {
      self.changes += 1;

      match deed {
         Deed::Nothing => {}
         Deed::Say(line) => self.status = Some(line),
         Deed::Warn(problem) => self.ask = Some(Ask::tell(&self.view.panel().title, &problem)),
         Deed::Ask(ask) => self.ask = Some(ask),
      }
   }
}

impl Page for PythonPage {
   fn id(&self) -> &str {
      &self.view.panel().id
   }

   fn title(&self) -> &str {
      &self.view.panel().title
   }

   fn revision(&self) -> u64 {
      self.changes
   }

   fn form(&self) -> Element {
      self.view.form()
   }

   fn input(&mut self, id: &str, _input: Input) {
      let deed = self.view.input(&self.game, id);
      self.take(deed);
   }

   fn take_ask(&mut self) -> Option<Ask> {
      self.ask.take()
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let deed = self.view.answer(&self.game, id, answer);
      self.take(deed);
   }

   fn take_status(&mut self) -> Option<String> {
      self.status.take()
   }

   fn is_moving(&self) -> bool {
      self.view.is_open()
   }

   fn tick(&mut self, now: u64) {
      if let Some(deed) = self.view.tick(now) {
         self.take(deed);
      }
   }

   fn is_dirty(&self) -> bool {
      false
   }

   fn undo_label(&self) -> Option<String> {
      None
   }

   fn redo_label(&self) -> Option<String> {
      None
   }

   fn undo(&mut self) {}

   fn redo(&mut self) {}

   fn save(&mut self) -> Outcome<()> {
      Ok(())
   }
}

/// A plugin's panel in the Battle page's navigator.
pub struct BattlePanel {
   desk: Desk,
   view: PythonView,
}

impl BattlePanel {
   /// The panel.
   pub fn new(session: &Rc<BattleSession>, panel: PanelInfo) -> Self {
      Self {
         desk: Desk::new(session),
         view: PythonView::new(panel),
      }
   }

   fn take(&mut self, deed: Deed) {
      self.desk.touch();

      match deed {
         Deed::Nothing => {}
         Deed::Say(line) => self.desk.say(line),
         Deed::Warn(problem) => self.desk.warn(&self.view.panel().title, &problem),
         Deed::Ask(ask) => self.desk.ask(ask),
      }
   }
}

impl Panel for BattlePanel {
   fn id(&self) -> &str {
      &self.view.panel().id
   }

   fn title(&self) -> String {
      self.view.panel().title.clone()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      self.view.form()
   }

   fn input(&mut self, id: &str, _input: Input) {
      let deed = self.view.input(&self.desk.session.game, id);
      self.take(deed);
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let deed = self.view.answer(&self.desk.session.game, id, answer);
      self.take(deed);
   }

   fn is_moving(&self) -> bool {
      self.view.is_open()
   }

   fn tick(&mut self, now: u64) {
      if let Some(deed) = self.view.tick(now) {
         self.take(deed);
      }
   }
}
