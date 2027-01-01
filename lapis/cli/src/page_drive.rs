//! Drives a page of the studio as a user does and prints what each step leaves, to compare it with the Python
//! editor's.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use studio_core::json::{self, Json};
use studio_core::studio::{Answer, Element, Input, Kind, Page, StudioWindow};
use studio_core::{Outcome, StudioError, refuse};

/// Between a panel's name and an element's.
const PANEL_MARK: char = '\u{1D}';

/// What chooses a panel on the Battle page.
const NAVIGATOR: &str = "battle.nav";

/// The folder of a game whose files are told.
const DATA_FOLDER: &str = "data";

/// Runs the steps of a JSON file on a page of a game and saves after each. A step is a list of inputs, each a list:
/// "show" PANEL, "press" ID, "set" ID VALUE, "cell" TABLE ROW COLUMN TEXT, "check" LIST ROW STATE,
/// "flip" CHECK-BOX, "menu" ID ROW ITEM, "answer" {ID: VALUE},
/// "undo", "redo", "form" (what can be used now, on the error output). Prints a line for each step: what was told, the label of Undo, the status, and the files.
pub fn run(game: &str, page: &str, steps: &str) -> Outcome<bool> {
   let text = std::fs::read_to_string(steps).map_err(|e| StudioError::new(format!("{steps}: {e}")))?;
   let steps = json::parse(&text)?;
   let mut driver = Driver {
      window: StudioWindow::new(),
      panel: String::new(),
   };
   driver.window.open(Path::new(game));
   let Some(at) = driver.window.pages().iter().position(|own| own.id() == page) else {
      refuse!("no page {page}: {}", driver.window.status());
   };
   driver.window.show_page(at);
   let data = driver
      .window
      .game()
      .and_then(|game| game.folder())
      .map(|folder| folder.join(DATA_FOLDER))
      .unwrap_or_default();

   for step in steps.as_array().into_iter().flatten() {
      for input in step.as_array().into_iter().flatten() {
         driver.input(input.as_array().map_or(&[], Vec::as_slice))?;
      }

      println!("{}", json::format_flat(&driver.left(&data)?));
   }

   Ok(true)
}

struct Driver {
   window: StudioWindow,
   panel: String,
}

impl Driver {
   fn page(&mut self) -> Outcome<&mut (dyn Page + 'static)> {
      self
         .window
         .page_mut()
         .ok_or_else(|| StudioError::new("no page is open"))
   }

   fn input(&mut self, input: &[Json]) -> Outcome<()> {
      let part = |at: usize| input.get(at).map(json::plain).unwrap_or_default();
      let id = format!("{}{PANEL_MARK}{}", self.panel, part(1));

      match part(0).as_str() {
         "show" => {
            self.panel = part(1);
            let panel = self.panel.clone();
            self.page()?.input(NAVIGATOR, Input::Value(panel));
         }
         "press" | "set" | "cell" | "check" | "flip" => {
            let element = self.page()?.form().find(&id).cloned();

            let Some(element) = element.filter(|element| element.enabled) else {
               refuse!("{} is not there or off", part(1));
            };

            let given = match part(0).as_str() {
               "press" => Input::Press,
               // A number field takes no number outside its range.
               "set" if element.kind == Kind::Number => {
                  let number: i64 = part(2).parse().unwrap_or_default();
                  Input::Value(number.clamp(element.lowest, element.highest).to_string())
               }
               "set" => Input::Value(part(2)),
               "check" => Input::CheckRow(part(2), input.get(3) == Some(&Json::from(true))),
               "flip" => Input::Value((element.value != "true").to_string()),
               _ => Input::EditCell(part(2), part(3).parse().unwrap_or_default(), part(4)),
            };
            self.page()?.input(&id, given);
         }
         "menu" => {
            let (row, item) = (part(2), part(3));
            self.page()?.menu_chosen(&id, Some(row.as_str()), &item);
         }
         "answer" => {
            let Some(ask) = self.window.take_ask() else {
               refuse!("nothing is asked");
            };
            let mut values: BTreeMap<String, String> = ask
               .elements
               .iter()
               .map(|element| (element.id.clone(), element.value.clone()))
               .collect();
            let given = input.get(1).and_then(Json::as_object);
            values.extend(
               given
                  .into_iter()
                  .flatten()
                  .map(|(id, value)| (id.clone(), json::plain(value))),
            );
            self.window.answer(&ask.id, &Answer::Accept(values));
         }
         "form" => told_form(&self.page()?.form()),
         "undo" => self.page()?.undo(),
         "redo" => self.page()?.redo(),
         other => refuse!("no input {other}"),
      }

      Ok(())
   }

   /// What a step left.
   fn left(&mut self, data: &Path) -> Outcome<Json> {
      let told = self.window.take_ask().map(|ask| {
         let text = ask
            .elements
            .first()
            .map(|element| format!("{}{}", element.label, element.value));
         format!("{}: {}", ask.title, text.unwrap_or_default())
      });
      let undo = self.page()?.undo_label();
      let status = self.window.status().to_string();
      self.window.save();
      let mut files = Json::object([]);

      for path in files_of(data)? {
         let name = path
            .strip_prefix(data)
            .unwrap_or(&path)
            .to_string_lossy()
            .into_owned();

         // Pictures and sounds are not text.
         if let Ok(text) = std::fs::read_to_string(&path) {
            files.set(&name, text);
         }
      }

      Ok(Json::object([
         ("told", told.into()),
         ("undo", undo.into()),
         ("status", status.into()),
         ("files", files),
      ]))
   }
}

/// Writes what a form holds for who writes steps.
fn told_form(element: &Element) {
   let id = element.id.split(PANEL_MARK).next_back().unwrap_or_default();

   if !id.is_empty() {
      let rows: Vec<String> = element
         .rows
         .iter()
         .map(|row| format!("{}={:?}", row.key, row.cells))
         .collect();
      let off = if element.enabled { "" } else { " (off)" };
      eprintln!(
         "{id}{off} [{}] {:?} {} {:?} {}",
         element.label,
         element.value,
         element.choices.len(),
         element.columns,
         rows.join("; ")
      );
   }

   element.children.iter().for_each(told_form);
}

/// Every file below a folder.
fn files_of(folder: &Path) -> Outcome<Vec<PathBuf>> {
   let failed = |e: std::io::Error| StudioError::new(format!("{}: {e}", folder.display()));
   let mut files = Vec::new();

   for entry in std::fs::read_dir(folder).map_err(failed)? {
      let path = entry.map_err(failed)?.path();

      if path.is_dir() {
         files.extend(files_of(&path)?);
      } else {
         files.push(path);
      }
   }

   files.sort();
   Ok(files)
}
