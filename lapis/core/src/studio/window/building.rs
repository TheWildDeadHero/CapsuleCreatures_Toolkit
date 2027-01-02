//! The Build menu: what it runs, and what the build that runs has to tell.

use std::path::Path;

use super::StudioWindow;
use crate::project::game_build::{command_of, targets};
use crate::studio::build::{
   BUILD_AND_TEST, BUILD_PAGE, BUILD_TARGET, BUILD_TYPE, EMULATOR, News, SHOW_LOG, START, STOP, TEST,
};
use crate::studio::form::{Element, Kind};
use crate::studio::page::{Answer, Ask, AskKind};

/// Before a target's id in the question for its emulator, and in the one for its program.
const WHICH_EMULATOR: &str = "build.which.";
const EMULATOR_PROGRAM: &str = "build.program.";

/// The title of both questions.
const CHOOSE_TITLE: &str = "Choose emulator";

/// The names every program of Windows has.
const WINDOWS_PROGRAMS: [&str; 2] = ["*.exe", "*.EXE"];

/// The names the programs of every target's emulators have.
fn emulator_programs() -> Vec<String> {
   let named = targets()
      .iter()
      .flat_map(|target| target.package.emulator_programs());
   let windows = WINDOWS_PROGRAMS.iter().map(ToString::to_string);
   windows.chain(named.map(|name| format!("{name}*"))).collect()
}

/// The word of a target that emulators start.
fn emulated(id: &str) -> Option<&'static str> {
   let mut emulated = targets().iter().filter(|target| !target.is_native);
   emulated.find(|target| target.id == id).map(|target| target.id)
}

impl StudioWindow {
   /// Runs an entry of the Build menu.
   pub(super) fn build_command(&mut self, id: &str) {
      self.changes += 1;

      match id {
         START => self.start_build(),
         TEST => {
            // While a build runs there is nothing to start, so its choice stays too.
            if !self.build.borrow().is_building() {
               self.build.borrow_mut().choose_type(BUILD_AND_TEST.id);
               self.start_build();
            }
         }
         STOP => self.build.borrow_mut().stop(),
         SHOW_LOG => {
            self.show_named(BUILD_PAGE);
         }
         _ => {
            if let Some(kind) = id.strip_prefix(BUILD_TYPE) {
               self.build.borrow_mut().choose_type(kind);
            } else if let Some(target) = id.strip_prefix(BUILD_TARGET) {
               self.build.borrow_mut().choose_target(target);
            } else if let Some(target) = id.strip_prefix(EMULATOR).and_then(emulated) {
               self.ask_emulator(target);
            }
         }
      }

      self.follow_build();
   }

   /// Saves everything and starts a build, then the game when it should.
   fn start_build(&mut self) {
      if self.build.borrow().is_building() {
         return;
      }

      if !self.save() {
         // A question about files another program changed says more.
         if self.ask.is_none() {
            let title = self.build.borrow().build_type().title;
            self.warn(title, "A page could not be saved, so nothing was built.");
         }

         return;
      }

      self.build.borrow_mut().start();
   }

   fn ask_emulator(&mut self, target: &str) {
      let chosen = self.build.borrow().emulator(target);
      let used = chosen
         .as_deref()
         .unwrap_or("the first one found on this computer");
      let text = Element::new(Kind::Text, "text", format!("Emulator in use: {used}"));
      let id = format!("{WHICH_EMULATOR}{}", target);
      self.ask = Some(Ask::form(&id, CHOOSE_TITLE, "Choose program...", vec![text]).or("Look for one"));
   }

   /// Takes an answer about the build. Tells whether it was one.
   pub(super) fn answer_build(&mut self, id: &str, answer: &Answer) -> bool {
      if let Some(target) = id.strip_prefix(WHICH_EMULATOR).and_then(emulated) {
         match answer {
            Answer::Accept(_) => {
               let chosen = self.build.borrow().emulator(target).unwrap_or_default();
               let folder = Path::new(&chosen).parent().unwrap_or(Path::new(""));
               let id = format!("{EMULATOR_PROGRAM}{}", target);
               let programs = emulator_programs();
               let programs: Vec<&str> = programs.iter().map(String::as_str).collect();
               let ask = Ask::path(&id, AskKind::OpenFile, CHOOSE_TITLE, &programs);
               self.ask = Some(ask.starting(folder.to_string_lossy()));
            }
            Answer::Other => self.build.borrow_mut().set_emulator(target, ""),
            Answer::Cancel => {}
         }
      } else if let Some(target) = id.strip_prefix(EMULATOR_PROGRAM).and_then(emulated) {
         if let Some(program) = answer.name("path") {
            self.build.borrow_mut().set_emulator(target, program);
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
