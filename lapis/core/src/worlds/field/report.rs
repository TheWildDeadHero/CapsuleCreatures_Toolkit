//! The world's field rules as lines of text.

use super::map_traits::MapTraits;
use super::names::{self, NameList};
use super::{check_movement, darkness, fade_rules, flight_points, levels, modes};
use crate::compilers::event_compiler::DIRECTIONS;
use crate::compilers::world::rules::{FADE_COLORS, is_truthy, plain_text};
use crate::json::Json;
use crate::worlds::World;

fn or_none(names: &[String]) -> String {
   or(names, "none")
}

fn or(names: &[String], nothing: &str) -> String {
   if names.is_empty() {
      nothing.to_string()
   } else {
      names.join(", ")
   }
}

fn name_text(name: Option<&Json>) -> String {
   name.map_or("None".to_string(), plain_text)
}

/// The levels and the movement modes.
pub fn rule_lines(world: &Json) -> Vec<String> {
   let rule = if levels::are_default(world) {
      " (the engine's default rule)"
   } else {
      ""
   };
   let mut lines = vec![format!("levels{rule}:")];

   for (i, level) in levels::rows(world).iter().enumerate() {
      let met: Vec<String> = level.met.iter().map(usize::to_string).collect();
      lines.push(format!(
         "  {i} {}: meets {} ({}); on arrive {}; priority {}",
         name_text(level.name.as_ref()),
         plain_text(&level.meets),
         met.join(", "),
         plain_text(&level.on_arrive),
         plain_text(&level.priority)
      ));
   }

   lines.push("movement modes:".to_string());
   lines.extend(
      modes::rows(world)
         .iter()
         .enumerate()
         .map(|(i, mode)| mode_line(i, mode)),
   );

   if let Err(problem) = check_movement(world) {
      lines.push(format!("error: {problem}"));
   }

   lines
}

fn mode_line(index: usize, mode: &modes::ModeRow) -> String {
   let when = |is_on: bool, text: &str| if is_on { text.to_string() } else { String::new() };
   let passable = match &mode.passable {
      None => "every behavior".to_string(),
      Some(listed) => or(listed, "nothing"),
   };
   let turns = format!("; turns in {} frames", plain_text(&mode.turn_frames));
   format!(
      "  {index} {}: walk {}, run {}{}, first animation {}, passable {passable}; enters {}{}{}{}{}",
      name_text(mode.name.as_ref()),
      plain_text(&mode.walk),
      plain_text(&mode.run),
      when(!mode.can_run, " (no running)"),
      plain_text(&mode.first_animation),
      or(&mode.enters, "nothing"),
      when(mode.dismounts, "; dismounts"),
      when(is_truthy(Some(&mode.turn_frames)), &turns),
      when(mode.bumps, "; bumps"),
      when(mode.keeps_moving, "; keeps moving")
   )
}

/// The names, darkness, fades and flights of the world, and the maps that use them.
pub fn field_lines(world: &World) -> Vec<String> {
   let file = world.file().data();
   let levels: Vec<String> = darkness::levels(&file)
      .iter()
      .enumerate()
      .map(|(i, level)| format!("{}: lit {} brightness {}", i + 1, level.lit, level.brightness))
      .collect();
   let mut lines = vec![
      format!("object kinds: {}", or_none(&NameList::ObjectKinds.of(&file))),
      format!("map tags: {}", or_none(&NameList::MapTags.of(&file))),
      format!(
         "darkness levels{}: {}",
         if darkness::are_default(&file) {
            " (defaults)"
         } else {
            ""
         },
         or_none(&levels)
      ),
      format!("map kinds: {}", or_none(&NameList::MapKinds.of(&file))),
   ];

   for (i, rule) in fade_rules::of(&file).iter().enumerate() {
      let part = |key: &str, missing: &str| rule.get(key).map_or(missing.to_string(), plain_text);
      let [from, to] = fade_rules::SIDES.map(|side| part(side, "any"));
      let [out, into] = fade_rules::COLORS.map(|color| part(color, FADE_COLORS[0]));
      lines.push(format!(
         "fade rule {}: {from} -> {to}, out {out}, in {into}",
         i + 1
      ));
   }

   for point in flight_points::of(&file) {
      lines.push(format!(
         "flight point {} ({}): {} {},{} facing {}",
         point.name, point.label, point.map, point.x, point.y, DIRECTIONS[point.facing]
      ));
   }

   drop(file);

   for (name, map) in names::maps(world) {
      let traits = MapTraits::of(&map.data());

      if traits.is_plain() {
         continue;
      }

      let escape = if traits.is_escape_point {
         ", escape point"
      } else {
         ""
      };
      let kind = traits.kind.filter(|kind| !kind.is_empty());
      lines.push(format!(
         "map {name}: darkness {}, tags {}{escape}{}",
         traits.darkness,
         or_none(&traits.tags),
         kind.map(|kind| format!(", kind {kind}")).unwrap_or_default()
      ));
   }

   lines
}
