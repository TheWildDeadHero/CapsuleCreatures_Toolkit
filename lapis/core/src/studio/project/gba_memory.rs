//! The GBA memory tab: what a build folder says of memory, and how much each of its programs uses.

use std::fs;
use std::path::Path;

use super::build_folder::{BuildFolder, name_of};
use super::desk::{Desk, Panel, buttons, row};
use crate::error::Outcome;
use crate::gba_memory::{self, ARENA, CHECKS, MAX_RESERVE, MemoryReport, MemorySettings, RESERVE};
use crate::project;
use crate::project::build_settings::{self, Setting};
use crate::studio::GameRef;
use crate::studio::form::{CellForm, Element, Input, Kind, Row, Tone};
use crate::studio::page::{Answer, Ask, AskKind};

/// The game's own setting of the screen arena.
const ARENA_SETTING: &str = "screen_arena_bytes";

/// The report's columns.
const COLUMNS: [&str; 7] = [
   "Program",
   "EWRAM used",
   "EWRAM free",
   "IWRAM code + data",
   "Stack",
   "Reserve",
   "Fits",
];

/// The unit of the numbers.
const BYTES: &str = " B";

/// The question for a build's output.
const OPEN_LOG: &str = "open_log";

/// The GBA memory tab.
pub struct GbaMemoryPanel {
   desk: Desk,
   folder: BuildFolder,
   /// What the folder says, or why it cannot be read; nothing without a folder.
   settings: Option<Outcome<MemorySettings>>,
   reports: Vec<MemoryReport>,
   /// Failures and programs that were not read.
   notes: Vec<String>,
   chosen: usize,
}

impl GbaMemoryPanel {
   /// The tab for a game.
   pub fn new(game: &GameRef) -> Self {
      let mut panel = Self {
         desk: Desk::new(game),
         folder: BuildFolder::default(),
         settings: None,
         reports: Vec::new(),
         notes: Vec::new(),
         chosen: 0,
      };
      panel.folder.look(&panel.desk);
      panel.read_settings();
      panel
   }

   fn read_settings(&mut self) {
      let folder = self.folder.path(&self.desk);
      self.settings = folder.map(|folder| gba_memory::settings(&folder));
   }

   fn known_settings(&self) -> Option<&MemorySettings> {
      self.settings.as_ref()?.as_ref().ok()
   }

   /// The bytes of the screen arena the game asks for.
   fn game_arena(&self) -> Option<i64> {
      let project = self.desk.project()?;
      let rows = project::setting_rows(&project.data()).ok()?;
      let arena = rows.iter().find(|row| row.setting.key == ARENA_SETTING)?;
      Some(arena.value)
   }

   fn arena_limits() -> (i64, i64, i64) {
      let limits = |setting: &Setting| (setting.lowest, setting.highest, setting.multiple);
      build_settings::setting(ARENA_SETTING).map_or((0, 0, 1), limits)
   }

