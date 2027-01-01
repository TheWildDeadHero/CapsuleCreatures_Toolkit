//! The Build page: what to build and start, and the log.

use super::desk::{ALL_TARGETS, BUILD, BUILD_AND_DEBUG, BuildRef, News};
use crate::error::Outcome;
use crate::project::game_build::{Run, Target, targets};
use crate::studio::form::{Element, Input, Kind, MenuItem, Reveal};
use crate::studio::page::Page;

/// What the window calls the Build page.
pub const BUILD_PAGE: &str = "build";

/// The commands of the Build menu and the page; each starts with [`COMMANDS`].
pub(in crate::studio) const COMMANDS: &str = "build.";
pub(in crate::studio) const START: &str = "build.start";
pub(in crate::studio) const DEBUG: &str = "build.debug";
pub(in crate::studio) const STOP: &str = "build.stop";
pub(in crate::studio) const SHOW_LOG: &str = "build.log";
pub(in crate::studio) const DEBUG_PRESET: &str = "build.preset";

/// Before a target's id, or a kind of run, in a command.
pub(in crate::studio) const BUILD_TARGET: &str = "build.target.";
pub(in crate::studio) const DEBUG_TARGET: &str = "build.debug_target.";
pub(in crate::studio) const EMULATOR: &str = "build.emulator.";

/// The page's own elements.
const BUILD_CHOICE: &str = "build_choice";
const DEBUG_CHOICE: &str = "debug_choice";
const PRESET: &str = "debug_preset";
const CLEAR: &str = "clear";
const COPY: &str = "copy";
const FOLLOW: &str = "follow";
const LOG: &str = "log";

/// What opens the page with the log.
const SHOW_LOG_LABEL: &str = "Show build log";

/// The targets that need an emulator.
fn emulated() -> impl Iterator<Item = &'static Target> {
   targets().iter().filter(|target| target.run != Run::Native)
}

fn emulator_label(target: &Target) -> String {
   format!("Choose {} emulator...", target.title)
}

/// What Build can make: the choice and its title.
fn build_choices() -> Vec<(&'static str, &'static str)> {
   let all = (ALL_TARGETS, "All targets");
   targets()
      .iter()
      .map(|target| (target.id, target.title))
      .chain([all])
      .collect()
}

/// The commands of a build.
struct Commands {
   build: MenuItem,
   debug: MenuItem,
   stop: MenuItem,
   /// What Build makes.
   build_choices: Vec<MenuItem>,
   /// What Build and Debug makes and starts.
   debug_choices: Vec<MenuItem>,
}

impl Commands {
   fn of(build: &BuildRef) -> Self {
      let desk = build.borrow();
      let can_build = desk.has_game() && !desk.is_building();
      let entry = |prefix: &str, id: &str, title: &str, is_chosen: bool| {
         MenuItem::new(format!("{prefix}{id}"), title).marked(is_chosen)
      };
      let show_log = || [MenuItem::line(), MenuItem::new(SHOW_LOG, SHOW_LOG_LABEL)];
      let choices = build_choices();
      let title_of = |id: &str| {
         let known = choices.iter().find(|(known, _)| *known == id);
         known.map_or(id.to_string(), |(_, title)| title.to_string())
      };
      let (of_build, of_debug) = (desk.build_choice(), desk.debug_choice());
      let mut makes: Vec<MenuItem> = choices
         .iter()
         .map(|(id, title)| entry(BUILD_TARGET, id, title, *id == of_build))
         .collect();
      makes.push(MenuItem::line());
      makes.push(entry(DEBUG_PRESET, "", "Debug preset", desk.is_debug()));
      makes.extend(show_log());
      let mut starts: Vec<MenuItem> = targets()
         .iter()
         .map(|target| entry(DEBUG_TARGET, target.id, target.title, target.id == of_debug))
         .collect();
      starts.push(MenuItem::line());
      starts.extend(
         emulated()
            .map(|target| MenuItem::new(format!("{EMULATOR}{}", target.run.word()), emulator_label(target))),
      );
      starts.extend(show_log());
      let preset = if desk.is_debug() { "debug" } else { "release" };
      let build_tip = format!(
         "Build the game for {} ({preset} preset; Ctrl+B). The arrow picks what to build.",
         title_of(of_build)
      );
      let debug_tip = format!(
         "Build the debug preset for {} and start it (F5). The arrow picks what to build and start.",
         title_of(of_debug)
      );
      Self {
         build: MenuItem::command(START, BUILD, "Ctrl+B", can_build).with_tip(build_tip),
         debug: MenuItem::command(DEBUG, BUILD_AND_DEBUG, "F5", can_build).with_tip(debug_tip),
         stop: MenuItem::command(STOP, "Stop", "Shift+F5", desk.is_running())
            .with_tip("Stop the build or the game (Shift+F5)"),
         build_choices: makes,
         debug_choices: starts,
      }
   }
}

