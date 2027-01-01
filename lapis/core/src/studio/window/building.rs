//! The Build menu: what it runs, and what the build that runs has to tell.

use std::path::Path;

use super::StudioWindow;
use crate::project::game_build::{Run, command_of, targets};
use crate::studio::build::{
   BUILD_PAGE, BUILD_TARGET, DEBUG, DEBUG_PRESET, DEBUG_TARGET, EMULATOR, News, SHOW_LOG, START, STOP,
};
use crate::studio::form::{Element, Kind};
use crate::studio::page::{Answer, Ask, AskKind};

/// Before a kind of run in the question for its emulator, and in the one for its program.
const WHICH_EMULATOR: &str = "build.which.";
const EMULATOR_PROGRAM: &str = "build.program.";

/// The title of both questions.
const CHOOSE_TITLE: &str = "Choose emulator";

/// The names emulators' programs have.
const PROGRAMS: [&str; 7] = [
   "*.exe", "*.EXE", "mgba*", "mGBA*", "flycast*", "redream*", "lxdream*",
];

/// The kind of run with a word.
fn run_of(word: &str) -> Option<Run> {
   let runs = targets().iter().map(|target| target.run);
   runs.into_iter().find(|run| run.word() == word)
}

impl StudioWindow {
   /// Runs an entry of the Build menu.
   pub(super) fn build_command(&mut self, id: &str) {
      self.changes += 1;

      match id {
         START => self.start_build(false),
         DEBUG => self.start_build(true),
         STOP => self.build.borrow_mut().stop(),
         SHOW_LOG => {
            self.show_named(BUILD_PAGE);
         }
         DEBUG_PRESET => {
            let mut build = self.build.borrow_mut();
            let is_debug = build.is_debug();
            build.set_debug(!is_debug);
         }
         _ => {
            if let Some(target) = id.strip_prefix(BUILD_TARGET) {
               self.build.borrow_mut().choose_build(target);
            } else if let Some(target) = id.strip_prefix(DEBUG_TARGET) {
               self.build.borrow_mut().choose_debug(target);
            } else if let Some(run) = id.strip_prefix(EMULATOR).and_then(run_of) {
               self.ask_emulator(run);
            }
         }
      }

      self.follow_build();
   }

   /// Saves everything and starts a build, then the game when it should.
   fn start_build(&mut self, starts: bool) {
      if self.build.borrow().is_building() {
         return;
      }

      if !self.save() {
         // A question about files another program changed says more.
         if self.ask.is_none() {
            let title = if starts { "Build and Debug" } else { "Build" };
            self.warn(title, "A page could not be saved, so nothing was built.");
         }

         return;
      }

      self.build.borrow_mut().start(starts);
   }

   fn ask_emulator(&mut self, run: Run) {
      let chosen = self.build.borrow().emulator(run);
      let used = chosen
         .as_deref()
         .unwrap_or("the first one found on this computer");
      let text = Element::new(Kind::Text, "text", format!("Emulator in use: {used}"));
      let id = format!("{WHICH_EMULATOR}{}", run.word());
      self.ask = Some(Ask::form(&id, CHOOSE_TITLE, "Choose program...", vec![text]).or("Look for one"));
   }

   /// Takes an answer about the build. Tells whether it was one.
   pub(super) fn answer_build(&mut self, id: &str, answer: &Answer) -> bool {
      if let Some(run) = id.strip_prefix(WHICH_EMULATOR).and_then(run_of) {
         match answer {
            Answer::Accept(_) => {
               let chosen = self.build.borrow().emulator(run).unwrap_or_default();
               let folder = Path::new(&chosen).parent().unwrap_or(Path::new(""));
               let id = format!("{EMULATOR_PROGRAM}{}", run.word());
               let ask = Ask::path(&id, AskKind::OpenFile, CHOOSE_TITLE, &PROGRAMS);
               self.ask = Some(ask.starting(folder.to_string_lossy()));
            }
            Answer::Other => self.build.borrow_mut().set_emulator(run, ""),
            Answer::Cancel => {}
         }
      } else if let Some(run) = id.strip_prefix(EMULATOR_PROGRAM).and_then(run_of) {
         if let Some(program) = answer.name("path") {
            self.build.borrow_mut().set_emulator(run, program);
            self.status = format!("{CHOOSE_TITLE}: {}", command_of(program).join(" "));
         }
      } else {
         return false;
      }

      self.changes += 1;
      true
   }

   /// Tells and does what the build asks for.
   pub(super) fn follow_build(&mut self) {
      let news = self.build.borrow_mut().take_news();

      for news in news {
         self.changes += 1;

         match news {
            News::Status(line) => self.status = line,
            News::Problem(title, problem) => self.ask = Some(Ask::tell(&title, &problem)),
            News::ShowLog => {
               self.show_named(BUILD_PAGE);
            }
            News::Command(id) => self.command(&id),
            News::Copy(text) => self.copied = Some(text),
         }
      }
   }
}
