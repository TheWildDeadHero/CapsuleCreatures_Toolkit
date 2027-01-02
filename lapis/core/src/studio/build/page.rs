//! The Build page: what to build and start, and the log.

use super::desk::{ALL_TARGETS, BUILD, BuildDesk, BuildRef, News};
use super::kind::{BUILD_AND_TEST, BUILD_TYPES};
use crate::error::Outcome;
use crate::project::game_build::{Target, targets};
use crate::studio::form::{Element, Input, Kind, MenuItem, Reveal};
use crate::studio::page::Page;

/// What the window calls the Build page.
pub const BUILD_PAGE: &str = "build";

/// The commands of the Build menu and the page; each starts with [`COMMANDS`].
pub(in crate::studio) const COMMANDS: &str = "build.";
pub(in crate::studio) const START: &str = "build.start";
pub(in crate::studio) const TEST: &str = "build.test";
pub(in crate::studio) const STOP: &str = "build.stop";
pub(in crate::studio) const SHOW_LOG: &str = "build.log";

/// Before the id of a build type or a target in a command.
pub(in crate::studio) const BUILD_TYPE: &str = "build.type.";
pub(in crate::studio) const BUILD_TARGET: &str = "build.target.";
pub(in crate::studio) const EMULATOR: &str = "build.emulator.";

/// The page's own elements.
const TYPE_CHOICE: &str = "type_choice";
const TARGET_CHOICE: &str = "target_choice";
const CLEAR: &str = "clear";
const COPY: &str = "copy";
const FOLLOW: &str = "follow";
const LOG: &str = "log";

/// What opens the page with the log.
const SHOW_LOG_LABEL: &str = "Show build log";

/// The button that starts the chosen build, and what the lists are called.
const START_LABEL: &str = "Start";
const TYPE_LABEL: &str = "Build type";
const TARGET_LABEL: &str = "Target";

/// The targets that need an emulator.
fn emulated() -> impl Iterator<Item = &'static Target> {
   targets().iter().filter(|target| !target.is_native)
}

fn emulator_label(target: &Target) -> String {
   format!("Choose {} emulator...", target.title)
}

/// What the chosen build type can be made for: the choice and its title.
fn target_choices(desk: &BuildDesk) -> Vec<(&'static str, &'static str)> {
   let all = desk
      .build_type()
      .takes_all_targets
      .then_some((ALL_TARGETS, "All targets"));
   targets()
      .iter()
      .map(|target| (target.id, target.title.as_str()))
      .chain(all)
      .collect()
}

/// What a click on Start does.
fn start_tip(desk: &BuildDesk) -> String {
   let choice = desk.target_choice();
   let known = target_choices(desk).into_iter().find(|(id, _)| *id == choice);
   let target = known.map_or(choice, |(_, title)| title);
   format!("{} for {target} (Ctrl+B)", desk.build_type().tip)
}

/// The commands of a build.
struct Commands {
   start: MenuItem,
   test: MenuItem,
   stop: MenuItem,
   types: Vec<MenuItem>,
   targets: Vec<MenuItem>,
   emulators: Vec<MenuItem>,
}

impl Commands {
   fn of(build: &BuildRef) -> Self {
      let desk = build.borrow();
      let can_build = desk.has_game() && !desk.is_building();
      let types = BUILD_TYPES.iter().map(|known| {
         MenuItem::new(format!("{BUILD_TYPE}{}", known.id), known.title)
            .with_tip(known.tip)
            .marked(known == desk.build_type())
      });
      let targets = target_choices(&desk).into_iter().map(|(id, title)| {
         MenuItem::new(format!("{BUILD_TARGET}{id}"), title).marked(id == desk.target_choice())
      });
      let emulators =
         emulated().map(|target| MenuItem::new(format!("{EMULATOR}{}", target.id), emulator_label(target)));
      Self {
         start: MenuItem::command(START, START_LABEL, "Ctrl+B", can_build).with_tip(start_tip(&desk)),
         test: MenuItem::command(TEST, BUILD_AND_TEST.title, "F5", can_build).with_tip(BUILD_AND_TEST.tip),
         stop: MenuItem::command(STOP, "Stop", "Shift+F5", desk.is_running())
            .with_tip("Stop the build or the game (Shift+F5)"),
         types: types.collect(),
         targets: targets.collect(),
         emulators: emulators.collect(),
      }
   }
}

/// The Build menu.
pub(in crate::studio) fn build_menu(build: &BuildRef) -> MenuItem {
   let commands = Commands::of(build);
   MenuItem::submenu(
      BUILD,
      vec![
         commands.start,
         commands.test,
         commands.stop,
         MenuItem::line(),
         MenuItem::submenu(TYPE_LABEL, commands.types),
         MenuItem::submenu(TARGET_LABEL, commands.targets),
         MenuItem::submenu("Emulators", commands.emulators),
         MenuItem::line(),
         MenuItem::new(SHOW_LOG, SHOW_LOG_LABEL),
      ],
   )
}

/// The build's part of the tool bar: an entry with others inside is a list of which one is chosen, the rest are buttons.
pub(in crate::studio) fn build_tools(build: &BuildRef) -> Vec<MenuItem> {
   let commands = Commands::of(build);
   vec![
      MenuItem::new(TYPE_CHOICE, TYPE_LABEL).with_items(commands.types),
      MenuItem::new(TARGET_CHOICE, TARGET_LABEL).with_items(commands.targets),
      commands.start,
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
      let types = BUILD_TYPES.iter().map(|known| (known.id, known.title));
      let build = vec![
         Element::choice(TYPE_CHOICE, TYPE_LABEL, desk.build_type().id, types)
            .with_tip(desk.build_type().tip),
         Element::choice(
            TARGET_CHOICE,
            TARGET_LABEL,
            desk.target_choice(),
            target_choices(&desk),
         ),
         Element::button(START, START_LABEL, start_tip(&desk)).when(can_build),
      ];
      let emulators = emulated().map(|target| {
         let used = desk.emulator(target.id);
         let used = used.as_deref().unwrap_or("the first one found on this computer");
         Element::button(
            format!("{EMULATOR}{}", target.id),
            emulator_label(target),
            format!("Emulator in use: {used}"),
         )
      });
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
         row("emulator_row", emulators.collect()),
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
         (TYPE_CHOICE, Input::Value(choice)) => desk.choose_type(choice),
         (TARGET_CHOICE, Input::Value(choice)) => desk.choose_target(choice),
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
