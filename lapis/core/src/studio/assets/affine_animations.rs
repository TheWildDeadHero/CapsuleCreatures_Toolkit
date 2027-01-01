//! The Affine anims tab: files of animations that turn and scale sprites, simulated step by step.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::desk::{Desk, Panel, buttons, picture};
use super::playback::FrameBar;
use super::session::AssetSession;
use crate::animation::affine::{
   self, COMMANDS, DEFAULT_STEPS, END, EngineCommand, EngineNumbers, FRAME, JUMP, LOOP, SCHEMA, SHAPES, Step,
   default_command, export_cpp, render_sprite, simulate, write_if_changed,
};
use crate::compilers::manifest_paths::{relative_to_folder, resolved};
use crate::documents::{Document, DocumentRef};
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::python_text::{BY_PREFIX, stripped, whole_number};
use crate::refuse;
use crate::studio::form::{CellForm, Choice, Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask, AskKind};

const FILE_PATTERNS: [&str; 2] = ["*.affine.json", "*.json"];
const HEADER_PATTERNS: [&str; 2] = ["*.h", "*.hpp"];

/// What a new animation is called.
/// The names a file and its header get first.
const DEFAULT_FILE: &str = "anims.affine.json";
const DEFAULT_HEADER: &str = "affine_anims.h";

/// Most steps whose table follows the playback.
const MOVING_STEPS: usize = 400;

const NEW_ANIMATION: &str = "anim";

/// Most steps that are simulated.
const MAX_STEPS: i64 = 2000;

/// Screen pixels per pixel of the preview.
const PREVIEW_ZOOM: usize = 4;

/// Widths the list and the preview start with, in pixels.
const LIST_WIDTH: i32 = 220;
const PREVIEW_WIDTH: i32 = 460;

/// The bar's name.
const BAR: &str = "steps";

const OPEN: &str = "affine.open";
const SAVE_AS: &str = "affine.save_as";
const EXPORT: &str = "affine.export";

/// The columns of the simulated steps.
const STATE_COLUMNS: [&str; 12] = [
   "Step", "Cmd", "Left", "Loop", "X scale", "Y scale", "Rotation", "pa", "pb", "pc", "pd", "Note",
];

/// The Affine anims tab.
pub struct AffineAnimationsPanel {
   desk: Desk,
   numbers: Option<Rc<EngineNumbers>>,
   file: Option<DocumentRef>,
   /// Whether the file was saved or opened: a new one has no name yet.
   is_named: bool,
   animation: usize,
   command: Option<usize>,
   new_kind: String,
   shape: String,
   is_double: bool,
   step_count: i64,
   problems: Vec<String>,
   steps: Vec<Step>,
   bar: FrameBar,
}

/// The field a command keeps in each column after its kind.
fn fields_of(kind: &str) -> [Option<&'static str>; 4] {
   match kind {
      FRAME => [
         Some("x_scale"),
         Some("y_scale"),
         Some("rotation"),
         Some("duration"),
      ],
      LOOP => [Some("count"), None, None, None],
      JUMP => [Some("target"), None, None, None],
      _ => [None; 4],
   }
}

/// The commands of an animation of a file, to change.
fn commands_of(data: &mut Json, animation: usize) -> Outcome<&mut Vec<Json>> {
   let found = data.list_or_new("anims").get_mut(animation);

   match found {
      Some(found) => Ok(found.list_or_new("cmds")),
      None => refuse!("no animation is chosen"),
   }
}

fn check_free(data: &Json, name: &str) -> Outcome<()> {
   let is_taken = data
      .entries("anims")
      .iter()
      .any(|animation| animation.text("name") == Some(name));

   if is_taken {
      refuse!("an animation is called {} already", repr_text(name));
   }

   Ok(())
}

