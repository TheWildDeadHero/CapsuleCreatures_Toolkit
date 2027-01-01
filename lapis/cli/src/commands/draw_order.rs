//! `capsule-studio draw-order ...`: how a world sorts its sprites.

use studio_core::json::{Json, repr_text};
use studio_core::worlds::draw_order::{self, Sprite};
use studio_core::{Outcome, refuse};

use super::world::{edit_file, open};
use crate::parser::{Arguments, Parser, whole_number};

/// Status of a command that went through.
const DONE: u8 = 0;

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("draw-order", "the world's object draw order rule");
   group.argument("world");
   group.commands_named("ACTION");
   group
      .command("show", "the rule (the default when the world states none)")
      .run(|given| {
         print_rule(&open(given)?.file().data());
         Ok(DONE)
      });

   let command = group.command("set", "one field: bias, row_pixels, rows, row_step, add or wrap");
   command.argument("field");
   command.argument("value").whole();
   command.run(|given| {
      let field = given.text("field");

      if field == draw_order::BASE_KEY {
         refuse!("set one elevation's base with `draw-order WORLD base ELEVATION VALUE`");
      }

      edit(given, |world| {
         draw_order::set(world, field, given.whole("value").into())
      })
   });

   let command = group.command("base", "one elevation's base");
   command.argument("elevation").whole();
   command.argument("value").whole();
   command.run(|given| {
      edit(given, |world| {
         draw_order::set_base(world, given.whole("elevation"), given.whole("value"))
      })
   });
   group
      .command("reset", "remove the rule (the default applies)")
      .run(|given| {
         edit(given, |world| {
            draw_order::reset(world);
            Ok(())
         })
      });

   let command = group.command(
      "preview",
      "sprites BOTTOM:ELEVATION ... front to back with their sort keys",
   );
   command
      .argument("sprites")
      .some()
      .help("e.g. 96:3 112:4 (bottom edge on screen, pixels : elevation)");
   command.run(preview);
}

fn print_rule(world: &Json) {
   draw_order::lines(world)
      .iter()
      .for_each(|line| println!("{line}"));
}

fn edit(given: &Arguments, change: impl FnOnce(&mut Json) -> Outcome<()>) -> Outcome<u8> {
   const LABEL: &str = "Draw order";
   let world = edit_file(given, LABEL, |_, file| file.edit(LABEL, change))?;
   print_rule(&world.file().data());
   Ok(DONE)
}

/// "96:3" as a lower edge and an elevation.
fn sprite_place(text: &str) -> Outcome<(i64, i64)> {
   let place = text
      .split_once(':')
      .and_then(|(bottom, elevation)| Some((whole_number(bottom)?, whole_number(elevation)?)));

   match place {
      Some(place) => Ok(place),
      None => refuse!("a sprite looks like 1:2, got {}", repr_text(text)),
   }
}

fn preview(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let data = world.file().data();
   let places = given
      .list("sprites")
      .iter()
      .map(|text| sprite_place(text))
      .collect::<Outcome<Vec<_>>>()?;
   let rule = draw_order::compiled(&draw_order::rule(&data))?;
   let mut sprites: Vec<Sprite> = places
      .into_iter()
      .enumerate()
      .map(|(i, (bottom, elevation))| Sprite::new(&data, &rule, format!("sprite {i}"), bottom, elevation))
      .collect();
   draw_order::sort(&mut sprites);

   for (i, sprite) in sprites.iter().enumerate() {
      let place = if i == 0 { "front" } else { "behind" };
      println!(
         "{place}: {} (bottom {}, elevation {}): priority {}, sub-priority {}, key {}",
         sprite.name,
         sprite.bottom,
         sprite.elevation,
         sprite.priority,
         sprite.place,
         sprite.key()
      );
   }

   Ok(DONE)
}
