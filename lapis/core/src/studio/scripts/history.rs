//! The scripts being edited, with what Undo takes back: every change of the sources, the settings and the
//! placeholders is one step.

use std::path::Path;
use std::rc::Rc;

use indexmap::IndexMap;

use crate::documents::Workspace;
use crate::error::Outcome;
use crate::json::{Json, format_flat};
use crate::scripts::battle_names::follow_game_rename;
use crate::scripts::{OutlineKind, ScriptProject};

/// Steps Undo can take back.
const MOST_STEPS: usize = 200;

/// A renamed declaration, which the battle data follows at once.
#[derive(Clone, Debug)]
pub struct Rename {
   /// What was renamed.
   pub kind: OutlineKind,
   /// Its old name.
   pub old: String,
   /// Its new name.
   pub new: String,
}

/// The manifest and the texts at one moment.
#[derive(Clone)]
struct State {
   manifest: Json,
   texts: IndexMap<String, Rc<str>>,
}

struct Step {
   label: String,
   /// What to go back to; for a step taken back, what to go forward to.
   state: State,
   rename: Option<Rename>,
}

/// A scripts manifest and its sources with their history.
pub struct EditedScripts {
   /// The scripts.
   pub project: ScriptProject,
   /// The manifest as it was saved last, as text: the order of its keys counts.
   saved_manifest: String,
   undo: Vec<Step>,
   redo: Vec<Step>,
}

impl EditedScripts {
   /// Opens a manifest as part of a game.
   pub fn open(path: &Path, workspace: &Rc<Workspace>) -> Outcome<Self> {
      let mut project = ScriptProject::open(path)?;
      project.workspace = Some(Rc::clone(workspace));
      Ok(Self {
         saved_manifest: format_flat(&project.manifest),
         project,
         undo: Vec::new(),
         redo: Vec::new(),
      })
   }

   fn state(&self) -> State {
      State {
         manifest: self.project.manifest.clone(),
         texts: self.project.texts.clone(),
      }
   }

   fn restore(&mut self, state: State) {
      self.project.manifest = state.manifest;
      self.project.texts = state.texts;
      self.project.manifest_is_dirty = format_flat(&self.project.manifest) != self.saved_manifest;
   }

   /// Makes a change as one step; a refused one changes nothing.
   pub fn edit<T>(
      &mut self,
      label: &str,
      change: impl FnOnce(&mut ScriptProject) -> Outcome<T>,
   ) -> Outcome<T> {
      let before = self.state();
      let result = change(&mut self.project);

      if result.is_err() {
         self.restore(before);
         return result;
      }

      let is_changed = format_flat(&before.manifest) != format_flat(&self.project.manifest)
         || before.texts != self.project.texts;

      if is_changed {
         let surplus = (self.undo.len() + 1).saturating_sub(MOST_STEPS);
         self.undo.drain(..surplus);
         self.redo.clear();
         self.undo.push(Step {
            label: label.to_string(),
            state: before,
            rename: None,
         });
      }

      result
   }

   /// Renames a declaration as one step; undoing it renames it back in the battle data too.
   pub fn rename(&mut self, rename: Rename) -> Outcome<usize> {
      let count = self.edit("Rename", |project| project.rename(&rename.old, &rename.new))?;

      // A rename always changes at least the declaration, so the last step is its own.
      if let Some(step) = self.undo.last_mut() {
         step.rename = Some(rename);
      }

      Ok(count)
   }

   /// What Undo takes back.
   pub fn undo_label(&self) -> Option<&str> {
      self.undo.last().map(|step| step.label.as_str())
   }

   /// What Redo makes again.
   pub fn redo_label(&self) -> Option<&str> {
      self.redo.last().map(|step| step.label.as_str())
   }

   /// Takes the last change back. Tells whether there was one.
   pub fn undo(&mut self) -> bool {
      let Some(step) = self.undo.pop() else {
         return false;
      };
      let taken_back = self.go_to(step, true);
      self.redo.push(taken_back);
      true
   }

   /// Makes the last change taken back again. Tells whether there was one.
   pub fn redo(&mut self) -> bool {
      let Some(step) = self.redo.pop() else {
         return false;
      };
      let made_again = self.go_to(step, false);
      self.undo.push(made_again);
      true
   }

   /// Goes to a step's state. Gives the step that leads back here.
   fn go_to(&mut self, step: Step, is_back: bool) -> Step {
      let here = self.state();

      if let Some(rename) = &step.rename {
         let names = (rename.old.as_str(), rename.new.as_str());
         let names = if is_back { (names.1, names.0) } else { names };
         let battle = self.project.manifest.text("battle");

         if let Some(battle) = battle.map(|battle| self.project.folder().join(battle)) {
            let workspace = self.project.workspace.as_deref();
            follow_game_rename(&battle, workspace, rename.kind, names);
         }
      }

      self.restore(step.state);
      Step {
         state: here,
         label: step.label,
         rename: step.rename,
      }
   }

   /// Writes everything that changed.
   pub fn save(&mut self) -> Outcome<()> {
      self.project.save()?;
      self.saved_manifest = format_flat(&self.project.manifest);
      Ok(())
   }

   /// Takes over what other editors wrote to the files; the steps up to then cannot be taken back any more.
   pub fn refresh(&mut self) {
      if self.project.refresh() {
         self.undo.clear();
         self.redo.clear();

         if !self.project.manifest_is_dirty {
            self.saved_manifest = format_flat(&self.project.manifest);
         }
      }
   }
}
