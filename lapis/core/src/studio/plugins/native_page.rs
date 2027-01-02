//! A plugin's native panel as a page or a tab, and as a panel of the Battle page.

use std::rc::Rc;

use super::native_view::{NativeView, Said};
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::plugins::registry::Panel as PanelInfo;
use crate::studio::GameRef;
use crate::studio::battle::{BattleSession, Desk, Panel};
use crate::studio::form::{Element, Input};
use crate::studio::page::{Ask, Page};

/// A native panel as a page.
pub struct NativePage {
   game: GameRef,
   view: NativeView,
   changes: u64,
   status: Option<String>,
   ask: Option<Ask>,
}

impl NativePage {
   /// The page for a panel.
   pub fn new(game: &GameRef, panel: PanelInfo) -> Self {
      Self {
         game: Rc::clone(game),
         view: NativeView::new(panel),
         changes: 0,
         status: None,
         ask: None,
      }
   }
}

impl Page for NativePage {
   fn id(&self) -> &str {
      &self.view.panel().id
   }

   fn title(&self) -> &str {
      &self.view.panel().title
   }

   fn revision(&self) -> u64 {
      let documents = self.game.workspace().documents();
      self.changes + documents.iter().map(|document| document.revision()).sum::<u64>()
   }

   fn form(&self) -> Element {
      self.view.form(&self.game)
   }

   fn input(&mut self, id: &str, input: Input) {
      let Said { status, refused, .. } = self.view.input(&self.game, id, &input);
      self.changes += 1;
      self.status = status.or(self.status.take());

      if let Some((label, problem)) = refused {
         self.status = Some(format!("{label}: {problem}"));
         self.ask = Some(Ask::tell(&label, &problem));
      }
   }

   fn take_ask(&mut self) -> Option<Ask> {
      self.ask.take()
   }

   fn take_status(&mut self) -> Option<String> {
      self.status.take()
   }

   fn shown(&mut self) {
      self.changes += 1;
   }

   fn is_dirty(&self) -> bool {
      let documents = self.view.documents(&self.game);
      documents.iter().any(|document| document.is_dirty())
   }

   fn undo_label(&self) -> Option<String> {
      self.view.document()?.undo_label()
   }

   fn redo_label(&self) -> Option<String> {
      self.view.document()?.redo_label()
   }

   fn undo(&mut self) {
      self.view.document().iter().for_each(|document| {
         document.undo();
      });
      self.changes += 1;
   }

   fn redo(&mut self) {
      self.view.document().iter().for_each(|document| {
         document.redo();
      });
      self.changes += 1;
   }

   fn save(&mut self) -> Outcome<()> {
      let documents = self.view.documents(&self.game).into_iter();
      let mut unsaved = documents.filter(|document| document.is_dirty());
      unsaved.try_for_each(|document| document.save())
   }
}

/// A native panel in the Battle page's navigator.
pub struct NativeBattlePanel {
   desk: Desk,
   view: NativeView,
}

impl NativeBattlePanel {
   /// The panel.
   pub fn new(session: &Rc<BattleSession>, panel: PanelInfo) -> Self {
      Self {
         desk: Desk::new(session),
         view: NativeView::new(panel),
      }
   }
}

impl Panel for NativeBattlePanel {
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
      self.view.form(&self.desk.session.game)
   }

   fn input(&mut self, id: &str, input: Input) {
      let Said { status, refused, .. } = self.view.input(&self.desk.session.game, id, &input);
      self.desk.touch();
      status.into_iter().for_each(|line| self.desk.say(line));

      if let Some((label, problem)) = refused {
         self.desk.warn(&label, &problem);
      }
   }

   fn document(&self) -> Option<DocumentRef> {
      self.view.document().or_else(|| Some(self.desk.document()))
   }
}
