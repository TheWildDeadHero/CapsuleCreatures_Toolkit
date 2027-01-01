//! The Anim scripts tab: the scripts of an animation bank run frame by frame, with every command on a timeline.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::desk::{Desk, Panel, buttons, picture};
use super::picture_view::Hit;
use super::playback::FrameBar;
use super::script_timeline::{TIMELINE, Timeline};
use super::session::AssetSession;
use crate::animation::bank::{Bank, Command};
use crate::animation::bank_format::MAX_ARGS;
use crate::animation::script_player::{
   DEFAULT_LIFETIME, DEFAULT_MAX_FRAMES, Lifetime, RunSettings, ScriptRun, lane_of, load_bank, run_script,
   sandbox_bank, sandbox_lifetimes,
};
use crate::error::Outcome;
use crate::json::repr_text;
use crate::python_text::{stripped, whole_number};
use crate::refuse;
use crate::studio::canvas::Paint;
use crate::studio::form::{CellForm, Element, Input, Kind, Reveal, Row};
use crate::studio::page::{Answer, Ask, AskKind};

/// Widths the scripts and the state start with, in pixels.
const SCRIPTS_WIDTH: i32 = 220;
const STATE_WIDTH: i32 = 340;

/// Most commands of a listing that follows the playing; a longer one follows when it ends.
const MOVING_COMMANDS: usize = 400;

/// Most frames of the settings.
const MAX_SETTING: i64 = 10_000;

/// The color behind the commands the frame ran.
const RAN: Paint = Paint::of(255, 236, 160, 255);

const BANK_PATTERNS: [&str; 3] = ["*.canim", "*.canm", "*.bin"];

const OPEN: &str = "bank.open";

/// The bar's name.
const BAR: &str = "frames";

/// Marks of the next command and of those the frame ran.
const NEXT_MARK: &str = "▶ ";

/// What the symbols that live for a while are, by kind.
const VISUAL_KINDS: [&str; 3] = ["sprite", "visual task", "sound task"];

/// The columns of the lifetimes that can be changed.
const FRAMES_COLUMN: usize = 2;
const ARGUMENT_COLUMN: usize = 3;
const OFFSET_COLUMN: usize = 4;

/// An open bank.
struct OpenBank {
   path: PathBuf,
   bank: Bank,
   commands: Vec<Command>,
   problems: Vec<String>,
}

/// The Anim scripts tab.
pub struct AnimationScriptPanel {
   desk: Desk,
   open: Option<OpenBank>,
   script: usize,
   lifetimes: HashMap<String, Lifetime>,
   default_lifetime: i64,
   sound_busy: i64,
   max_frames: i64,
   run: ScriptRun,
   timeline: Timeline,
   bar: FrameBar,
   /// Frames shown so far: each brings its next command into view.
   reveals: u64,
}

/// A number of a cell; nothing when it is empty.
fn cell_number(text: &str) -> Outcome<Option<i64>> {
   let text = stripped(text);

   if text.is_empty() {
      return Ok(None);
   }

   match whole_number(text, 10).and_then(|number| i64::try_from(number).ok()) {
      Some(number) => Ok(Some(number)),
      None => refuse!("invalid literal for int() with base 10: {}", repr_text(text)),
   }
}

fn script_name(name: &str) -> &str {
   if name.is_empty() { "(unnamed)" } else { name }
}

