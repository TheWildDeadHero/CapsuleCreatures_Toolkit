//! What the Studio shows of an open game: its pages, their files and names, the window's title, and what happens
//! with files opened without their game.

mod common;

use std::path::Path;

use common::{Place, engine_apps, has_engine};
use studio_core::studio::launch::Launch;
use studio_core::studio::{Answer, Element, Kind, StudioWindow};

const MAP_GAME: &str = "apps/sandbox_map/reference/project.json";
const BATTLE_GAME: &str = "apps/starter_battle/reference/project.json";

fn open(place: &Place, file: &str) -> StudioWindow {
   let mut window = StudioWindow::new();
   window.open(&place.file(file));
   window
}

fn front(window: &StudioWindow) -> String {
   window.pages()[window.current()].id().to_string()
}

fn show(window: &mut StudioWindow, id: &str) {
   let at = window.pages().iter().position(|page| page.id() == id);
   window.show_page(at.unwrap_or_else(|| panic!("no page {id}")));
}

fn label(window: &StudioWindow, id: &str) -> (String, String) {
   let at = window.pages().iter().position(|page| page.id() == id);
   let label = window.page_label(at.expect("the page")).expect("a label");
   (label.title, label.tip)
}

fn tabs(window: &StudioWindow) -> Vec<String> {
   fn of(element: &Element) -> Option<&Element> {
      let own = (element.kind == Kind::Tabs).then_some(element);
      own.or_else(|| element.children.iter().find_map(of))
   }

   let form = window.page().expect("a page").form();
   let tabs = of(&form).expect("tabs").children.iter();
   tabs.map(|tab| tab.label.clone()).collect()
}

fn told(window: &mut StudioWindow) -> String {
   let ask = window.take_ask();
   ask.map(|ask| ask.elements[0].label.clone()).unwrap_or_default()
}

#[test]
fn a_game_opens_each_file_on_its_page() {
   if !has_engine() {
      return;
   }

   let place = engine_apps(&["sandbox_map"]);
   let mut window = open(&place, MAP_GAME);
   assert_eq!(front(&window), "world");
   assert_eq!(window.title(), "sandbox_map - World - CapsuleCreatures Studio");
   assert_eq!(
      tabs(&window),
      [
         "Map",
         "Tileset",
         "Levels",
         "Movement modes",
         "Field",
         "Behaviors",
         "Doors and draw order",
         "Interactions",
         "Regions",
         "Bestiary",
         "Encounters",
         "Events",
         "Locations",
         "Objects",
         "Override sets"
      ]
   );
   let game = window.game().expect("the game").clone();
   let named = |key: &str| {
      game
         .named_file(key)
         .expect("a name")
         .canonicalize()
         .expect("a file")
   };

   for (page, key) in [("assets", "assets"), ("scripts", "scripts")] {
      let at = window.pages().iter().position(|own| own.id() == page);
      let file = window.pages()[at.expect("the page")].file();
      assert_eq!(file, Some(named(key)), "{page}");
   }

   let own = |name: &str, tip: &str| (name.to_string(), tip.to_string());
   assert_eq!(label(&window, "world"), own("World", "data/world.json"));
   assert_eq!(
      label(&window, "project"),
      own("Project", "reference/project.json")
   );
   show(&mut window, "scripts");
   assert_eq!(window.title(), "sandbox_map - Scripts - CapsuleCreatures Studio");
   assert!(window.menus().iter().any(|menu| menu.label == "Script"));

   // A change shows in the list and the title, and closing names its file.
   let project = game.project().expect("a project").clone();
   let change = project.edit("Name", |data| {
      data.set("name", "other");
      Ok(())
   });
   change.expect("a change");
   assert_eq!(label(&window, "project").0, "Project *");
   assert_eq!(window.title(), "other - Scripts * - CapsuleCreatures Studio");
   window.request_close();
   let ask = window.take_ask().expect("what to do");
   assert_eq!(
      ask.elements[0].label,
      format!(
         "These files have unsaved changes:\n\n{}",
         place.file(MAP_GAME).display()
      )
   );
   window.answer(&ask.id, &Answer::Cancel);
   assert!(!window.is_closed());
   window.request_close();
   let ask = window.take_ask().expect("what to do");
   window.answer(&ask.id, &Answer::Other);
   assert!(window.is_closed());
}

