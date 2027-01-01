//! Recording what makes the window wait, and the calls of the pages it times.

use std::time::Instant;

use super::StudioWindow;
use crate::studio::canvas::Canvas;
use crate::studio::form::{Element, Input, MenuItem};
use crate::studio::page::{Ask, Page};
use crate::studio::recorder::{RECORD, Recorder};

const REPORT_TITLE: &str = "Performance report";

/// What an input is called in the report.
fn kind_of(input: &Input) -> &'static str {
   match input {
      Input::Press => "press",
      Input::Value(_) => "value",
      Input::EditCell(..) => "cell",
      Input::CheckRow(..) => "check",
      Input::OpenRow(..) => "open",
      _ => "row",
   }
}

impl StudioWindow {
   /// The recorder of what makes the window wait, which the application tells about what the user does.
   pub fn recorder(&self) -> &Recorder {
      &self.recorder
   }

   /// The entries of the Help menu that are the Studio's own.
   pub fn help(&self) -> Vec<MenuItem> {
      let entry = MenuItem::command(RECORD, "Record performance", "", true)
         .marked(self.recorder.is_recording())
         .with_tip("Records where the Studio spends its time; uncheck to save the report");
      vec![entry]
   }

   /// Notes how long a call to the page in front took.
   pub(super) fn noted(&self, call: &str, started: Option<Instant>) {
      let page = self.page().map_or("start", Page::id);
      self.recorder.ended(|| format!("{page}: {call}"), started);
   }

   /// Gives the page in front what the user did to an element.
   pub fn input(&mut self, id: &str, input: Input) {
      let started = self.recorder.starting();
      let kind = kind_of(&input);
      self
         .page_mut()
         .into_iter()
         .for_each(|page| page.input(id, input.clone()));
      self.noted(&format!("{kind} {id}"), started);
   }

   /// What the page in front shows.
   pub fn form(&self) -> Option<Element> {
      let started = self.recorder.starting();
      let form = self.page().map(Page::form);
      self.noted("form", started);
      form
   }

   /// Uses a canvas of the page in front.
   pub fn canvas<T>(&mut self, id: &str, action: impl FnOnce(&mut dyn Canvas) -> T) -> Option<T> {
      let started = self.recorder.starting();
      let result = self.page_mut()?.canvas(id).map(action);
      self.noted(&format!("canvas {id}"), started);
      result
   }

   /// Starts recording, or stops it and writes the report.
   pub(super) fn record(&mut self) {
      self.changes += 1;

      if !self.recorder.is_recording() {
         self.recorder.start();
         self.status =
            "Recording performance: use the Studio, then uncheck Help > Record performance".to_string();
         return;
      }

      match self.recorder.stop(&self.about_pages()) {
         Ok(file) => {
            self.status = format!("{REPORT_TITLE} saved: {}", file.display());
            self.ask = Some(Ask::tell(REPORT_TITLE, &format!("Saved to\n{}", file.display())));
         }
         Err(problem) => self.warn(REPORT_TITLE, problem.message()),
      }
   }

   /// What the report tells about the open game and its pages.
   fn about_pages(&self) -> Vec<String> {
      let front = self.page().map_or("none", Page::id);
      let game = self.game.as_ref();
      let file = game.map_or("none".to_string(), |game| game.file().display().to_string());
      let mut lines = vec![format!("page in front {front}; game {file}")];

      if let Some(world) = game.and_then(|game| game.world()) {
         lines.push(format!(
            "world {}: {} maps, {} tilesets",
            world.file().path().display(),
            world.map_names().len(),
            world.tileset_names().len()
         ));
      }

      let pages: Vec<&str> = self.pages.iter().map(|page| page.id()).collect();
      lines.push(format!("pages {}", pages.join(", ")));
      lines
   }
}
