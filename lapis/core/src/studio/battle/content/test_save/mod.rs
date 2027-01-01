//! The panel of the test saves: a bag, boxes, step counters, nurseries and the game's own block to try a battle with.

mod bag;
mod boxes;
mod game;
mod nursery;
mod steps;

use std::rc::Rc;

use bag::Bag;
use boxes::Boxes;
use game::GameBlock;
use nursery::Nursery;
use steps::Steps;

use crate::battle::Kind as ListKind;
use crate::battle::test_saves::TestSave;
use crate::error::Outcome;
use crate::scripts::save_shapes;
use crate::studio::battle::{BattleSession, Desk, Panel, choice_of, column, row};
use crate::studio::form::{Element, Input, Kind};
use crate::studio::page::{Answer, Ask, AskKind};

/// The questions.
const NEW: &str = "new";
const EXPORT: &str = "export";
const FROM_FILE: &str = "game.file";

const NO_SCRIPTS: &str = "(the game has no scripts manifest: no script banks in its save)";

/// The chosen test save, open for changes. Each change is written to its file at once.
#[derive(Default)]
struct OpenSave {
   save: Option<TestSave>,
   name: String,
   /// Why it could not be opened.
   problem: Option<String>,
}

impl OpenSave {
   /// Changes the test save and writes it; a refusal is told.
   fn change<T>(&self, desk: &mut Desk, label: &str, change: impl FnOnce(&TestSave) -> Outcome<T>) {
      let Some(save) = &self.save else {
         return;
      };
      let document = save.document();
      let done = document
         .step(label, || change(save))
         .and_then(|_| document.save());

      if let Err(problem) = done {
         desk.warn(label, problem.message());
      }

      desk.touch();
   }

   fn show(&mut self, name: &str, opened: Outcome<TestSave>) {
      match opened {
         Ok(save) => {
            *self = Self {
               save: Some(save),
               name: name.to_string(),
               problem: None,
            };
         }
         Err(problem) => self.problem = Some(problem.message().to_string()),
      }
   }
}

/// The panel.
pub struct TestSavePanel {
   desk: Desk,
   open: OpenSave,
   bag: Bag,
   boxes: Boxes,
   steps: Steps,
   nursery: Nursery,
   game: GameBlock,
   /// What the script banks of the save look like; nothing until the panel is seen.
   shapes: Option<String>,
}

impl TestSavePanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::new(session),
         open: OpenSave::default(),
         bag: Bag::default(),
         boxes: Boxes::default(),
         steps: Steps::default(),
         nursery: Nursery::default(),
         game: GameBlock::default(),
         shapes: None,
      }
   }

   fn shapes_text(&self) -> String {
      let Some(manifest) = self.desk.project.scripts_manifest() else {
         return NO_SCRIPTS.to_string();
      };

      match save_shapes::lines(&manifest) {
         Ok(lines) if lines.is_empty() => "(no script storage)".to_string(),
         Ok(lines) => lines.join("\n"),
         Err(problem) => problem.message().to_string(),
      }
   }

   fn record_shapes(&mut self) {
      let Some(manifest) = self.desk.project.scripts_manifest() else {
         return;
      };

      match save_shapes::record(&manifest) {
         Ok(count) => self.desk.say(format!("save history: {count} shapes added")),
         Err(problem) => self.desk.warn("Record save shapes", problem.message()),
      }

      self.shapes = None;
   }

   fn head(&self) -> Element {
      let names = self.desk.project.test_save_names();
      let tip = "Write the engine save image of this bag and its boxes";
      row(
         "head",
         vec![
            choice_of("saves", "Test save", &self.open.name, names).growing(),
            Element::button(NEW, "New...", ""),
            Element::button(EXPORT, "Export...", tip).when(self.open.save.is_some()),
         ],
      )
   }

   fn verdict(&self) -> Element {
      if let Some(problem) = &self.open.problem {
         return Element::problem("problems", problem);
      }

      let Some(save) = &self.open.save else {
         return Element::text("problems", "No test save: New... makes one.");
      };

      match save.problems() {
         Ok(problems) if problems.is_empty() => Element::text("problems", "The bag fits the battle data."),
         Ok(problems) => Element::problem("problems", problems.join("; ")),
         Err(problem) => Element::problem("problems", problem.message()),
      }
   }

   fn shapes_box(&self) -> Element {
      let tip =
         "Add the shapes the save history lacks: older saves keep loading after flags or variables change";
      Element::section(
         "shapes",
         "Save shapes (script banks)",
         true,
         vec![
            Element::text("shapes.text", self.shapes.as_deref().unwrap_or_default()),
            row(
               "shapes.buttons",
               vec![Element::button("shapes.record", "Record shapes", tip)],
            ),
         ],
      )
   }
}