/// The Build menu.
pub(in crate::studio) fn build_menu(build: &BuildRef) -> MenuItem {
   let commands = Commands::of(build);
   MenuItem::submenu(
      BUILD,
      vec![
         commands.build,
         MenuItem::submenu("Build target", commands.build_choices),
         commands.debug,
         MenuItem::submenu("Build and Debug target", commands.debug_choices),
         commands.stop,
         MenuItem::line(),
         MenuItem::new(SHOW_LOG, SHOW_LOG_LABEL),
      ],
   )
}

/// The build's part of the tool bar: each entry's own choices are beside it.
pub(in crate::studio) fn build_tools(build: &BuildRef) -> Vec<MenuItem> {
   let commands = Commands::of(build);
   vec![
      commands.build.with_items(commands.build_choices),
      commands.debug.with_items(commands.debug_choices),
      commands.stop,
   ]
}

/// The Build page.
pub struct BuildPage {
   build: BuildRef,
   /// Whether the log's end stays in view.
   follows: bool,
   changes: u64,
}

impl BuildPage {
   /// The page of a build.
   pub fn new(build: &BuildRef) -> Self {
      Self {
         build: build.clone(),
         follows: true,
         changes: 0,
      }
   }

   fn controls(&self) -> Vec<Element> {
      let desk = self.build.borrow();
      let can_build = desk.has_game() && !desk.is_building();
      let build = vec![
         Element::button(START, BUILD, "Build the game (Ctrl+B)").when(can_build),
         Element::choice(BUILD_CHOICE, "for", desk.build_choice(), build_choices()),
         Element::check(PRESET, "Debug preset", desk.is_debug())
            .with_tip("Build the debug preset (gba-debug, ...) instead of the release preset"),
      ];
      let titles = targets().iter().map(|target| (target.id, target.title));
      let mut debug = vec![
         Element::button(
            DEBUG,
            BUILD_AND_DEBUG,
            "Build the debug preset and start the game (F5)",
         )
         .when(can_build),
         Element::choice(DEBUG_CHOICE, "for", desk.debug_choice(), titles),
      ];
      debug.extend(emulated().map(|target| {
         let used = desk.emulator(target.run);
         let used = used.as_deref().unwrap_or("the first one found on this computer");
         Element::button(
            format!("{EMULATOR}{}", target.run.word()),
            emulator_label(target),
            format!("Emulator in use: {used}"),
         )
      }));
      let log = vec![
         Element::text("state", desk.state()).growing(),
         Element::button(STOP, "Stop", "Stop the build or the game (Shift+F5)").when(desk.is_running()),
         Element::button(COPY, "Copy log", "Copy every line of the log").when(!desk.log().is_empty()),
         Element::button(CLEAR, "Clear", "").when(!desk.log().is_empty()),
         Element::check(FOLLOW, "Follow the end", self.follows),
      ];
      let row = |id: &str, children| Element::group(Kind::Row, id, children);
      vec![
         row("build_row", build),
         row("debug_row", debug),
         row("log_row", log),
      ]
   }
}

impl Page for BuildPage {
   fn id(&self) -> &str {
      BUILD_PAGE
   }

   fn title(&self) -> &str {
      BUILD
   }

   fn revision(&self) -> u64 {
      self.changes + self.build.borrow().revision()
   }

   fn form(&self) -> Element {
      let mut children = self.controls();
      let desk = self.build.borrow();
      let hidden = desk.log().hidden();

      if hidden > 0 {
         let note = format!("{hidden} earlier lines are not shown; Copy log has them");
         children.push(Element::note("hidden", note));
      }

      let rows = desk.log().rows();
      let last = rows.len();
      let mut log = Element::rows(LOG, "", rows).growing();

      if self.follows && last > 0 {
         log.reveal = Reveal {
            line: last,
            column: 0,
            request: desk.revision(),
         };
      }

      children.push(log);
      Element::group(Kind::Column, "build", children).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      let mut desk = self.build.borrow_mut();

      match (id, &input) {
         (BUILD_CHOICE, Input::Value(choice)) => desk.choose_build(choice),
         (DEBUG_CHOICE, Input::Value(choice)) => desk.choose_debug(choice),
         (PRESET, _) => desk.set_debug(input.flag()),
         (CLEAR, _) => desk.clear_log(),
         (COPY, _) => {
            let lines: Vec<&str> = desk.log().lines().collect();
            let text = lines.join("\n");
            desk.tell(News::Copy(text));
            desk.tell(News::Status("The build log is copied".to_string()));
         }
         (FOLLOW, _) => self.follows = input.flag(),
         (_, Input::Press) => desk.tell(News::Command(id.to_string())),
         _ => return,
      }

      self.changes += 1;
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
