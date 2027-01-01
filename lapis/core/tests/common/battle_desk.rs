//! A window with a panel of the Battle page in front, and a game with the engine's starter data for it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::Place;
use studio_core::json::Json;
use studio_core::studio::{Button, Canvas, Element, Input, Page, Pointer, StudioWindow, accepted};

/// Between a panel's name and an element's.
const TAB_MARK: char = '\u{1D}';

/// The Battle page's place among the pages.
const PAGE: &str = "battle";

/// Milliseconds between two looks at the clock.
const FRAME: u64 = 16;

/// Most looks at the clock while something should come.
const LOOKS: u64 = 2000;

/// The window and the panel's name.
pub struct BattleDesk {
   pub window: StudioWindow,
   pub panel: String,
   pub now: u64,
}

#[allow(dead_code)]
impl BattleDesk {
   /// Opens a game and shows a panel of its Battle page.
   pub fn open(game: &Path, panel: &str) -> Self {
      let mut window = StudioWindow::new();
      window.open(game);
      let at = window.pages().iter().position(|page| page.id() == PAGE);
      assert!(at.is_some(), "no Battle page: {}", window.status());
      window.show_page(at.unwrap_or_default());
      let mut desk = Self {
         window,
         panel: panel.to_string(),
         now: 0,
      };
      desk.show(panel);
      desk
   }

   pub fn page(&mut self) -> &mut (dyn Page + 'static) {
      self.window.page_mut().expect("a page is open")
   }

   pub fn show(&mut self, panel: &str) {
      self.panel = panel.to_string();
      self.page().input("battle.nav", Input::Value(panel.to_string()));
   }

   pub fn id(&self, id: &str) -> String {
      format!("{}{TAB_MARK}{id}", self.panel)
   }

   pub fn has(&self, id: &str) -> bool {
      let form = self.window.page().expect("a page is open").form();
      form.find(&self.id(id)).or_else(|| form.find(id)).is_some()
   }

   pub fn element(&self, id: &str) -> Element {
      let form = self.window.page().expect("a page is open").form();
      let full = self.id(id);
      let found = form.find(&full).or_else(|| form.find(id));
      found.unwrap_or_else(|| panic!("no element {id}")).clone()
   }

   /// What a text or a problem says.
   pub fn said(&self, id: &str) -> String {
      self.element(id).label
   }

   /// The first cells of a list's rows.
   pub fn rows(&self, id: &str) -> Vec<String> {
      self
         .element(id)
         .rows
         .iter()
         .map(|row| row.cells[0].clone())
         .collect()
   }

   pub fn input(&mut self, id: &str, input: Input) {
      let id = self.id(id);
      self.page().input(&id, input);
   }

   pub fn press(&mut self, id: &str) {
      let element = self.element(id);
      assert!(element.enabled, "{id} is off");
      self.input(id, Input::Press);
   }

   pub fn set(&mut self, id: &str, value: &str) {
      self.input(id, Input::Value(value.to_string()));
   }

   pub fn edit(&mut self, id: &str, row: &str, column: usize, text: &str) {
      self.input(id, Input::EditCell(row.to_string(), column, text.to_string()));
   }

   /// Answers the question asked now.
   pub fn answer<const N: usize>(&mut self, values: [(&str, &str); N]) {
      let ask = self.window.take_ask().expect("a question is asked");
      self.window.answer(&ask.id, &accepted(values));
   }

   /// The title and first text of the message shown now.
   pub fn told(&mut self) -> Option<String> {
      let ask = self.window.take_ask()?;
      let text = ask.elements.first()?;
      Some(format!("{}: {}{}", ask.title, text.label, text.value))
   }

   pub fn click(&mut self, id: &str, x: f64, y: f64) {
      self.drag(id, (x, y), (x, y));
   }

