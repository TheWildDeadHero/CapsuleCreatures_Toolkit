//! The Assets page's tab for sprites.

#[path = "common/assets_desk.rs"]
mod assets_desk;
mod common;

use assets_desk::{AssetsDesk, asset_game, engine_game};
use common::{Place, has_engine};
use studio_core::compilers::{PixelImage, png_file};
use studio_core::studio::KEY_MARK;

const EMPTY: &str = r#"{"schema": "capsule.assets/1", "assets": []}"#;

/// Writes a square of a color.
fn write_square(place: &Place, name: &str, color: [u8; 3]) -> String {
   let mut image = PixelImage::new(16, 16);

   for at in 0..64 {
      image.set(at % 8, at / 8, color);
   }

   let file = place.file(name);
   png_file::write(&file, &image).expect("the picture is written");
   file.to_string_lossy().into_owned()
}

/// The first animation's steps.
fn steps(desk: &AssetsDesk, key: &str) -> Vec<(i64, String)> {
   let element = desk.element("steps");
   assert_eq!(desk.element("sprites").value, key);
   let cells = element.rows.iter().map(|row| row.cells.clone());
   cells
      .map(|cells| (cells[1].parse().expect("a duration"), cells[3].clone()))
      .collect()
}

#[test]
fn a_sprite_comes_from_numbered_images() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = asset_game(&place, EMPTY);
   let first = write_square(&place, "red_man1.png", [255, 0, 0]);
   let second = write_square(&place, "red_man2.png", [0, 255, 0]);
   write_square(&place, "red_man10.png", [0, 0, 255]);
   let mut desk = AssetsDesk::open(&game, "animation");
   desk.press("from_images");
   desk.answer([("path", &format!("{second}{KEY_MARK}{first}"))]);
   let ask = desk.window.take_ask().expect("how they are imported");
   assert_eq!(ask.title, "Import 2 images");
   assert_eq!(ask.elements[0].value, "sprite:RED MAN");
   let filled = studio_core::studio::accepted([("transparency", "color"), ("duration", "60")]);
   let follows = desk.window.ask_follows(&ask.id, &filled);
   assert!(follows[0].enabled);
   assert_eq!(follows[1].label, "= 1005 ms");
   let options = [
      ("key", "sprite:RED MAN"),
      ("size", "16 x 16"),
      ("fit", "center"),
      ("transparency", "alpha"),
      ("duration", "5"),
   ];
   desk
      .window
      .answer(&ask.id, &studio_core::studio::accepted(options));
   let key = "sprite:RED MAN";
   assert_eq!(steps(&desk, key), [(5, "none".into()), (5, "none".into())]);
   assert!(desk.said("budget").starts_with("2 frames, 8/"));

   desk.set("steps", "1");
   desk.press("duplicate");
   assert_eq!(desk.element("steps").value, "2");
   desk.edit("steps", "2", 3, "both");
   desk.edit("steps", "2", 1, "9");
   assert_eq!(steps(&desk, key)[2], (9, "both".into()));
   desk.edit("steps", "2", 1, "0");
   assert_eq!(desk.window.status(), "Durations are 1-255 display frames");
   desk.press("up");
   assert_eq!(desk.element("steps").value, "1");
   desk.set("steps", "0\u{1E}1");
   desk.set("duration", "3");
   desk.press("apply_duration");
   desk.set("steps", "1");
   assert_eq!(desk.element("steps").value, "1");
   desk.press("remove");
   assert_eq!(steps(&desk, key).len(), 2);
   desk.page().undo();
   assert_eq!(steps(&desk, key).len(), 3);

   desk.set("has_steps", "true");
   desk.set("step.1", "7");
   let table = desk.asset(key).entries("steps").to_vec();
   assert_eq!(table[1].as_integer(), Some(7));
   desk.set("stream", "true");
   assert!(desk.said("budget").ends_with("(streamed: one frame)"));

   desk.press("add_animation");
   assert_eq!(desk.element("animation").value, "1");
   desk.set("loop", "false");
   desk.press("play");
   desk.wait(|desk| desk.said("position").contains("/11"));
   assert_eq!(desk.element("play").label, "Pause");
   desk.page().hidden();
   assert_eq!(desk.element("play").label, "Play");
   desk.press("remove_animation");
   assert_eq!(desk.element("animation").value, "0");

   desk.set("steps", "0");
   desk.press("replace_image");
   desk.answer([("path", place.file("missing.png").to_str().expect("a path"))]);
   assert!(desk.told().expect("a message").contains("not an image"));
   desk.press("rename");
   desk.answer([("key", "sprite:MAN")]);
   desk.press("delete");
   assert!(desk.keys().is_empty());
}

#[test]
fn a_direction_grid_is_changed() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = asset_game(&place, EMPTY);
   let mut desk = AssetsDesk::open(&game, "animation");
   desk.press("new_grid");
   desk.answer([("key", "sprite:GUIDE")]);
   assert!(
      desk.said("grid.state").starts_with("ROM saved: "),
      "{}",
      desk.said("grid.state")
   );
   let count = desk.rows("grid.rows").len();
   assert!(
      desk
         .element("grid.rows")
         .rows
         .iter()
         .all(|row| row.picture.is_some())
   );
   desk.set("grid.rows", "0");
   assert_eq!(desk.element("grid.rows").value, "0");
   desk.press("grid.add_row");
   desk.answer([("name", "wave")]);
   assert_eq!(desk.rows("grid.rows").len(), count + 1);
   desk.press("grid.down");
   assert_eq!(desk.element("grid.rows").value, "1");
   desk.set("grid.rows", &count.to_string());
   desk.press("grid.rename_row");
   desk.answer([("name", "hello")]);
   assert_eq!(desk.rows("grid.rows")[count], "hello");

   desk.press("grid.add_animation");
   desk.set("grid.animation.rows", "hello, stand");
   desk.set("grid.animation.per_row", "true");
   desk.set("grid.animation.durations", "4, x");
   assert!(desk.window.status().starts_with("Durations are numbers"));
   desk.set("grid.animation.durations", "4");
   desk.set("grid.animation.direction", "left");
   desk.set("grid.animation.loop", "false");
   let row = desk.rows("grid.animations").pop().expect("an animation");
   assert_eq!(row, "2: hello stand (durations [4, 1], left)");
   desk.press("grid.play");
   assert!(desk.page().is_moving());
   desk.set("grid.mirror", "false");
   desk.press("grid.remove_animation");
   assert_eq!(desk.rows("grid.animations").len(), 2);
   desk.press("grid.remove_row");
   assert_eq!(desk.rows("grid.rows").len(), count);
}

#[test]
fn the_starter_sprites_are_shown() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = engine_game(&place, "samples/starter");
   let mut desk = AssetsDesk::open(&game, "animation");

   for key in desk.rows("sprites") {
      desk.set("sprites", &key);
      assert!(!desk.has("problem"), "{key}: {}", desk.said("problem"));
   }
}