impl AnimationScriptPanel {
   /// The tab for a session, with the engine's sample open.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      let mut panel = Self {
         desk: Desk::new(session),
         open: None,
         script: 0,
         lifetimes: HashMap::new(),
         default_lifetime: DEFAULT_LIFETIME,
         sound_busy: 0,
         max_frames: DEFAULT_MAX_FRAMES,
         run: ScriptRun::default(),
         timeline: Timeline::default(),
         bar: FrameBar::default(),
         reveals: 0,
      };

      // An engine without its sandbox has no sample; a bank can still be opened.
      if let Ok(path) = sandbox_bank()
         && panel.read(&path).is_ok()
      {
         panel.lifetimes = sandbox_lifetimes();
         panel.run_again();
      }

      panel
   }

   fn read(&mut self, path: &Path) -> Outcome<()> {
      let bank = load_bank(path)?;
      let commands = bank.listing()?;
      let problems = bank.problems();
      self.open = Some(OpenBank {
         path: path.to_path_buf(),
         bank,
         commands,
         problems,
      });
      self.lifetimes.clear();
      self.script = 0;
      Ok(())
   }

   fn open_bank(&mut self, path: &Path) -> bool {
      match self.read(path) {
         Ok(()) => {
            self.run_again();
            self.say_end();
            true
         }
         Err(problem) => {
            self.desk.say(format!("Open bank: {}", problem.message()));
            false
         }
      }
   }

   fn open_sample(&mut self) {
      match sandbox_bank() {
         Ok(path) => {
            if self.open_bank(&path) {
               self.lifetimes = sandbox_lifetimes();
               self.run_again();
               self.say_end();
            }
         }
         Err(problem) => self.desk.say(problem.message()),
      }
   }

   /// Runs the chosen script from its start.
   fn run_again(&mut self) {
      let Some(open) = &self.open else {
         return;
      };
      let settings = RunSettings {
         script: self.script,
         lifetimes: self.lifetimes.clone(),
         default_lifetime: Lifetime {
            frames: self.default_lifetime,
            ..Lifetime::default()
         },
         sound_busy: self.sound_busy,
      };
      self.run = run_script(&open.bank, settings, self.max_frames);
      self.timeline = Timeline::new(&self.run);
      self.bar.set_range(0, self.run.states.len() as i64 - 1);
      self.bar.set_frame(0);
   }

   fn say_end(&mut self) {
      let (Some(open), Some(last)) = (&self.open, self.run.states.last()) else {
         return;
      };
      let name = open
         .bank
         .scripts
         .get(self.script)
         .map_or("script", |(name, _)| name.as_str());
      let line = if last.error.is_empty() {
         format!("{name} ends on frame {}", last.frame)
      } else {
         format!("{name} stops on frame {}: {}", last.frame, last.error)
      };
      self.desk.say(line);
   }

   fn change_lifetime(&mut self, name: &str, column: usize, text: &str) {
      let old = self.lifetimes.get(name).copied();
      let mut frames = old.filter(|life| life.argument.is_none()).map(|life| life.frames);
      let mut argument = old.and_then(|life| life.argument).map(|slot| slot as i64);
      let mut offset = old.map(|life| life.offset).filter(|&offset| offset != 0);
      let changed = cell_number(text).and_then(|number| {
         match column {
            FRAMES_COLUMN => frames = number,
            ARGUMENT_COLUMN => argument = number,
            OFFSET_COLUMN => offset = number,
            _ => {}
         }

         match argument.map(usize::try_from) {
            None => Ok(None),
            Some(Ok(slot)) if slot < MAX_ARGS => Ok(Some(slot)),
            Some(_) => refuse!(
               "argument {} is outside 0 to {}",
               argument.unwrap_or_default(),
               MAX_ARGS - 1
            ),
         }
      });
      let argument = match changed {
         Ok(argument) => argument,
         Err(problem) => {
            self
               .desk
               .say(format!("Lifetime of {name}: {}", problem.message()));
            return;
         }
      };

      if frames.is_none() && argument.is_none() {
         self.lifetimes.remove(name);
      } else {
         let life = Lifetime {
            frames: frames.filter(|&frames| frames != 0).unwrap_or(DEFAULT_LIFETIME),
            argument,
            offset: offset.unwrap_or(0),
         };
         self.lifetimes.insert(name.to_string(), life);
      }

      self.run_again();
      self.say_end();
   }

   fn has_moving_listing(&self) -> bool {
      self
         .open
         .as_ref()
         .is_some_and(|open| open.commands.len() <= MOVING_COMMANDS)
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn scripts_pane(&self) -> Element {
      let sample_tip = "The engine sandbox's script (apps/sandbox_anim/data/shapes.canim: simple shapes)";
      let mut elements = vec![match &self.open {
         Some(open) => {
            let name = open.path.file_name().unwrap_or_default().to_string_lossy();
            Element::text("bank", name).with_tip(open.path.to_string_lossy())
         }
         None => Element::text("bank", "No bank"),
      }];
      elements.push(buttons(
         "bank_buttons",
         [
            ("open", "Open bank...", "A .canim text or a bank file"),
            ("sample", "Sample", sample_tip),
         ],
      ));

      if let Some(open) = &self.open {
         let rows = open.bank.scripts.iter().enumerate().map(|(i, (name, address))| {
            Row::new(i.to_string(), [format!("{}  @{address:#06x}", script_name(name))])
         });
         elements.push(Element::rows("scripts", self.script.to_string(), rows.collect()).growing());
         elements.push(if open.problems.is_empty() {
            Element::text("problems", "The engine's check finds no problem.")
         } else {
            Element::problem("problems", open.problems.join("\n"))
         });
      }

      Element::group(Kind::Column, "scripts_pane", elements)
   }

   fn listing(&self) -> Element {
      let titles = ["Label", "Address", "Command", "Operands", "Lane"];
      let columns = titles.map(|title| (title, CellForm::Text));
      let state = self.run.states.get(self.bar.frame() as usize);
      let next = state.filter(|state| state.active).map(|state| state.next);
      let rows: Vec<Row> = self
         .open
         .iter()
         .flat_map(|open| {
            open.commands.iter().map(|command| {
               let address = command.address;
               let labels = open.bank.scripts.iter().filter(|(_, own)| *own == address);
               let labels: Vec<&str> = labels.map(|(name, _)| name.as_str()).collect();
               let mark = if next == Some(address) { NEXT_MARK } else { "" };
               let row = Row::new(
                  address.to_string(),
                  [
                     format!("{mark}{}", labels.join(", ")),
                     format!("{address:#06x}"),
                     command.name.clone(),
                     open.bank.operand_text(command),
                     lane_of(command).to_string(),
                  ],
               );
               let has_run = state.is_some_and(|state| state.ran.contains(&address));
               let shaded = if has_run { titles.len() } else { 0 };
               (0..shaded).fold(row, |row, column| row.shaded(column, RAN))
            })
         })
         .collect();
      let commands = self.open.iter().flat_map(|open| &open.commands);
      let line = commands
         .zip(1..)
         .find(|(command, _)| next == Some(command.address))
         .map_or(0, |(_, line)| line);
      let mut listing = Element::table("listing", "", columns, rows).growing();
      listing.reveal = Reveal {
         line,
         column: 0,
         request: self.reveals,
      };
      listing
   }

   fn state(&self) -> Vec<Element> {
      let frame = self.bar.frame();
      let Some(state) = self.run.states.get(frame as usize) else {
         return Vec::new();
      };
      let mode = match (state.active, state.waiting) {
         (false, _) => "stopped",
         (true, true) => "wait mode",
         (true, false) => "run mode",
      };
      let joined = |parts: Vec<String>| parts.join(", ");
      let or = |text: String, other: &str| if text.is_empty() { other.to_string() } else { text };
      let arguments = state.arguments.iter().map(i64::to_string).collect();
      let stack = state
         .stack
         .iter()
         .map(|address| format!("{address:#06x}"))
         .collect();
      let alive = self.run.alive_at(frame).into_iter();
      let alive = alive.map(|visual| visual.name.clone()).collect();
      [
         ("mode", "Mode", mode.to_string()),
         ("pc", "Next command", format!("{:#06x}", state.next)),
         ("wait", "Frames to wait", state.frames_to_wait.to_string()),
         (
            "counts",
            "Visuals / sound tasks",
            format!("{} / {}", state.visuals, state.sounds),
         ),
         ("args", "Arguments", joined(arguments)),
         ("stack", "Call stack", or(joined(stack), "empty")),
         ("alive", "Alive", or(joined(alive), "none")),
         ("error", "Error", or(state.error.to_string(), "none")),
      ]
      .map(|(id, title, text)| Element::text(format!("state.{id}"), format!("{title}: {text}")))
      .to_vec()
   }

   fn lifetimes_table(&self) -> Element {
      let symbols = self.open.iter().flat_map(|open| &open.bank.symbols);
      let rows = symbols.filter_map(|symbol| {
         let kind = VISUAL_KINDS.get(usize::from(symbol.kind))?;
         let life = self.lifetimes.get(&symbol.name);
         let shown = |number: Option<i64>| number.map(|number| number.to_string()).unwrap_or_default();
         let frames = life
            .filter(|life| life.argument.is_none())
            .map(|life| life.frames);
         let argument = life.and_then(|life| life.argument).map(|slot| slot as i64);
         let offset = life.map(|life| life.offset).filter(|&offset| offset != 0);
         Some(Row::new(
            symbol.name.clone(),
            [
               symbol.name.clone(),
               kind.to_string(),
               shown(frames),
               shown(argument),
               shown(offset),
            ],
         ))
      });
      let columns = [
         ("Symbol", CellForm::Text),
         ("Kind", CellForm::Text),
         ("Frames", CellForm::Edit),
         ("From argument", CellForm::Edit),
         ("Offset", CellForm::Edit),
      ];
      Element::table("lifetimes", "", columns, rows.collect()).growing()
   }

   fn state_pane(&self) -> Element {
      let mut elements = self.state();
      elements.extend([
         Element::note(
            "lifetimes_note",
            "How long visuals live (the game's code decides):",
         ),
         self.lifetimes_table(),
         Element::number(
            "default_lifetime",
            "Default lifetime",
            self.default_lifetime,
            1,
            MAX_SETTING,
         )
         .with_tip("Frames a visual lives when its row says nothing"),
         Element::number(
            "sound_busy",
            "Sound plays (frames)",
            self.sound_busy,
            0,
            MAX_SETTING,
         )
         .with_tip("The game's sound_busy hook: frames a sound plays"),
         Element::number("max_frames", "Frame limit", self.max_frames, 1, MAX_SETTING)
            .with_tip("Frames run at most"),
      ]);
      Element::group(Kind::Column, "state_pane", elements)
   }
}

