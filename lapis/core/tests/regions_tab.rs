//! The World page's Regions tab, and the map list by the world's tree.

mod common;

use common::{Place, has_engine, small_world};
use studio_core::json::Json;
use studio_core::studio::{Element, Input, Page, StudioWindow, accepted};
use studio_core::worlds::regions::{self, LevelKind};

/// Between a tab's name and an element's.
const TAB_MARK: char = '\u{1D}';

/// Between a row's kind and its name.
const KIND_MARK: char = '\u{1F}';

struct Desk {
   window: StudioWindow,
   tab: &'static str,
}

impl Desk {
   fn open(place: &Place, tab: &'static str) -> Self {
      let mut window = StudioWindow::new();
      window.open(&place.file("world.json"));
      let mut desk = Self { window, tab };
      let value = format!("tab{TAB_MARK}{tab}");
      desk.page().input("tabs", Input::Value(value));
      desk
   }

   fn page(&mut self) -> &mut (dyn Page + 'static) {
      self.window.page_mut().expect("a page is open")
   }

   fn element(&self, id: &str) -> Element {
      let form = self.window.page().expect("a page is open").form();
      let full = format!("{}{TAB_MARK}{id}", self.tab);
      form
         .find(&full)
         .unwrap_or_else(|| panic!("no element {id}"))
         .clone()
   }

   fn input(&mut self, id: &str, input: Input) {
      let id = format!("{}{TAB_MARK}{id}", self.tab);
      self.page().input(&id, input);
   }

   fn press(&mut self, id: &str) {
      self.input(id, Input::Press);
   }

   fn set(&mut self, id: &str, value: &str) {
      self.input(id, Input::Value(value.to_string()));
   }

   fn choose(&mut self, kind: &str, name: &str) {
      self.set("tree", &format!("{kind}{KIND_MARK}{name}"));
   }

   fn name(&mut self, name: &str) {
      let ask = self.window.take_ask().expect("a question is asked");
      self.window.answer(&ask.id, &accepted([("name", name)]));
   }

   fn world(&self) -> Json {
      let world = self.window.game().and_then(|game| game.world());
      world.expect("a world is open").file().data().clone()
   }

   /// A rule's value and where it comes from.
   fn rule(&self, table: &str, rule: &str) -> (String, String) {
      let table = self.element(table);
      let row = table
         .rows
         .iter()
         .find(|row| row.key == rule)
         .expect("the rule is listed");
      let [.., value, source] = row.cells.as_slice() else {
         panic!("a rule has a value and a source");
      };
      (value.clone(), source.clone())
   }
}

/// The small world with a world "land" of a region "north": the subregions "town" with both maps, and "wood".
fn world_with_tree() -> Place {
   let place = small_world();
   let mut world = place.read("world.json");
   regions::add_level(&mut world, LevelKind::World, "land", None).expect("a world");
   regions::add_level(&mut world, LevelKind::Region, "north", Some("land")).expect("a region");

   for name in ["town", "wood"] {
      regions::add_level(&mut world, LevelKind::Subregion, name, Some("north")).expect("a subregion");
   }

   for map in ["field", "house"] {
      regions::move_map(&mut world, map, "town", None).expect("the map moves");
   }

   place.write("world.json", &studio_core::json::format_flat(&world));
   place
}

