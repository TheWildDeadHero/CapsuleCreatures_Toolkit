//! New games, samples, games with files that do not open, and data files.

mod common;

use common::{Place, has_engine};
use studio_core::json;
use studio_core::studio::{AskKind, Input, Page, StudioWindow};

fn input(window: &mut StudioWindow, id: &str, input: Input) {
   let page = window.page_mut().expect("a page");
   assert!(
      page.form().find(id).is_some_and(|element| element.enabled),
      "{id}"
   );
   page.input(id, input);
   window.follow_wishes();
}

fn set(window: &mut StudioWindow, id: &str, value: &str) {
   input(window, id, Input::Value(value.to_string()));
}

fn front(window: &StudioWindow) -> String {
   window.page().map(Page::id).unwrap_or_default().to_string()
}

#[test]
fn a_new_game_opens_on_its_start_map() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut window = StudioWindow::new();
   window.command("file.new");
   assert_eq!(front(&window), "new_game");
   input(&mut window, "create", Input::Press);
   let form = window.page().expect("the form").form();
   assert_eq!(form.find("message").expect("a refusal").label, "name the folder");

   // The folder can be picked.
   input(&mut window, "browse", Input::Press);
   let ask = window.take_ask().expect("which folder");
   assert_eq!(ask.kind, AskKind::Folder);
   window.answer(&ask.id, &StudioWindow::path_answer(&place.file("mine")));
   set(&mut window, "name", "My Game");
   input(&mut window, "create", Input::Press);
   assert_eq!(front(&window), "world");
   let game = window.game().expect("the game").clone();
   assert_eq!(game.chosen_map().as_deref(), Some("start"));
   assert!(
      window
         .status()
         .starts_with("New game: the world starts on the map start")
   );
   assert!(place.file("mine/reference/project.json").is_file());

   // A folder that holds something is refused, and Cancel brings the page back.
   window.command("file.new");
   set(&mut window, "folder", &place.file("mine").to_string_lossy());
   input(&mut window, "create", Input::Press);
   assert_eq!(front(&window), "new_game");
   input(&mut window, "cancel", Input::Press);
   assert_eq!(front(&window), "world");
}

#[test]
fn samples_are_copied_and_opened() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut window = StudioWindow::new();
   window.command("file.sample");
   let list = window.page().expect("the form").form();
   let rows = list.find("list").expect("the samples").rows.clone();
   assert!(!rows.is_empty());

   for (at, row) in rows.iter().enumerate() {
      let folder = place.file(&format!("copy{at}"));
      window.command("file.sample");
      set(&mut window, "list", &row.key);
      set(&mut window, "folder", &folder.to_string_lossy());
      input(&mut window, "create", Input::Press);
      let has_world = window.game().expect("the copy").world().is_some();
      assert_eq!(front(&window), if has_world { "world" } else { "battle" });
      assert!(
         window
            .status()
            .starts_with(&format!("Open a sample: copied {}", row.cells[0]))
      );

      // The copy's own logic may use every effect item.
      if let Ok(manifest) = json::load(&folder.join("reference/exclude.json")) {
         let lists = ["effect_ops", "effect_refs", "effect_hooks"];
         assert!(lists.iter().all(|list| manifest.entries(list).is_empty()));
         assert!(!manifest.entries("modules").is_empty());
      }
   }
}

#[test]
fn a_game_opens_without_its_damaged_files() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   place.write(
      "reference/project.json",
      r#"{"schema": "capsule.project/1", "name": "demo", "maps": "data/world.json", "assets": "data/assets.json",
          "scripts": "data/scripts.json"}"#,
   );
   place.write("data/world.json", "{");
   place.write(
      "data/scripts.json",
      r#"{"schema": "capsule.scripts/1", "modules": []}"#,
   );
   let mut window = StudioWindow::new();
   window.open(&place.file("reference/project.json"));
   assert_eq!(front(&window), "scripts");
   let ask = window.take_ask().expect("what is wrong");
   let text = &ask.elements[0].label;
   assert!(
      text.contains("World: ") && text.contains("did not open"),
      "{text}"
   );
   assert!(
      text.contains("assets: ") && text.contains("assets.json does not exist"),
      "{text}"
   );
}

#[test]
fn data_files_show_beside_the_game() {
   let place = Place::new();
   place.write("story.json", r#"{"schema": "other/1", "parts": [1, 2]}"#);
   place.write("damaged.json", "{");
   let mut window = StudioWindow::new();
   window.command("file.data");
   let ask = window.take_ask().expect("which file");
   window.answer(&ask.id, &StudioWindow::path_answer(&place.file("damaged.json")));
   assert_eq!(window.take_ask().expect("a problem").title, "Open data file");
   window.show_data_file(&place.file("story.json"));
   assert_eq!(window.page().map(Page::title), Some("story.json (read-only)"));

   // It stays when a game opens, and goes with its Close button.
   place.write(
      "reference/project.json",
      r#"{"schema": "capsule.project/1", "name": "demo"}"#,
   );
   window.open(&place.file("reference/project.json"));
   assert_eq!(front(&window), "project");
   let pages = window.pages().len();
   window.command(&format!("go.{}", pages - 1));
   input(&mut window, "data.close", Input::Press);
   assert_eq!(window.pages().len(), pages - 1);
}

#[test]
fn the_start_page_opens_games() {
   let place = Place::new();
   place.write(
      "reference/project.json",
      r#"{"schema": "capsule.project/1", "name": "demo"}"#,
   );
   let game = place.file("reference/project.json");
   let mut window = StudioWindow::new();
   window.settings().remember_file(&game);
   window.command("file.new");
   input(&mut window, "cancel", Input::Press);
   assert_eq!(front(&window), "start");
   input(&mut window, "open_chosen", Input::Press);
   assert_eq!(window.game().expect("the game").file(), game);
}