impl Panel for AnimationScriptPanel {
   fn id(&self) -> &'static str {
      "anim_script"
   }

   fn title(&self) -> &'static str {
      "Anim scripts"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.reveals += 1;
      self.timeline.show(&mut self.desk, self.bar.frame());
   }

   fn form(&self) -> Element {
      let timeline = Element::group(
         Kind::Scroll,
         "timeline_pane",
         vec![picture(TIMELINE).with_tip("Click a frame to show it")],
      );
      let middle = vec![self.bar.form(BAR), self.listing(), timeline.growing()];
      Element::group(
         Kind::Split,
         "script_page",
         vec![
            self.scripts_pane().wide(SCRIPTS_WIDTH),
            Element::group(Kind::Column, "run_pane", middle).growing(),
            self.state_pane().wide(STATE_WIDTH),
         ],
      )
   }

   fn hit(&mut self, _view: &str, hit: Hit) {
      let (Hit::Press(_, x, _) | Hit::Drag(_, x, _)) = hit else {
         return;
      };

      if let Some(frame) = self.timeline.frame_at(x) {
         self.bar.set_frame(frame);
         self.desk.touch();
         self.refresh();
      }
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.bar.input(BAR, id, &input) {
         return;
      }

      match id {
         "open" => {
            let ask = Ask::path(OPEN, AskKind::OpenFile, "Open animation bank", &BANK_PATTERNS);
            self.desk.ask(ask);
         }
         "sample" => self.open_sample(),
         "scripts" => {
            let script = input.text().and_then(|script| script.parse().ok());
            self.script = script.unwrap_or(self.script);
            self.run_again();
            self.say_end();
         }
         "lifetimes" => {
            if let Input::EditCell(name, column, text) = &input {
               self.change_lifetime(name, *column, text);
            }
         }
         "default_lifetime" | "sound_busy" | "max_frames" => {
            let Some(number) = input.number() else {
               return;
            };

            match id {
               "default_lifetime" => self.default_lifetime = number,
               "sound_busy" => self.sound_busy = number,
               _ => self.max_frames = number,
            }

            self.run_again();
            self.say_end();
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if let Some(path) = answer.value("path").filter(|_| id == OPEN) {
         self.open_bank(Path::new(path));
      }
   }

   fn hover_elements(&self) -> Vec<Element> {
      let mut elements = self.bar.moving(BAR);

      if self.has_moving_listing() {
         elements.push(self.listing());
      }

      elements.extend(self.state());
      elements
   }

   fn is_moving(&self) -> bool {
      self.bar.is_playing()
   }

   fn tick(&mut self, now: u64) {
      if self.bar.tick(now) {
         self.refresh();

         if !self.bar.is_playing() && !self.has_moving_listing() {
            self.desk.touch();
         }
      }
   }

   fn hidden(&mut self) {
      self.bar.stop();
   }
}