#[test]
fn builds_a_tree_and_moves_maps() {
   let mut desk = Desk::open(&small_world(), "regions");
   assert!(
      desk
         .element("heading")
         .label
         .starts_with("This world has no worlds tree.")
   );
   desk.press("add_region");
   assert_eq!(
      desk.window.status(),
      "Add region: no world to put it in (add one first) is chosen"
   );
   desk.press("from_groups");
   assert_eq!(desk.element("tree").rows.len(), 5);
   desk.choose("region", "other");
   desk.press("add_subregion");
   desk.name("grotto");
   assert_eq!(desk.element("tree").value, format!("subregion{KIND_MARK}grotto"));
   desk.choose("map", "house");
   desk.set("target", "grotto");
   desk.press("move");
   assert_eq!(
      regions::subregion_of(&desk.world(), "house").as_deref(),
      Some("grotto")
   );
   desk.choose("subregion", "grotto");
   desk.press("remove");
   assert!(desk.window.status().starts_with("Remove subregion: "));
   desk.window.take_ask();
   desk.press("rename");
   desk.name("deep");
   assert_eq!(
      regions::chain(&desk.world(), "house").expect("the map is in the tree")[2],
      "deep"
   );
   desk.window.command("edit.undo");
   assert_eq!(
      regions::subregion_of(&desk.world(), "house").as_deref(),
      Some("grotto")
   );
}

#[test]
fn sets_rules_and_shown_names() {
   if !has_engine() {
      return;
   }

   let mut desk = Desk::open(&world_with_tree(), "regions");
   desk.choose("region", "north");
   desk.set("rules", "darkness");
   desk.set("value", "2");
   desk.press("set_rule");
   assert_eq!(
      desk.rule("rules", "darkness"),
      ("2".to_string(), "here".to_string())
   );
   assert_eq!(desk.element("value").value, "2");
   desk.choose("subregion", "town");
   assert_eq!(desk.rule("rules", "darkness").1, "region 'north'");
   desk.choose("map", "field");
   assert_eq!(desk.rule("rules", "darkness").0, "2");
   assert!(!desk.element("value").enabled);

   desk.choose("subregion", "town");
   desk.set("label", "Home");
   desk.press("set_label");
   desk.choose("subregion", "wood");
   desk.set("label", "Home");
   desk.press("set_label");
   assert!(!desk.element("problem").label.is_empty());
   assert_eq!(desk.element("label").value, "");
   desk.set("duplicates", "true");
   desk.set("label", "Home");
   desk.press("set_label");
   let world = desk.world();
   let wood = regions::find(&world, LevelKind::Subregion, "wood").expect("the subregion is there");
   assert_eq!(regions::label_of(wood), Some("Home"));
}

#[test]
fn a_map_gives_itself_advanced_rules() {
   if !has_engine() {
      return;
   }

   let mut desk = Desk::open(&world_with_tree(), "regions");
   desk.choose("map", "field");
   desk.set("map_rules", "flight_menu");
   desk.set("map_value", "subregion");
   desk.press("set_map_rule");
   let set = ("\"subregion\"".to_string(), "map".to_string());
   assert_eq!(desk.rule("map_rules", "flight_menu"), set);
   desk.set("map_value", "galaxy");
   desk.press("set_map_rule");
   assert_eq!(desk.rule("map_rules", "flight_menu"), set);
   assert!(!desk.element("problem").label.is_empty());
   desk.press("clear_map_rule");
   assert_eq!(desk.rule("map_rules", "flight_menu").0, "-");
   desk.window.command("edit.undo");
   assert_eq!(desk.rule("map_rules", "flight_menu"), set);
}

#[test]
fn the_map_list_follows_the_tree() {
   let mut desk = Desk::open(&world_with_tree(), "map");
   let texts: Vec<String> = desk
      .element("maps")
      .rows
      .iter()
      .map(|row| row.cells[0].clone())
      .collect();
   let wanted = [
      "land (world)",
      "north (region)",
      "town (subregion)",
      "field",
      "house",
      "wood (subregion)",
   ];
   assert_eq!(texts, wanted);
   let key = |kind: &str, name: &str| format!("{kind}{KIND_MARK}{name}");
   desk.input(
      "maps",
      Input::DropRow(key("map", "house"), key("region", "north")),
   );
   assert_eq!(
      regions::subregion_of(&desk.world(), "house").as_deref(),
      Some("town")
   );
   desk.input(
      "maps",
      Input::DropRow(key("map", "house"), key("subregion", "wood")),
   );
   assert_eq!(
      regions::subregion_of(&desk.world(), "house").as_deref(),
      Some("wood")
   );
}
