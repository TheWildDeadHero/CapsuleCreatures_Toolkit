//! Files that another program changed while they are open here.

use std::time::Instant;

use super::{CHANGED, StudioWindow};
use crate::documents::{DocumentRef, Stamp};
use crate::studio::page::{Answer, Ask};
use crate::studio::{Element, Kind};

impl StudioWindow {
   pub(super) fn changed_files(&self) -> Vec<(DocumentRef, Stamp)> {
      let game = self.game.as_ref();
      game
         .map(|game| game.workspace().changed_outside())
         .unwrap_or_default()
   }

   /// Looks whether another program changed an open file, and asks what to do then. Call it when the window comes to
   /// the front; it also happens by itself while the user works.
   pub fn look_at_files(&mut self) {
      self.looked = Some(Instant::now());
      let mut changed = self.changed_files();
      let is_left = |document: &DocumentRef, stamp: &Stamp| {
         let left = self.left_files.iter();
         left
            .into_iter()
            .any(|(path, known)| path == document.path() && known == stamp)
      };
      changed.retain(|(document, stamp)| !is_left(document, stamp));

      if !changed.is_empty() && self.ask.is_none() {
         self.ask_about(&changed);
      }
   }

   pub(super) fn ask_about(&mut self, changed: &[(DocumentRef, Stamp)]) {
      let mut names: Vec<String> = Vec::new();

      for (document, stamp) in changed {
         let name = document.path().file_name().unwrap_or_default();
         let unsaved = if document.is_dirty() {
            " (unsaved changes here)"
         } else {
            ""
         };
         names.push(format!("{}{unsaved}", name.to_string_lossy()));
         self.left_files.push((document.path().to_path_buf(), *stamp));
      }

      let text = format!(
         "Another program changed {} since it was read here.\n\nLoad it again, or keep what is here: then the next \
          save writes over the other program's changes. Undo brings back what was here before loading.",
         names.join(", ")
      );
      let shown = Element::new(Kind::Text, "text", text);
      self.ask = Some(Ask::form(CHANGED, "Changed files", "Load again", vec![shown]).or("Keep mine"));
   }

   pub(super) fn settle_changed(&mut self, answer: &Answer) {
      let left = self.left_files.clone();
      let mut changed = self.changed_files();
      changed.retain(|(document, _)| left.iter().any(|(path, _)| path == document.path()));

      if *answer == Answer::Cancel {
         return;
      }

      self.left_files.clear();
      let mut problems = Vec::new();

      for (document, stamp) in changed {
         if *answer == Answer::Other {
            document.keep_mine();
         } else if let Err(problem) = document.load_again() {
            problems.push(problem.to_string());
            self.left_files.push((document.path().to_path_buf(), stamp));
         }
      }

      if let Some(page) = self.page_mut() {
         page.shown();
      }

      self.status = match (problems.is_empty(), answer) {
         (false, _) => format!("Not loaded: {}", problems.join("; ")),
         (_, Answer::Other) => "Kept: the next save writes over the other program's changes".to_string(),
         _ => "Loaded again".to_string(),
      };
   }
}
