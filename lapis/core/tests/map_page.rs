//! The map page: the list of maps in groups, layers, the border and what is said when nothing can be done.

mod common;

use common::{Place, small_world};
use studio_core::json::Json;
use studio_core::studio::maps::MapPage;
use studio_core::studio::{Button, Element, Game, GameRef, Input, Page, Pointer, Side, accepted};

/// Between the names of a row's key.
const PATH_MARK: char = '\u{1F}';

/// Pixels per cell of the border's canvas.
const BORDER_CELL: f64 = 32.0;

struct Desk {
   _place: Place,
   game: GameRef,
   page: MapPage,
}

impl Desk {
   fn new() -> Self {
      let place = small_world();
      let game = Game::open(&place.file("world.json")).expect("the world opens");
      let page = MapPage::new(&game, game.world().expect("a world"));
      Self {
         _place: place,
         game,
         page,
      }
   }

   fn set(&mut self, id: &str, value: &str) {
      self.page.input(id, Input::Value(value.to_string()));
   }

   fn press(&mut self, id: &str) {
      self.page.input(id, Input::Press);
   }

   fn answer(&mut self, name: &str) {
      let ask = self.page.take_ask().expect("a question");
      self.page.answer(&ask.id, &accepted([("name", name)]));
   }

   fn choose(&mut self, row: &str, item: &str) {
      self.page.menu_chosen("maps", Some(row), item);
   }

   fn drop_row(&mut self, moved: &str, onto: &str) {
      let input = Input::DropRow(moved.to_string(), onto.to_string());
      self.page.input("maps", input);
   }

   fn status(&mut self) -> String {
      self.page.take_status().unwrap_or_default()
   }

   fn element(&self, id: &str) -> Element {
      let form = self.page.form();
      form.find(id).unwrap_or_else(|| panic!("no element {id}")).clone()
   }

   /// The list's rows, indented by depth, with "+" before a closed group.
   fn rows(&self) -> Vec<String> {
      let line = |row: &studio_core::studio::Row| {
         let closed = if row.is_group && !row.open { "+" } else { "" };
         format!("{}{closed}{}", " ".repeat(row.depth), row.cells[0])
      };
      self.element("maps").rows.iter().map(line).collect()
   }

   fn map(&self) -> Json {
      let world = self.game.world().expect("a world");
      world.map("field").expect("the map").data().clone()
   }
}

fn group(path: &[&str]) -> String {
   format!("group{PATH_MARK}{}", path.join(&PATH_MARK.to_string()))
}

fn map(name: &str) -> String {
   format!("map{PATH_MARK}{name}")
}

#[test]
fn groups_are_made_moved_renamed_and_removed() {
   let mut desk = Desk::new();

   for name in ["towns", "caves"] {
      desk.page.menu_chosen("maps", None, "new_group");
      desk.answer(name);
   }

   desk.drop_row(&map("house"), &group(&["towns"]));
   desk.drop_row(&map("field"), &map("house"));
   assert_eq!(desk.rows(), ["towns", " field", " house", "caves"]);

   desk.drop_row(&map("field"), &map("house"));
   assert_eq!(desk.rows(), ["towns", " house", " field", "caves"]);
   desk.choose(&map("field"), "move_up");
   assert_eq!(desk.rows(), ["towns", " field", " house", "caves"]);

   desk.drop_row(&group(&["towns"]), &group(&["caves"]));
   desk
      .page
      .input("maps", Input::OpenRow(group(&["caves", "towns"]), false));
   desk.choose(&group(&["caves"]), "rename_group");
   desk.answer("dungeons");
   assert_eq!(desk.rows(), ["dungeons", " +towns", "  field", "  house"]);

   desk.drop_row(&group(&["dungeons"]), &group(&["dungeons", "towns"]));
   assert_eq!(desk.status(), "Move group: a group cannot go inside itself");
   let told = desk.page.take_ask().expect("the refusal is told");
   assert_eq!(told.title, "Move group");

   desk.choose(&map("house"), "take_out");
   desk.choose(&group(&["dungeons"]), "remove_group");
   assert_eq!(desk.rows(), ["towns", " field", "house"]);
   desk.page.undo();
   assert_eq!(desk.rows()[0], "dungeons");
}

#[test]
fn groups_change_places() {
   let mut desk = Desk::new();

   for name in ["a", "b", "c"] {
      desk.page.menu_chosen("maps", None, "new_group");
      desk.answer(name);
   }

   let labels = |row: &str, desk: &Desk| -> Vec<String> {
      let menu = desk.page.row_menu("maps", Some(row));
      menu.into_iter().map(|item| item.label).collect()
   };
   assert!(labels(&group(&["b"]), &desk).contains(&"Remove group (keeps its maps)".to_string()));
   desk.choose(&group(&["b"]), "move_down");
   assert_eq!(desk.rows()[..3], ["a", "c", "b"]);
   desk.choose(&group(&["b"]), "move_up");
   assert_eq!(desk.rows()[..3], ["a", "b", "c"]);
}