impl AffineAnimationsPanel {
   /// The tab for a session, with the sample in a new file.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      let mut panel = Self {
         desk: Desk::new(session),
         numbers: None,
         file: None,
         is_named: false,
         animation: 0,
         command: None,
         new_kind: FRAME.to_string(),
         shape: SHAPES[0].0.to_string(),
         is_double: true,
         step_count: DEFAULT_STEPS as i64,
         problems: Vec::new(),
         steps: Vec::new(),
         bar: FrameBar::default(),
      };

      match EngineNumbers::read() {
         Ok(numbers) => panel.numbers = Some(Rc::new(numbers)),
         Err(problem) => panel
            .desk
            .say(format!("Affine animations: {}", problem.message())),
      }

      panel.make_file();
      panel
   }

   fn set_file(&mut self, file: DocumentRef, is_named: bool) {
      self.file = Some(file);
      self.is_named = is_named;
      self.animation = 0;
      self.command = None;
   }

   fn make_file(&mut self) {
      let folder = self.desk.session.document.folder();
      let path = folder.join(DEFAULT_FILE);

      if let Ok(file) = Document::new(affine::sample(), &path, SCHEMA) {
         self.set_file(file, false);
      }
   }

   fn open(&mut self, path: &Path) {
      let session = Rc::clone(&self.desk.session);
      let opened = session.open_other(path, SCHEMA, |path| Document::open(path, SCHEMA));

      match opened {
         Ok(file) => self.set_file(file, true),
         Err(problem) => self.desk.say(format!("Open: {}", problem.message())),
      }
   }

   fn save_as(&mut self, path: &Path) {
      let Some(file) = self.file.clone() else {
         return;
      };
      let is_same = self.is_named && resolved(path) == resolved(file.path());

      if let Err(problem) = crate::json::save(path, &file.data()) {
         self.desk.say(format!("Save: {}", problem.message()));
         return;
      }

      if !is_same {
         self.file = Some(self.desk.session.share(file.moved_to(path)));
         self.is_named = true;
      }

      let saved = self.file.as_ref().map(|file| file.save());
      let name = path.file_name().unwrap_or_default().to_string_lossy();
      self.desk.say(match saved {
         Some(Err(problem)) => format!("Save: {}", problem.message()),
         _ => format!("Saved {name}"),
      });
   }

   fn export(&mut self, path: &Path) {
      let (Some(file), Some(numbers)) = (&self.file, &self.numbers) else {
         return;
      };
      let folder = path.parent().unwrap_or(Path::new(""));
      let source = if self.is_named {
         relative_to_folder(&resolved(file.path()), folder)
      } else {
         String::new()
      };
      let written =
         export_cpp(&file.data(), numbers, &source).and_then(|header| write_if_changed(path, &header));
      let name = path.file_name().unwrap_or_default().to_string_lossy();
      self.desk.say(match written {
         Ok(true) => format!("Wrote {name}"),
         Ok(false) => format!("{name} is up to date"),
         Err(problem) => format!("Export: {}", problem.message()),
      });
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   /// The chosen animation.
   fn chosen(&self) -> Option<Json> {
      let data = self.file.as_ref()?.data();
      data.entries("anims").get(self.animation).cloned()
   }

   fn edit<T>(&mut self, label: &str, change: impl FnOnce(&mut Json) -> Outcome<T>) -> Option<T> {
      let file = self.file.clone()?;
      self.desk.edit_in(label, &file, change)
   }

   fn explain(&mut self, action: &str, missing: &str) {
      self.desk.say(format!("{action}: no {missing} is chosen"));
   }

   fn add_animation(&mut self) {
      let data = self.file.as_ref().map(|file| file.data().clone());
      let Some(data) = data else {
         return;
      };
      let names = std::iter::once(NEW_ANIMATION.to_string())
         .chain((2..).map(|number: usize| format!("{NEW_ANIMATION}{number}")));
      let name = names.into_iter().find(|name| check_free(&data, name).is_ok());
      let count = data.entries("anims").len();
      let at = if count == 0 { 0 } else { self.animation + 1 };
      let added = self.edit("Add affine animation", |data| {
         let name = name.unwrap_or_default();
         let animation = Json::object([
            ("name", name.into()),
            ("cmds", Json::Array(vec![default_command(END)])),
         ]);
         data.list_or_new("anims").insert(at.min(count), animation);
         Ok(())
      });

      if added.is_some() {
         self.animation = at;
         self.command = None;
      }
   }

   fn remove_animation(&mut self) {
      let at = self.animation;

      if self.chosen().is_none() {
         self.explain("Remove", "animation");
         return;
      }

      self.edit("Remove affine animation", |data| {
         data.list_or_new("anims").remove(at);
         Ok(())
      });
   }

   fn rename(&mut self, name: &str) {
      let at = self.animation;
      let name = stripped(name);
      let is_other = self
         .chosen()
         .is_some_and(|animation| animation.text("name") != Some(name));

      if is_other {
         self.edit("Rename affine animation", |data| {
            check_free(data, name)?;

            if let Some(animation) = data.list_or_new("anims").get_mut(at) {
               animation.set("name", name);
            }

            Ok(())
         });
      }
   }

   fn add_command(&mut self) {
      if self.chosen().is_none() {
         self.explain("Add command", "animation");
         return;
      }

      let animation = self.animation;
      let at = self.command.map_or(0, |command| command + 1);
      let kind = self.new_kind.clone();
      let added = self.edit(&format!("Add {kind}"), |data| {
         let commands = commands_of(data, animation)?;
         commands.insert(at.min(commands.len()), default_command(&kind));
         Ok(())
      });

      if added.is_some() {
         self.command = Some(at);
      }
   }

   fn change_command(&mut self, id: &str) {
      let count = self
         .chosen()
         .map_or(0, |animation| animation.entries("cmds").len());
      let animation = self.animation;
      let Some(at) = self.command.filter(|&at| at < count) else {
         let action = if id == "remove_command" {
            "Remove command"
         } else {
            "Move command"
         };
         self.explain(action, "command");
         return;
      };

      if id == "remove_command" {
         self.edit("Remove command", |data| {
            commands_of(data, animation)?.remove(at);
            Ok(())
         });
         return;
      }

      let to = if id == "command_up" {
         at.checked_sub(1)
      } else {
         Some(at + 1).filter(|&to| to < count)
      };
      let Some(to) = to else {
         return;
      };
      let moved = self.edit("Move command", |data| {
         commands_of(data, animation)?.swap(at, to);
         Ok(())
      });

      if moved.is_some() {
         self.command = Some(to);
      }
   }

   fn edit_cell(&mut self, row: &str, column: usize, text: &str) {
      let (Ok(row), Some(animation)) = (row.parse::<usize>(), self.chosen()) else {
         return;
      };
      let Some(command) = animation.entries("cmds").get(row) else {
         return;
      };
      let at = self.animation;
      self.command = Some(row);

      if column == 1 {
         let kind = text.to_string();
         self.edit(&format!("Make command {kind}"), |data| {
            commands_of(data, at)?[row] = default_command(&kind);
            Ok(())
         });
         return;
      }

      let fields = fields_of(command.text("op").unwrap_or_default());
      let Some(field) = column.checked_sub(2).and_then(|column| *fields.get(column)?) else {
         return;
      };
      let number = whole_number(text, BY_PREFIX).and_then(|number| i64::try_from(number).ok());
      let (Some(number), Some(numbers)) = (number, self.numbers.clone()) else {
         self
            .desk
            .say(format!("{field}: {} is not a number", repr_text(text)));
         return;
      };
      self.edit(&format!("Set {field}"), |data| {
         let mut command = commands_of(data, at)?[row].clone();
         command.set(field, number);
         EngineCommand::of(&command, &numbers)?;
         commands_of(data, at)?[row] = command;
         Ok(())
      });
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   fn show_step(&mut self) {
      let at = usize::try_from(self.bar.frame() - 1).ok();
      let step = at.and_then(|at| self.steps.get(at));
      let image = step.map(|step| render_sprite(&step.matrix, &self.shape, self.is_double));
      self.desk.show("preview", image, PREVIEW_ZOOM);
   }

   fn file_pane(&self) -> Element {
      let name = match &self.file {
         Some(file) if self.is_named => {
            let name = file.path().file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
         }
         _ => "New file (not saved yet)".to_string(),
      };
      let data = self.file.as_ref().map(|file| file.data());
      let animations = data
         .as_ref()
         .map(|data| data.entries("anims"))
         .unwrap_or_default();
      let name_of = |animation: &Json| animation.get("name").map(plain).unwrap_or_default();
      let rows = animations
         .iter()
         .enumerate()
         .map(|(i, animation)| Row::new(i.to_string(), [name_of(animation)]));
      let chosen = animations.get(self.animation);
      let save_tip = "Name the file: the editor saves it with the manifest from then on";
      Element::group(
         Kind::Column,
         "file_pane",
         vec![
            Element::text("file", name),
            buttons(
               "file_buttons",
               [
                  ("new_file", "New", "A new file with the sample animations"),
                  ("open", "Open...", ""),
               ],
            ),
            buttons(
               "save_buttons",
               [
                  ("save_as", "Save as...", save_tip),
                  ("export", "Export C++...", "af::Cmd arrays and their tables"),
               ],
            ),
            Element::rows("animations", self.animation.to_string(), rows.collect()).growing(),
            Element::line("name", "Name", chosen.map(name_of).unwrap_or_default()).when(chosen.is_some()),
            buttons(
               "animation_buttons",
               [("add_animation", "Add", ""), ("remove_animation", "Remove", "")],
            ),
         ],
      )
   }

   fn commands_pane(&self) -> Element {
      let animation = self.chosen().unwrap_or_default();
      let rows = animation.entries("cmds").iter().enumerate().map(|(i, command)| {
         let kind = command.get("op").map(plain).unwrap_or_default();
         let fields = fields_of(&kind);
         let cells = fields.map(|field| field.and_then(|field| command.get(field)).map(plain));
         let start = [(i + 1).to_string(), kind];
         let first = start.len();
         let cells = start.into_iter().chain(cells.map(Option::unwrap_or_default));
         let unused = fields.iter().enumerate().filter(|(_, field)| field.is_none());
         unused.fold(Row::new(i.to_string(), cells), |row, (at, _)| {
            row.with_cell_form(first + at, CellForm::Text)
         })
      });
      let kinds = COMMANDS.map(|kind| Choice {
         key: kind.to_string(),
         label: kind.to_string(),
      });
      let columns = [
         ("", CellForm::Text),
         ("Kind", CellForm::Choice(kinds.to_vec())),
         ("X scale / count / target", CellForm::Edit),
         ("Y scale", CellForm::Edit),
         ("Rotation", CellForm::Edit),
         ("Duration", CellForm::Edit),
      ];
      let chosen = self.command.map(|command| command.to_string());
      let kinds = COMMANDS.map(|kind| (kind, kind));
      let problems = if self.problems.is_empty() {
         Element::text("problems", "No problems: the C++ export is ready.")
      } else {
         Element::problem("problems", self.problems.join("\n"))
      };
      Element::group(
         Kind::Column,
         "commands_pane",
         vec![
            Element::table("commands", chosen.unwrap_or_default(), columns, rows.collect()).growing(),
            Element::group(
               Kind::Row,
               "command_buttons",
               vec![
                  Element::choice("new_kind", "", &self.new_kind, kinds),
                  Element::button("add_command", "Add", "After the chosen command"),
                  Element::button("remove_command", "Remove", ""),
                  Element::button("command_up", "Up", ""),
                  Element::button("command_down", "Down", ""),
               ],
            ),
            problems,
         ],
      )
   }

   fn states(&self) -> Element {
      let rows = self.steps.iter().map(|step| {
         let matrix = &step.matrix;
         let note = match (step.problem.as_str(), step.ended) {
            ("", true) => "ended",
            (problem, _) => problem,
         };
         let word = |number: i64| format!("{number:#06x}");
         Row::new(
            step.step.to_string(),
            [
               step.step.to_string(),
               step.command.to_string(),
               step.delay.to_string(),
               step.repeats.to_string(),
               word(step.x_scale),
               word(step.y_scale),
               word(step.rotation),
               matrix.pa.to_string(),
               matrix.pb.to_string(),
               matrix.pc.to_string(),
               matrix.pd.to_string(),
               note.to_string(),
            ],
         )
      });
      let columns = STATE_COLUMNS.map(|title| (title, CellForm::Text));
      let chosen = self.bar.frame().to_string();
      Element::table("states", chosen, columns, rows.collect()).growing()
   }

   fn preview_pane(&self) -> Element {
      let shapes = SHAPES.map(|(name, _)| (name, name));
      Element::group(
         Kind::Column,
         "preview_pane",
         vec![
            picture("preview"),
            Element::group(
               Kind::Row,
               "preview_options",
               vec![
                  Element::choice("shape", "", &self.shape, shapes),
                  Element::check("double", "Double size", self.is_double),
                  Element::number("step_count", "steps", self.step_count, 1, MAX_STEPS),
               ],
            ),
            self.bar.form(BAR),
            self.states(),
         ],
      )
   }
}

impl Panel for AffineAnimationsPanel {
   fn id(&self) -> &'static str {
      "anim_affine"
   }

   fn title(&self) -> &'static str {
      "Affine anims"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn document(&self) -> Option<DocumentRef> {
      let manifest = &self.desk.session.document;
      Some(Rc::clone(self.file.as_ref().unwrap_or(manifest)))
   }

   fn refresh(&mut self) {
      let Some(file) = self.file.clone() else {
         return;
      };
      let data = file.data();
      let count = data.entries("anims").len();
      self.animation = self.animation.min(count.saturating_sub(1));
      let animation = data.entries("anims").get(self.animation);
      let commands = animation
         .map(|animation| animation.entries("cmds"))
         .unwrap_or_default();
      let last = commands.len().checked_sub(1);
      self.command = last.map(|last| self.command.unwrap_or(0).min(last));
      self.problems.clear();
      self.steps.clear();

      if let Some(numbers) = &self.numbers {
         self.problems = affine::problems(&data, numbers);

         if animation.is_some() {
            match simulate(commands, self.step_count as usize, numbers) {
               Ok(steps) => self.steps = steps,
               Err(problem) => self.desk.say(format!("Preview: {}", problem.message())),
            }
         }
      }

      self.bar.set_range(1, self.steps.len().max(1) as i64);
      self.show_step();
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "affine_page",
         vec![
            self.file_pane().wide(LIST_WIDTH),
            self.commands_pane().growing(),
            self.preview_pane().wide(PREVIEW_WIDTH),
         ],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.bar.input(BAR, id, &input) {
         return;
      }

      let text = input.text().unwrap_or_default().to_string();
      let file_question =
         |id: &str, kind: AskKind, title: &str, patterns: &[&str]| Ask::path(id, kind, title, patterns);
      // Beside the file; a new one starts beside the manifest.
      let folder = self.file.as_ref().map(|file| file.folder().to_path_buf());
      let start = |name: &str| {
         folder
            .clone()
            .unwrap_or_default()
            .join(name)
            .to_string_lossy()
            .into_owned()
      };

      match id {
         "new_file" => self.make_file(),
         "open" => {
            let title = "Open affine animations";
            self
               .desk
               .ask(file_question(OPEN, AskKind::OpenFile, title, &FILE_PATTERNS));
         }
         "save_as" => {
            let title = "Save affine animations";
            self.desk.ask(
               file_question(SAVE_AS, AskKind::SaveFile, title, &FILE_PATTERNS).starting(start(DEFAULT_FILE)),
            );
         }
         "export" => {
            let title = "Export affine animations";
            self.desk.ask(
               file_question(EXPORT, AskKind::SaveFile, title, &HEADER_PATTERNS)
                  .starting(start(DEFAULT_HEADER)),
            );
         }
         "animations" => {
            self.animation = text.parse().unwrap_or(self.animation);
         }
         "name" => self.rename(&text),
         "add_animation" => self.add_animation(),
         "remove_animation" => self.remove_animation(),
         "commands" => match &input {
            Input::EditCell(row, column, text) => self.edit_cell(row, *column, text),
            _ => self.command = text.parse().ok().or(self.command),
         },
         "new_kind" => self.new_kind = text,
         "add_command" => self.add_command(),
         "remove_command" | "command_up" | "command_down" => self.change_command(id),
         "shape" => self.shape = text,
         "double" => self.is_double = input.flag(),
         "step_count" => self.step_count = input.number().unwrap_or(self.step_count),
         "states" => self.bar.set_frame(text.parse().unwrap_or(1)),
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let Some(path) = answer.value("path").map(PathBuf::from) else {
         return;
      };

      match id {
         OPEN => self.open(&path),
         SAVE_AS => self.save_as(&path),
         EXPORT => self.export(&path),
         _ => {}
      }
   }

   fn hover_elements(&self) -> Vec<Element> {
      let mut elements = self.bar.moving(BAR);

      if self.steps.len() <= MOVING_STEPS {
         elements.push(self.states());
      }

      elements
   }

   fn is_moving(&self) -> bool {
      self.bar.is_playing()
   }

   fn tick(&mut self, now: u64) {
      if self.bar.tick(now) {
         self.show_step();

         // A long table's chosen step follows once the playing ends.
         if !self.bar.is_playing() && self.steps.len() > MOVING_STEPS {
            self.desk.touch();
         }
      }
   }

   fn hidden(&mut self) {
      self.bar.stop();
   }
}
