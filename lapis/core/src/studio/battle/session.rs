//! What the Battle page's panels share: the open battle data, whether it compiles, and jumps between panels.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::checker::Checker;
use crate::battle::BattleProject;
use crate::studio::GameRef;

/// The id of the panel of the effect logic.
pub const EFFECTS_PANEL: &str = "effects";

/// The panel of the ruleset's formulas.
pub const RULES_PANEL: &str = "rules";

/// A wish to see another panel with something chosen in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Jump {
   /// The panel's id.
   pub panel: String,
   /// What to choose there, such as an effect owner ("move:tackle"); empty for nothing.
   pub chosen: String,
}

/// What compiling the battle data said last.
#[derive(Clone, Debug, Default)]
struct Compiled {
   /// The state of the documents then; empty before the first time.
   revisions: Vec<u64>,
   problem: Option<String>,
}

/// The open battle data, shared by the panels.
pub struct BattleSession {
   /// The game.
   pub game: GameRef,
   /// The battle data.
   pub project: Rc<BattleProject>,
   compiled: RefCell<Compiled>,
   checker: Checker,
   /// Grows when compiling says something new.
   verdicts: Cell<u64>,
   jump: RefCell<Option<Jump>>,
}

impl BattleSession {
   /// Shares battle data between panels.
   pub fn new(game: &GameRef, project: Rc<BattleProject>) -> Rc<Self> {
      Rc::new(Self {
         game: Rc::clone(game),
         project,
         compiled: RefCell::default(),
         checker: Checker::default(),
         verdicts: Cell::new(0),
         jump: RefCell::default(),
      })
   }

   /// Grows with every change of the battle's documents and of what compiling says.
   pub fn revision(&self) -> u64 {
      let documents = self.project.edited_documents();
      self.verdicts.get() + documents.iter().map(|document| document.revision()).sum::<u64>()
   }

   /// Whether something changed since the last compile.
   pub fn is_stale(&self) -> bool {
      self.compiled.borrow().revisions != self.project.revisions()
   }

   /// Compiles for the game's platforms, unless nothing changed. Gives what is wrong.
   pub fn compile(&self) -> Option<String> {
      if self.is_stale() {
         self.take_verdict(self.project.revisions(), &self.project.target_errors());
      }

      self.compiled.borrow().problem.clone()
   }

   fn take_verdict(&self, revisions: Vec<u64>, errors: &[String]) {
      self.compiled.replace(Compiled {
         revisions,
         problem: (!errors.is_empty()).then(|| errors.join("; ")),
      });
      self.verdicts.set(self.verdicts.get() + 1);
   }

   /// Starts to compile beside the window, unless it does already. [`BattleSession::take_checked`] has the answer.
   pub fn check(&self) {
      if !self.checker.is_busy() {
         self.checker.start(&self.project);
      }
   }

   /// Takes what compiling beside the window said, once it is there. Tells whether it is new; an answer about
   /// documents that changed meanwhile is not.
   pub fn take_checked(&self) -> bool {
      let Some(checked) = self.checker.take() else {
         return false;
      };

      if checked.revisions.is_empty() {
         // The thread failed: the window waits this once.
         self.compile();
         return true;
      }

      let is_current = self.is_stale() && checked.revisions == self.project.revisions();

      if is_current {
         self.take_verdict(checked.revisions, &checked.errors);
      }

      is_current
   }

   /// What the last compile said: nothing before the first one, otherwise the problem or that there is none.
   pub fn verdict(&self) -> Option<Result<(), String>> {
      let compiled = self.compiled.borrow();
      let was_compiled = !compiled.revisions.is_empty();
      was_compiled.then(|| compiled.problem.clone().map_or(Ok(()), Err))
   }

   /// Asks for another panel to come to the front.
   pub fn jump_to(&self, panel: &str, chosen: &str) {
      self.jump.replace(Some(Jump {
         panel: panel.to_string(),
         chosen: chosen.to_string(),
      }));
   }

   /// The panel asked for, once.
   pub fn take_jump(&self) -> Option<Jump> {
      self.jump.take()
   }
}