   fn show(&mut self, reports: Vec<MemoryReport>, notes: Vec<String>) {
      self.reports = reports;
      self.notes = notes;
      self.chosen = 0;
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   fn settings_form(&self) -> Element {
      let known = self.known_settings();
      let is_known = known.is_some();
      let arena = known.and_then(|settings| settings.arena);
      let (lowest, highest, _) = Self::arena_limits();
      let reserve = known.map_or(0, |settings| settings.reserve);
      let game_arena = self.game_arena();
      let mut lines = vec![match game_arena {
         Some(bytes) => {
            format!("This game's screen arena: {bytes} B ({ARENA_SETTING}, the Build settings tab).")
         }
         None => "Open a project to see its screen arena setting.".to_string(),
      }];

      if let Some(bytes) = arena {
         lines.push(format!("The folder's {ARENA} = {bytes} B overrides it."));
      }

      if known.is_some_and(|settings| !settings.is_gba) {
         lines.push(
            "This folder does not configure a GBA build: the settings apply to GBA links only.".to_string(),
         );
      }

      let mut elements = vec![
         Element::check(
            "checks",
            format!("Fail the link when the program does not fit ({CHECKS})"),
            known.is_some_and(|settings| settings.checks),
         )
         .with_tip("Off only to measure a program that does not fit; never for a ROM that runs")
         .when(is_known),
         Element::number(
            "reserve",
            format!("Stack reserve ({RESERVE})"),
            reserve,
            0,
            MAX_RESERVE,
         )
         .in_unit(BYTES)
         .when(is_known),
         row(
            "arena_row",
            vec![
               Element::check(
                  "override",
                  "Override every game's screen arena in this folder",
                  arena.is_some(),
               )
               .when(is_known),
               Element::number(
                  "arena",
                  "",
                  arena.or(game_arena).unwrap_or(lowest),
                  lowest,
                  highest,
               )
               .in_unit(BYTES)
               .when(arena.is_some()),
            ],
         ),
         Element::note("game_arena", lines.join(" ")),
      ];

      if let Some(Err(problem)) = &self.settings {
         elements.push(Element::problem("folder_problem", problem.message()));
      }

      Element::section(
         "settings",
         "Link settings (CMake cache of the build folder; read at the next build)",
         true,
         elements,
      )
   }

   fn report_row(place: usize, report: &MemoryReport) -> Row {
      let fits = report.fits();
      let cells = [
         report.name.clone(),
         format!("{} of {}", report.ewram_used, report.ewram_bytes),
         report.ewram_free().to_string(),
         format!("{} of {}", report.iwram_used, report.iwram_bytes),
         report.stack.to_string(),
         report.reserve.to_string(),
         if fits { "yes" } else { "NO" }.to_string(),
      ];
      let tone = if fits { Tone::Good } else { Tone::Problem };
      Row::new(place.to_string(), cells).toned(tone)
   }

   /// What does not fit in the chosen program, the arena's share of it, and what was not read.
   fn note_lines(&self) -> Vec<String> {
      let Some(report) = self.reports.get(self.chosen) else {
         return self.notes.clone();
      };
      let mut lines = report.problems();
      lines.extend(self.notes.iter().cloned());
      let arena = self.known_settings().and_then(|settings| settings.arena);
      let arena = arena.or_else(|| self.game_arena()).filter(|bytes| *bytes != 0);
      let share = arena.and_then(|bytes| report.arena_share(bytes).ok());
      lines.extend(share);
      lines
   }

   // -- what the user does -------------------------------------------------------------------------------------------

   fn set(&mut self, name: &str, value: &str) {
      let Some(folder) = self.folder.path(&self.desk) else {
         return;
      };

      match gba_memory::set(&folder, name, value) {
         Ok(()) => {
            let shown = if value.is_empty() { "(default)" } else { value };
            let folder = name_of(&folder);
            self
               .desk
               .say(format!("{name} = {shown} in {folder} (read at the next build)"));
         }
         Err(problem) => self.desk.say(problem.message()),
      }

      self.read_settings();
   }

   /// The arena's bytes after the user changed them: the arrows beside them step by one word.
   fn set_arena(&mut self, bytes: i64) {
      let Some(old) = self.known_settings().and_then(|settings| settings.arena) else {
         return;
      };
      let (lowest, highest, multiple) = Self::arena_limits();
      let wanted = match bytes - old {
         0 => return,
         step @ (1 | -1) => (old + step * multiple).clamp(lowest, highest),
         _ => bytes,
      };
      self.set(ARENA, &wanted.to_string());
   }

   fn read_programs(&mut self) {
      let Some(folder) = self.folder.path(&self.desk) else {
         return;
      };

      match gba_memory::folder_reports(&folder) {
         Ok((reports, problems)) => {
            let notes = if reports.is_empty() && problems.is_empty() {
               vec![format!(
                  "not read: no linked GBA program (*.elf) in {}",
                  folder.display()
               )]
            } else {
               let problems = problems.iter();
               problems.map(|problem| format!("not read: {problem}")).collect()
            };
            self.show(reports, notes);
         }
         Err(problem) => self.show(Vec::new(), vec![problem.message().to_string()]),
      }
   }

   fn open_log(&mut self, path: &Path) {
      let bytes = match fs::read(path) {
         Ok(bytes) => bytes,
         Err(problem) => {
            self.desk.say(crate::error::system_message(&problem, path));
            return;
         }
      };
      let (reports, failures) = gba_memory::read_log(&String::from_utf8_lossy(&bytes));
      let notes = if reports.is_empty() && failures.is_empty() {
         vec![format!("{} has no GBA memory report lines", name_of(path))]
      } else {
         let failures = failures.iter();
         failures
            .map(|failure| format!("link failed: {failure}"))
            .collect()
      };
      self.show(reports, notes);
   }

   fn folder_changed(&mut self) {
      self.show(Vec::new(), Vec::new());
      self.read_settings();
   }
}

impl Panel for GbaMemoryPanel {
   fn id(&self) -> &'static str {
      "gba_memory"
   }

   fn title(&self) -> &'static str {
      "GBA memory"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      let rows = self.reports.iter().enumerate();
      let rows = rows
         .map(|(place, report)| Self::report_row(place, report))
         .collect();
      let columns = COLUMNS.map(|title| (title, CellForm::Text));
      let tip = "A configured build folder (its CMakeCache.txt); GBA folders are listed first";
      Element::group(
         Kind::Column,
         "gba_memory",
         vec![
            self.folder.form(&self.desk, tip, Vec::new()),
            self.settings_form(),
            Element::heading(
               "report_title",
               "Memory report (as the engine prints it after each GBA link)",
            ),
            buttons(
               "report_buttons",
               [
                  (
                     "read",
                     "Read the folder's programs",
                     "Each linked GBA program of the folder, read with nm (no build needed)",
                  ),
                  (
                     OPEN_LOG,
                     "Open build log...",
                     "A saved build's output: its report lines and any link failure",
                  ),
               ],
            ),
            Element::table("report", self.chosen.to_string(), columns, rows).growing(),
            Element::text("notes", self.note_lines().join("\n")),
         ],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      let on = input.flag();

      match id {
         "checks" => self.set(CHECKS, if on { "ON" } else { "OFF" }),
         "reserve" => {
            let old = self.known_settings().map(|settings| settings.reserve);

            if let Some(bytes) = input.number().filter(|bytes| Some(*bytes) != old) {
               self.set(RESERVE, &bytes.to_string());
            }
         }
         "override" if on => {
            let bytes = self.game_arena().unwrap_or(Self::arena_limits().0);
            self.set(ARENA, &bytes.to_string());
         }
         "override" => self.set(ARENA, ""),
         "arena" => input.number().into_iter().for_each(|bytes| self.set_arena(bytes)),
         "read" => self.read_programs(),
         OPEN_LOG => self.desk.ask(Ask::path(
            OPEN_LOG,
            AskKind::OpenFile,
            "Build log",
            &["*.log", "*.txt", "*"],
         )),
         "report" => {
            self.chosen = input
               .number()
               .and_then(|row| usize::try_from(row).ok())
               .unwrap_or(0);
         }
         _ => {
            if self.folder.input(&mut self.desk, id, &input) {
               self.folder_changed();
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if BuildFolder::answer(&mut self.desk, id, answer) {
         self.folder_changed();
      } else if let Some(path) = answer.value("path").filter(|_| id == OPEN_LOG) {
         self.open_log(Path::new(path));
      }
   }

   fn shown(&mut self) {
      self.folder.look(&self.desk);
      self.read_settings();
   }
}