#[test]
fn layers_say_why_nothing_happens() {
   let mut desk = Desk::new();
   desk.set("layers", "attributes");
   desk.press("remove_layer");
   assert_eq!(desk.status(), "Pick a tile layer (not Attributes) to remove");

   for _ in 0..3 {
      desk.press("add_layer");
      let ask = desk.page.take_ask().expect("the backgrounds are offered");
      let bg = ask.elements[0].value.clone();
      desk.page.answer(&ask.id, &accepted([("bg", bg.as_str())]));
   }

   desk.press("add_layer");
   assert_eq!(desk.status(), "The map already uses all four backgrounds");
   desk.set("layer_bg", "2");
   assert_eq!(desk.status(), "BG2 already holds another layer of this map");
}

#[test]
fn the_border_takes_a_whole_stamp() {
   let mut desk = Desk::new();
   desk.set("border_w", "2");
   desk.set("border_h", "1");
   desk.set("border_h", "1");
   let border = desk.page.canvas("border").expect("the border");
   border.pointer(Pointer::Press(Button::Left, 1.0, 1.0));
   border.pointer(Pointer::Move(BORDER_CELL + 1.0, 1.0));
   border.pointer(Pointer::Release);
   let data = desk.map();
   let border = data.get("border").expect("a border");
   let zero = || Json::from(0);
   let pattern = Json::array([zero(), zero()]);
   assert_eq!(border.get("layers"), Some(&Json::array([pattern])));

   desk.press("trim");
   assert_eq!(desk.status(), "Remove empty chunks: nothing to change");
}

#[test]
fn drops_between_rows_set_the_order() {
   let mut desk = Desk::new();

   for name in ["a", "b", "c"] {
      desk.page.menu_chosen("maps", None, "new_group");
      desk.answer(name);
   }

   let drop = |desk: &mut Desk, moved: &str, other: &str, side: Side| {
      let input = Input::DropBeside(moved.to_string(), other.to_string(), side);
      desk.page.input("maps", input);
      desk.rows()
   };
   let (a, b, c) = (group(&["a"]), group(&["b"]), group(&["c"]));
   let (field, house) = (map("field"), map("house"));
   assert_eq!(drop(&mut desk, &a, &c, Side::Above)[..3], ["b", "a", "c"]);
   assert_eq!(drop(&mut desk, &b, &c, Side::Below)[..3], ["a", "c", "b"]);
   assert_eq!(drop(&mut desk, &b, &b, Side::Below)[..3], ["a", "c", "b"]);

   // Beside a group a map goes into what holds the group; beside a map it gets that map's place.
   desk.drop_row(&field, &a);
   desk.drop_row(&house, &a);
   assert_eq!(desk.rows(), ["a", " field", " house", "c", "b"]);
   assert_eq!(
      drop(&mut desk, &house, &field, Side::Above)[..3],
      ["a", " house", " field"]
   );
   assert_eq!(
      drop(&mut desk, &house, &field, Side::Below)[..3],
      ["a", " field", " house"]
   );
   assert_eq!(
      drop(&mut desk, &field, &c, Side::Above),
      ["a", " house", "c", "b", "field"]
   );
   assert_eq!(
      drop(&mut desk, &b, &house, Side::Above),
      ["a", " b", " house", "c", "field"]
   );
}

#[test]
fn every_attribute_keeps_its_own_value() {
   let mut desk = Desk::new();
   desk.set("layers", "attributes");
   desk.set("field", "elevation");
   desk.set("field_value", "9");
   desk.set("field", "encounter");
   assert_eq!(desk.element("field_encounter").value, "1");
   assert!(!desk.element("field_value").enabled);
   desk.set("field", "elevation");
   assert_eq!(desk.element("field_value").value, "9");
   desk.set("field", "collision");
   assert_eq!(desk.element("field_value").value, "3");
}

#[test]
fn the_palette_takes_shift_and_arrow_keys() {
   let mut desk = Desk::new();
   let names: Vec<String> = {
      let canvas = desk.page.canvas("palette").expect("the palette");
      canvas.size(400.0);
      canvas.pointer(Pointer::Press(Button::Left, 5.0, 5.0));
      canvas.pointer(Pointer::Release);
      vec![desk.element("stamp").label]
   };
   let canvas = desk.page.canvas("palette").expect("the palette");
   canvas.size(400.0);
   canvas.take_wanted();
   assert!(canvas.key("Right"));
   let wanted = canvas
      .take_wanted()
      .expect("the next metatile is brought into view");
   assert!(wanted.x > 5.0 && canvas.take_wanted().is_none());
   let second = desk.element("stamp").label;
   assert_ne!(names[0], second);

   let canvas = desk.page.canvas("palette").expect("the palette");
   canvas.size(400.0);
   canvas.hold_shift(true);
   canvas.pointer(Pointer::Press(Button::Left, 5.0, 5.0));
   canvas.pointer(Pointer::Release);
   assert_eq!(desk.element("stamp").label, "2 x 1 metatiles");
}
