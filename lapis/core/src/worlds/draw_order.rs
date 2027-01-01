//! The rule that sorts sprites of the same priority: by where their lower edge is on screen, and by their elevation.
//! A world without a rule has the engine's: lower on screen in front.

use std::cmp::Reverse;

use super::field::levels;
use crate::compilers::world::rules::{
   DEFAULT_DRAW_ORDER, DrawOrder, ELEVATIONS, MAX_DRAW_WRAP, plain_text, read_draw_order,
};
use crate::error::Outcome;
use crate::json::{Json, JsonObject, repr_text};
use crate::refuse;

const RULE_KEY: &str = "draw_order";

/// The field with a base for each elevation level.
pub const BASE_KEY: &str = "elevation_base";

/// The bits a sprite's place among those of its priority keeps.
const PLACE_MASK: i64 = 0xFF;

/// Where a sprite's priority starts in its sort key.
const PRIORITY_SHIFT: u32 = 8;

/// The rule's fields in the manifest's order.
pub fn fields() -> Vec<&'static str> {
   let numbers = DEFAULT_DRAW_ORDER.iter().map(|(key, _)| *key);
   std::iter::once(BASE_KEY).chain(numbers).collect()
}

/// The lowest and the highest value of a field; of the bases, those of each.
pub fn range(field: &str) -> (i64, i64) {
   match field {
      "bias" => (i8::MIN.into(), i8::MAX.into()),
      "row_pixels" | "wrap" => (1, MAX_DRAW_WRAP),
      _ => (0, u8::MAX.into()),
   }
}

fn defaults() -> Json {
   let mut rule = Json::Object(JsonObject::new());
   rule.set(BASE_KEY, Json::array(vec![0i64; ELEVATIONS]));

   for (key, value) in DEFAULT_DRAW_ORDER {
      rule.set(key, value);
   }

   rule
}

/// Whether the world has a rule of its own.
pub fn is_set(world: &Json) -> bool {
   own(world).is_some()
}

fn own(world: &Json) -> Option<&JsonObject> {
   world.get(RULE_KEY)?.as_object()
}

/// The rule, with the engine's values where the world gives none.
pub fn rule(world: &Json) -> Json {
   let mut rule = defaults();

   for (key, value) in own(world).into_iter().flatten() {
      rule.set(key, value.clone());
   }

   rule
}

/// The rule as the engine takes it.
pub fn compiled(rule: &Json) -> Outcome<DrawOrder> {
   let holder = Json::object([(RULE_KEY, rule.clone())]);

   match read_draw_order(&holder)? {
      Some(compiled) => Ok(compiled),
      None => refuse!("the world states no draw order"),
   }
}

/// Sets a field. What is like the engine's rule is not written.
pub fn set(world: &mut Json, field: &str, value: Json) -> Outcome<()> {
   let fields = fields();

   if !fields.contains(&field) {
      refuse!(
         "the draw order rule has {}, not {}",
         fields.join(", "),
         repr_text(field)
      );
   }

   let mut rule = own(world)
      .map(|rule| Json::Object(rule.clone()))
      .unwrap_or_else(|| Json::Object(JsonObject::new()));
   rule.set(field, value);
   compiled(&rule)?;

   let defaults = defaults();
   let kept: JsonObject = rule
      .as_object()
      .into_iter()
      .flatten()
      .filter(|(key, value)| defaults.get(key) != Some(value))
      .map(|(key, value)| (key.clone(), value.clone()))
      .collect();

   if kept.is_empty() {
      world.remove(RULE_KEY);
   } else {
      world.set(RULE_KEY, Json::Object(kept));
   }

   Ok(())
}

/// Sets the base of an elevation level.
pub fn set_base(world: &mut Json, elevation: i64, value: i64) -> Outcome<()> {
   let mut bases = rule(world).entries(BASE_KEY).to_vec();
   let place = usize::try_from(elevation).ok().and_then(|at| bases.get_mut(at));
   let Some(place) = place else {
      refuse!("elevation is 0-{}", bases.len() as i64 - 1);
   };
   *place = value.into();
   set(world, BASE_KEY, Json::Array(bases))
}

/// Removes the world's rule.
pub fn reset(world: &mut Json) {
   world.remove(RULE_KEY);
}

/// A sprite of a preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprite {
   /// Its name.
   pub name: String,
   /// Its lower edge on screen, in pixels.
   pub bottom: i64,
   /// Its elevation level.
   pub elevation: i64,
   /// Its priority against the backgrounds.
   pub priority: i64,
   /// Its place among the sprites of its priority; 0 is the front.
   pub place: i64,
}

impl Sprite {
   /// A sprite of a world, with its level's priority and its place.
   pub fn new(world: &Json, rule: &DrawOrder, name: impl Into<String>, bottom: i64, elevation: i64) -> Self {
      Self {
         name: name.into(),
         bottom,
         elevation,
         priority: level_priority(world, elevation),
         place: place(rule, bottom, elevation),
      }
   }

   /// What the hardware's list of sprites is sorted by.
   pub fn key(&self) -> i64 {
      self.priority << PRIORITY_SHIFT | self.place
   }
}

fn level_priority(world: &Json, elevation: i64) -> i64 {
   let rows = levels::rows(world);
   let row = usize::try_from(elevation).ok().and_then(|at| rows.get(at));
   row.and_then(|row| row.priority.as_integer()).unwrap_or(0)
}

/// The place of a sprite among those of its priority, as the engine computes it.
fn place(rule: &DrawOrder, bottom: i64, elevation: i64) -> i64 {
   let row = (bottom.wrapping_add(rule.bias) & rule.mask) >> rule.row_shift;
   let base = rule.base[elevation.rem_euclid(rule.base.len() as i64) as usize];
   (base + (rule.rows - row) * rule.row_step + rule.add) & PLACE_MASK
}

/// Puts sprites in the order they are drawn, the front one first.
pub fn sort(sprites: &mut [Sprite]) {
   sprites.sort_by_key(|sprite| (sprite.key(), Reverse(sprite.bottom)));
}

/// The rule as lines of text.
pub fn lines(world: &Json) -> Vec<String> {
   let head = if is_set(world) {
      "draw order (the world's)"
   } else {
      "draw order (the default: the world states none)"
   };
   let rule = rule(world);
   let field = |key: &str| {
      let value = rule.get(key).map(plain_text).unwrap_or_default();
      format!("  {key}: {value}")
   };
   std::iter::once(head.to_string())
      .chain(fields().into_iter().map(field))
      .collect()
}