/// A box with a title around elements.
fn boxed(id: &str, title: &str, elements: Vec<Element>) -> Element {
   Element::section(id, title, true, elements)
}

/// The names of the species.
fn species_names(desk: &Desk) -> Vec<String> {
   desk.project.names(ListKind::Species)
}

/// The first name when none is chosen or the chosen one is gone.
fn follow(chosen: &mut String, names: &[String]) {
   if !names.contains(chosen) {
      *chosen = names.first().cloned().unwrap_or_default();
   }
}

impl Panel for TestSavePanel {
   fn id(&self) -> &'static str {
      "test_save"
   }

   fn title(&self) -> String {
      "Test save (Bag)".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let names = self.desk.project.test_save_names();

      if !names.contains(&self.open.name) {
         self.open = OpenSave::default();
      }

      if let Some(first) = names.first().filter(|_| self.open.save.is_none()) {
         let opened = TestSave::open(&self.desk.project, first);
         self.open.show(first, opened);
      }

      let save = self.open.save.as_ref();
      self.bag.refresh(&self.desk, save);
      self.boxes.refresh(&self.desk, save);
      self.steps.refresh(save);
      self.nursery.refresh(&self.desk);
      self.game.refresh(save);

      if self.shapes.is_none() {
         self.shapes = Some(self.shapes_text());
      }
   }

   fn form(&self) -> Element {
      let (desk, save) = (&self.desk, self.open.save.as_ref());
      let lower = row(
         "lower",
         vec![
            self.steps.form(save).growing(),
            self.nursery.form(desk, save).growing(),
         ],
      );
      let mut parts = vec![self.head()];
      parts.extend(self.bag.form(desk, save));
      parts.extend([
         self.boxes.form(desk, save),
         lower,
         self.game.form(save),
         self.shapes_box(),
         self.verdict(),
         desk.errors(),
      ]);
      Element::group(Kind::Scroll, "test_save", vec![column("parts", parts)]).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      let desk = &mut self.desk;

      match id {
         "saves" => {
            let name = input.text().unwrap_or_default();
            let opened = TestSave::open(&desk.project, name);

            match opened {
               Ok(_) => self.open.show(name, opened),
               Err(problem) => desk.warn("Open test save", problem.message()),
            }

            return;
         }
         NEW => {
            desk.ask_name(NEW, "New test save", "Name:", "");
            return;
         }
         EXPORT => {
            desk.ask(Ask::path(
               EXPORT,
               AskKind::SaveFile,
               "Export save image",
               &["*.sav"],
            ));
            return;
         }
         FROM_FILE => {
            let title = "Game block from a save file";
            desk.ask(Ask::path(
               FROM_FILE,
               AskKind::OpenFile,
               title,
               &["*.sav", "*.bin"],
            ));
            return;
         }
         "shapes.record" => {
            self.record_shapes();
            return;
         }
         _ => {}
      }

      let Some((part, id)) = id.split_once('.') else {
         return;
      };

      match part {
         "bag" => self.bag.input(desk, &self.open, id, &input),
         "box" => self.boxes.input(desk, &self.open, id, &input),
         "step" => self.steps.input(desk, &self.open, id, &input),
         "nursery" => self.nursery.input(desk, &self.open, id, &input),
         "game" => self.game.input(desk, &self.open, id, &input),
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let desk = &mut self.desk;
      let path = answer.value("path").map(std::path::Path::new);

      match (id, answer.value("name"), path) {
         (NEW, Some(name), _) => {
            let made = TestSave::create(&desk.project, name);

            match &made {
               Ok(save) => {
                  let path = save.document().path().file_stem().unwrap_or_default();
                  let name = path.to_string_lossy().into_owned();
                  self.open.show(&name, made);
               }
               Err(problem) => desk.warn("New test save", problem.message()),
            }
         }
         (EXPORT, _, Some(path)) => {
            let Some(save) = &self.open.save else {
               return;
            };

            match save.export(path, None) {
               Ok(bytes) => desk.say(format!("wrote {} ({bytes} B)", path.display())),
               Err(problem) => desk.warn("Export save image", problem.message()),
            }
         }
         (FROM_FILE, _, Some(path)) => {
            self
               .open
               .change(desk, "Game block from a save", |save| save.read_game_block(path));
         }
         _ => {}
      }
   }

   fn hidden(&mut self) {
      self.shapes = None;
   }
}
