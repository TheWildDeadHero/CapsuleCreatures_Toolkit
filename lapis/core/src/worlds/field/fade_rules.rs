//! Fade rules: the color a warp fades through, by the kinds of the maps it leaves and enters. The first that matches
//! counts.

use super::{check_field, guarded};
use crate::compilers::world::rules::{FADE_COLORS, MAX_FADE_RULES};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

const RULES_KEY: &str = "fade_rules";

/// The sides of a rule: a map kind each, or any.
pub const SIDES: [&str; 2] = ["from", "to"];

/// The colors of a rule: of the fade out and of the fade in.
pub const COLORS: [&str; 2] = ["out", "in"];

/// The rules, in order.
pub fn of(world: &Json) -> Vec<Json> {
   let rules = world.entries(RULES_KEY).iter();
   rules.filter(|rule| rule.as_object().is_some()).cloned().collect()
}

/// The rules that name a map kind, as "fade rule N".
pub(super) fn naming(world: &Json, kind: &str) -> Vec<String> {
   let rules = of(world).into_iter().enumerate();
   rules
      .filter(|(_, rule)| SIDES.iter().any(|side| rule.text(side) == Some(kind)))
      .map(|(i, _)| format!("fade rule {}", i + 1))
      .collect()
}

/// Whether the rules of a world, or a map's own, name a map kind.
pub(super) fn are_naming(manifest: &Json, kind: &str) -> bool {
   of(manifest)
      .iter()
      .any(|rule| SIDES.iter().any(|side| rule.text(side) == Some(kind)))
}

/// Renames a map kind in the rules of a world, or in a map's own.
pub(super) fn rename_kind(world: &mut Json, old: &str, new: &str) {
   for rule in world.list_mut(RULES_KEY).into_iter().flatten() {
      for side in SIDES {
         if rule.text(side) == Some(old) {
            rule.set(side, new);
         }
      }
   }
}

/// A rule's place in the list.
fn place(world: &Json, index: i64) -> Outcome<usize> {
   let rules = world.entries(RULES_KEY);
   let found = usize::try_from(index)
      .ok()
      .filter(|index| rules.get(*index).is_some_and(|rule| rule.as_object().is_some()));

   match found {
      Some(found) => Ok(found),
      None => refuse!("no fade rule {}", index.saturating_add(1)),
   }
}

/// Adds a rule at the end: from any kind to any kind, white out and in. Gives its place.
pub fn add(world: &mut Json) -> Outcome<usize> {
   if world.entries(RULES_KEY).len() >= MAX_FADE_RULES {
      refuse!("a world has at most {MAX_FADE_RULES} fade rules");
   }

   guarded(world, check_field, |world| {
      let white = FADE_COLORS[1];
      let rules = world.list_or_new(RULES_KEY);
      rules.push(Json::object(COLORS.map(|color| (color, white.into()))));
      Ok(rules.len() - 1)
   })
}

/// Sets a side (none: any kind) or a color (none: black) of a rule.
pub fn set(world: &mut Json, index: i64, field: &str, value: Option<&str>) -> Outcome<()> {
   if !SIDES.contains(&field) && !COLORS.contains(&field) {
      refuse!("a fade rule has no {}", repr_text(field));
   }

   let index = place(world, index)?;
   let is_default = COLORS.contains(&field) && value == Some(FADE_COLORS[0]);
   guarded(world, check_field, |world| {
      let rule = &mut world.list_or_new(RULES_KEY)[index];

      match value.filter(|_| !is_default) {
         Some(value) => rule.set(field, value),
         None => {
            rule.remove(field);
         }
      }

      Ok(())
   })
}

/// Removes a rule.
pub fn remove(world: &mut Json, index: i64) -> Outcome<()> {
   let index = place(world, index)?;
   guarded(world, check_field, |world| {
      world.list_or_new(RULES_KEY).remove(index);
      Ok(())
   })?;

   if world.entries(RULES_KEY).is_empty() {
      world.remove(RULES_KEY);
   }

   Ok(())
}

/// Moves a rule up (-1) or down (1). Gives its new place.
pub fn shift(world: &mut Json, index: i64, by: isize) -> Outcome<usize> {
   let index = place(world, index)?;
   let rules = world.list_or_new(RULES_KEY);
   let Some(other) = index.checked_add_signed(by).filter(|other| *other < rules.len()) else {
      return Ok(index);
   };
   rules.swap(index, other);
   Ok(other)
}
