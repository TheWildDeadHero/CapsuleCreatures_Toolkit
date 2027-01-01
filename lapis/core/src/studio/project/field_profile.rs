//! What the pages of the Field frame tab share: the game's profile with its edits, or the engine's own to look at.

use std::cell::Ref;

use super::desk::Desk;
use crate::documents::DocumentRef;
use crate::documents::Owner;
use crate::error::Outcome;
use crate::json::Json;
use crate::project::field_profile;
use crate::studio::GameRef;
use std::rc::Rc;

/// The profile a game's field runs by.
pub struct Profile {
   /// What the tab has to say.
   pub desk: Desk,
   owner: Rc<Owner>,
   own: Option<DocumentRef>,
   /// The engine's own profile; nothing when it cannot be read.
   engine: Option<Json>,
   /// Why the engine's profile is shown.
   why: String,
   /// The project's "field" entry the profile was opened for.
   named: Option<Json>,
}

impl Profile {
   /// The profile of a game.
   pub fn new(game: &GameRef) -> Self {
      let mut profile = Self {
         desk: Desk::new(game),
         owner: Rc::default(),
         own: None,
         engine: field_profile::engine_default().ok(),
         why: String::new(),
         named: None,
      };
      profile.open();
      profile
   }

   fn named_now(&self) -> Option<Json> {
      let project = self.desk.project()?;
      let data = project.data();
      data.given(field_profile::PROJECT_KEY).cloned()
   }

   /// Opens the profile the project names.
   fn open(&mut self) {
      self.named = self.named_now();
      self.own = None;
      let Some(project) = self.desk.project() else {
         self.why = "No project open.".to_string();
         return;
      };

      match field_profile::open(&project, self.desk.game.workspace(), &self.owner) {
         Ok(Some(profile)) => self.own = Some(profile),
         Ok(None) => self.why = "The game names no field profile: the engine's default runs.".to_string(),
         Err(problem) => self.why = problem.message().to_string(),
      }
   }

   /// Follows the project: it may name another profile now.
   pub fn follow(&mut self) {
      if self.named != self.named_now() {
         self.open();
      }
   }

   /// Looks again for a profile that could not be opened.
   pub fn look_again(&mut self) {
      if self.own.is_none() {
         self.open();
      }
   }

   /// The game's own profile.
   pub fn own(&self) -> Option<&DocumentRef> {
      self.own.as_ref()
   }

   /// Whether the game has a profile to edit.
   pub fn is_own(&self) -> bool {
      self.own.is_some()
   }

   /// Whether the game could get a profile of its own.
   pub fn can_be_made(&self) -> bool {
      self.own.is_none() && self.named.is_none() && self.desk.project().is_some()
   }

   /// The profile as text at the top of the tab.
   pub fn header(&self) -> String {
      match &self.own {
         Some(own) => {
            let name = own.path().file_name().unwrap_or_default().display();
            format!("{name}{}", if own.is_dirty() { " *" } else { "" })
         }
         None => format!("{}\nShown: the engine's default (read only).", self.why),
      }
   }

   /// Gives the game its own profile.
   pub fn make_own(&mut self) {
      if let Some(project) = self.desk.project() {
         self.desk.attempt("Own field profile", || {
            project.step("Own field profile", || field_profile::create(&project))
         });
         self.open();
      }
   }

   /// Shows something of the profile: the game's, or the engine's own.
   pub fn read<T>(&self, show: impl FnOnce(&Json) -> T) -> Option<T> {
      match &self.own {
         Some(own) => {
            let data: Ref<'_, Json> = own.data();
            Some(show(&data))
         }
         None => self.engine.as_ref().map(show),
      }
   }

   /// Edits the game's profile as one step. A refusal is told.
   pub fn edit<T>(&mut self, label: &str, change: impl FnOnce(&mut Json) -> Outcome<T>) -> Option<T> {
      let Some(own) = self.own.clone() else {
         self
            .desk
            .say(format!("{label}: give the game its own profile first"));
         return None;
      };
      self.desk.edit(&own, label, change)
   }
}

/// A name the user typed; nothing for none.
pub fn typed(text: &str) -> Option<&str> {
   Some(text.trim()).filter(|name| !name.is_empty())
}