   pub fn drag(&mut self, id: &str, from: (f64, f64), to: (f64, f64)) {
      let id = self.id(id);
      let canvas: &mut dyn Canvas = self.page().canvas(&id).expect("a canvas");
      canvas.size(400.0);
      canvas.pointer(Pointer::Press(Button::Left, from.0, from.1));

      if from != to {
         canvas.pointer(Pointer::Move(to.0, to.1));
      }

      canvas.pointer(Pointer::Release);
   }

   /// The size of a canvas.
   pub fn size(&mut self, id: &str) -> (f64, f64) {
      let id = self.id(id);
      self.page().canvas(&id).expect("a canvas").size(400.0)
   }

   /// Lets time pass until something is so.
   pub fn wait(&mut self, mut is_so: impl FnMut(&Self) -> bool) {
      for _ in 0..LOOKS {
         self.now += FRAME;
         let now = self.now;
         self.page().tick(now);

         if is_so(self) {
            return;
         }

         std::thread::sleep(Duration::from_millis(1));
      }

      panic!("it never came: {}", self.window.status());
   }

   /// The manifest as it is now, saved or not.
   pub fn manifest(&self) -> Json {
      let game = self.window.game().expect("a game is open");
      let path = game.named_file(PAGE).expect("the game names a manifest");
      let document = game.workspace().find(&path).expect("the manifest is open");

      document.data().clone()
   }

   /// The structure as it is now, saved or not.
   pub fn structure(&self) -> Json {
      let game = self.window.game().expect("a game is open");
      let path = game.folder().expect("a folder").join("data/structure.json");
      let document = game.workspace().find(&path).expect("the structure is open");
      document.data().clone()
   }

   /// An entry of a list of the content.
   pub fn entry(&self, list: &str, name: &str) -> Json {
      let manifest = self.manifest();
      let entries = manifest.list(list).expect("a list");
      let found = entries.iter().find(|entry| entry.text("name") == Some(name));
      found.unwrap_or_else(|| panic!("no {list} {name}")).clone()
   }

   /// The names of a list of the content.
   pub fn names(&self, list: &str) -> Vec<String> {
      let manifest = self.manifest();
      let entries = manifest.list(list).expect("a list");
      let names = entries.iter().map(|entry| entry.text("name").unwrap_or_default());
      names.map(str::to_string).collect()
   }

   /// Lets the battle data compile, and gives what the panel says about it.
   pub fn compiled(&mut self) -> String {
      self.wait(|desk| !desk.window.page().is_some_and(Page::is_moving));
      self
         .window
         .page()
         .expect("a page")
         .form()
         .find("battle.compiled")
         .expect("a line")
         .label
         .clone()
   }
}

/// A game with the engine's starter data; gives its project file.
#[allow(dead_code)]
pub fn starter_game(place: &Place) -> PathBuf {
   engine_game(place, "samples/starter")
}

/// A game with the battle data of a folder of the engine; gives its project file.
#[allow(dead_code)]
pub fn engine_game(place: &Place, folder: &str) -> PathBuf {
   engine_folder(place, folder, "data");
   place.write(
      "reference/project.json",
      r#"{"schema": "capsule.project/1", "battle": "data/battle.json"}"#,
   );
   place.file("reference/project.json")
}

/// A copy of a folder of the engine, as data that others read beside their own.
#[allow(dead_code)]
pub fn engine_folder(place: &Place, folder: &str, to: &str) {
   let source = studio_core::engine::root().expect("an engine").join(folder);
   copy(&source, &place.file(to));
}

#[allow(dead_code)]
fn copy(from: &Path, to: &Path) {
   std::fs::create_dir_all(to).expect("the folder is made");

   for entry in std::fs::read_dir(from).expect("the folder is there") {
      let entry = entry.expect("an entry");
      let target = to.join(entry.file_name());

      if entry.path().is_dir() {
         copy(&entry.path(), &target);
      } else {
         std::fs::copy(entry.path(), target).expect("the file is copied");
      }
   }
}