#[test]
fn another_game_takes_the_pages_over() {
   if !has_engine() {
      return;
   }

   let place = engine_apps(&["sandbox_map", "starter_battle"]);
   let mut window = open(&place, MAP_GAME);
   let old = std::rc::Rc::downgrade(window.game().expect("the game"));
   window.open(&place.file(BATTLE_GAME));
   assert!(old.upgrade().is_none(), "nothing keeps the first game");
   assert!(
      window.title().starts_with("starter_battle - "),
      "{}",
      window.title()
   );
   assert_eq!(label(&window, "world").1, "nothing open");
   assert!(window.game().expect("the game").world().is_none());
   let battle = window.pages().iter().find(|page| page.id() == "battle");
   assert_eq!(
      battle.and_then(|page| page.file()),
      Some(place.file("samples/starter/battle.json"))
   );

   // A world that is damaged stays away; the other files open.
   for damaged in [r#"{"schema": "capsule.world/1", "maps": 3}"#, "{"] {
      let _ = told(&mut window);
      place.write("apps/sandbox_map/data/world.json", damaged);
      window.open(&place.file(MAP_GAME));
      let text = told(&mut window);
      assert!(
         text.contains("World:") && text.contains("did not open"),
         "{text} {}",
         window.status()
      );
      assert_eq!(label(&window, "world").1, "nothing open");
      assert_eq!(label(&window, "scripts").1, "data/scripts/scripts.json");
   }
}

#[test]
fn a_file_opens_without_its_game() {
   if !has_engine() {
      return;
   }

   let place = engine_apps(&["sandbox_map"]);

   for (file, page) in [
      ("apps/sandbox_map/data/world.json", "world"),
      ("apps/sandbox_map/data/scripts/scripts.json", "scripts"),
      ("samples/starter/battle.json", "battle"),
   ] {
      let window = open(&place, file);
      assert_eq!(front(&window), page, "{file}");
      let path = place.file(file).display().to_string();
      assert_eq!(label(&window, page).1, path);
      let name = Path::new(file).file_name().expect("a name").to_string_lossy();
      assert!(window.title().starts_with(&format!("{name} - ")));
   }

   let mut window = open(&place, "samples/starter/structure.json");
   assert!(window.game().is_none());
   assert!(
      window.status().contains("is neither a game"),
      "{}",
      window.status()
   );
}

#[test]
fn the_pages_show_without_a_game() {
   if !has_engine() {
      return;
   }

   let mut window = StudioWindow::new();
   window.command("file.nothing");
   assert!(window.pages().len() > 1);
   assert_eq!(window.title(), "World - CapsuleCreatures Studio");

   for at in 0..window.pages().len() {
      window.show_page(at);
      assert!(window.page().is_some_and(|page| !page.form().children.is_empty()));
      assert_eq!(window.page_label(at).expect("a label").tip, "nothing open");
   }

   assert!(!window.is_dirty());
}

#[test]
fn the_command_line_names_a_page_and_a_panel() {
   if !has_engine() {
      return;
   }

   let place = engine_apps(&["sandbox_map", "starter_battle"]);
   let with = |file: Option<&str>, page: Option<&str>, panel: Option<&str>| {
      let mut window = StudioWindow::new();
      window.launch(&Launch {
         file: file.map(|file| place.file(file)),
         page: page.map(str::to_string),
         panel: panel.map(str::to_string),
      });
      window
   };
   let window = with(Some(MAP_GAME), Some("scripts"), None);
   assert_eq!(front(&window), "scripts");
   // A game's folder will do, and a panel is looked for on every page.
   let window = with(Some("apps/sandbox_map"), None, Some("gba_memory"));
   assert_eq!(front(&window), "project");
   let mut window = with(Some(MAP_GAME), None, Some("encounters"));
   assert_eq!(front(&window), "world");
   assert!(!window.status().starts_with("No "));
   let window = with(Some(MAP_GAME), None, Some("fonts"));
   assert_eq!(front(&window), "assets");
   let window = with(Some("apps/starter_battle"), None, Some("species"));
   assert_eq!(front(&window), "battle");
   let window = with(None, Some("battle"), None);
   assert_eq!(front(&window), "battle");
   let mut window = with(Some(MAP_GAME), None, Some("sky"));
   assert_eq!(window.status(), "No sky panel here");
   assert!(with(None, None, None).pages().is_empty());
}
