//! The world's behaviors: what the cells of each kind of terrain do to who walks there.

use super::field::modes;
use super::format::{DEFAULT_BEHAVIOR, MAX_BEHAVIORS};
use crate::compilers::event_compiler::DIRECTIONS;
use crate::compilers::world::rules::{BEHAVIOR_KINDS, is_truthy, plain_text};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::python_text;
use crate::refuse;

const BEHAVIORS_KEY: &str = "behaviors";
const PASSABLE_KEY: &str = "passable";
const WALLS_KEY: &str = "walls";
const SOLID_KEY: &str = "solid";

/// The kind of a behavior that does nothing to the walker.
pub const NO_KIND: &str = BEHAVIOR_KINDS[0];

/// Kinds without a direction: a slide keeps the walker's, a counter is faced from any side.
const UNDIRECTED: [&str; 2] = ["slide", "counter"];

/// A behavior as an editor shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct BehaviorRow {
   /// Its name.
   pub name: Option<Json>,
   /// Whether nothing may enter its cells.
   pub is_solid: bool,
   /// The movement modes that may; none: every mode.
   pub passable: Option<Vec<String>>,
   /// What it does to the walker.
   pub kind: &'static str,
   /// The direction of a ledge or a push.
   pub direction: Option<Json>,
   /// The sides of its cells a step may not cross.
   pub walls: Vec<String>,
}

impl BehaviorRow {
   fn of(behavior: &Json) -> Self {
      let texts = |key: &str| {
         let listed = behavior.list(key)?;
         Some(listed.iter().map(plain_text).collect())
      };
      let kinds = BEHAVIOR_KINDS[1..].iter();
      let kind = kinds
         .copied()
         .find(|kind| is_truthy(behavior.get(kind)))
         .unwrap_or(NO_KIND);
      Self {
         name: behavior.given("name").cloned(),
         is_solid: behavior.get(SOLID_KEY) == Some(&Json::Bool(true)),
         passable: texts(PASSABLE_KEY),
         kind,
         direction: behavior.get(kind).filter(|_| is_directed(kind)).cloned(),
         walls: texts(WALLS_KEY).unwrap_or_default(),
      }
   }

   /// What it does, as words; nothing for a plain one.
   pub fn describe(&self) -> String {
      let mut parts = Vec::new();

      if self.is_solid {
         parts.push("solid".to_string());
      }

      if let Some(modes) = &self.passable {
         let modes = match modes.join(", ") {
            none if none.is_empty() => "by nothing".to_string(),
            modes => modes,
         };
         parts.push(format!("passable {modes}"));
      }

      if self.kind != NO_KIND {
         let direction = self.direction.as_ref().filter(|to| is_truthy(Some(to)));
         let direction = direction.map(|to| format!(" {}", plain_text(to)));
         parts.push(format!("{}{}", self.kind, direction.unwrap_or_default()));
      }

      if !self.walls.is_empty() {
         parts.push(format!("walls {}", self.walls.join(", ")));
      }

      parts.join("; ")
   }
}

/// Whether a kind takes a direction.
pub fn is_directed(kind: &str) -> bool {
   kind != NO_KIND && !UNDIRECTED.contains(&kind)
}

/// The behaviors.
pub fn rows(world: &Json) -> Vec<BehaviorRow> {
   world.entries(BEHAVIORS_KEY).iter().map(BehaviorRow::of).collect()
}

/// The behaviors as lines of text.
pub fn lines(world: &Json) -> Vec<String> {
   let line = |(i, row): (usize, &BehaviorRow)| {
      let name = row.name.as_ref().map_or("None".to_string(), plain_text);

      match row.describe() {
         nothing if nothing.is_empty() => format!("{i} {name}"),
         text => format!("{i} {name}: {text}"),
      }
   };
   rows(world).iter().enumerate().map(line).collect()
}

fn behavior<'a>(world: &'a mut Json, name: &str) -> Outcome<&'a mut Json> {
   let mut behaviors = world.list_mut(BEHAVIORS_KEY).into_iter().flatten();

   match behaviors.find(|behavior| behavior.text("name") == Some(name)) {
      Some(found) => Ok(found),
      None => refuse!("the world has no behavior {}", repr_text(name)),
   }
}

/// Adds a behavior that every movement mode may enter. Gives its number.
pub fn add(world: &mut Json, name: &str) -> Outcome<usize> {
   if python_text::stripped(name).is_empty() {
      refuse!("a behavior needs a name");
   }

   let behaviors = world.entries(BEHAVIORS_KEY);

   if behaviors
      .iter()
      .any(|behavior| behavior.text("name") == Some(name))
   {
      refuse!("the world already has a behavior {}", repr_text(name));
   }

   if behaviors.len() >= MAX_BEHAVIORS {
      refuse!("a world has at most {MAX_BEHAVIORS} behaviors");
   }

   let named = |name: &str| Json::object([("name", name.into())]);
   let is_missing = world.list(BEHAVIORS_KEY).is_none();
   let behaviors = world.list_or_new(BEHAVIORS_KEY);

   if is_missing {
      behaviors.push(named(DEFAULT_BEHAVIOR));
   }

   behaviors.push(named(name));
   Ok(behaviors.len() - 1)
}

/// Sets what a behavior does to the walker. A ledge and a push need a direction.
pub fn set_kind(world: &mut Json, name: &str, kind: &str, direction: Option<&str>) -> Outcome<()> {
   if !BEHAVIOR_KINDS.contains(&kind) {
      refuse!("a behavior's kind is one of {}", BEHAVIOR_KINDS.join(", "));
   }

   let behavior = behavior(world, name)?;

   for other in &BEHAVIOR_KINDS[1..] {
      behavior.remove(other);
   }

   if kind == NO_KIND {
      return Ok(());
   }

   if UNDIRECTED.contains(&kind) {
      behavior.set(kind, true);
      return Ok(());
   }

   match direction.filter(|direction| DIRECTIONS.contains(direction)) {
      Some(direction) => behavior.set(kind, direction),
      None => refuse!("a {kind} needs a direction ({})", DIRECTIONS.join(", ")),
   }

   Ok(())
}

/// Sets the sides of a behavior's cells that a step may not cross.
pub fn set_walls(world: &mut Json, name: &str, sides: &[String]) -> Outcome<()> {
   let is_wrong =
      |(i, side): (usize, &String)| !DIRECTIONS.contains(&side.as_str()) || sides[..i].contains(side);

   if sides.iter().enumerate().any(is_wrong) {
      refuse!("walls list directions ({}), each once", DIRECTIONS.join(", "));
   }

   let behavior = behavior(world, name)?;

   if sides.is_empty() {
      behavior.remove(WALLS_KEY);
   } else {
      let in_order = DIRECTIONS
         .into_iter()
         .filter(|side| sides.iter().any(|given| given == side));
      behavior.set(WALLS_KEY, Json::array(in_order));
   }

   Ok(())
}

/// Sets whether nothing may enter a behavior's cells.
pub fn set_solid(world: &mut Json, name: &str, is_solid: bool) -> Outcome<()> {
   let behavior = behavior(world, name)?;

   if is_solid {
      behavior.set(SOLID_KEY, true);
   } else {
      behavior.remove(SOLID_KEY);
   }

   Ok(())
}

/// Sets the movement modes that may enter a behavior's cells; none given: every mode.
pub fn set_passable(world: &mut Json, name: &str, modes: Option<&[String]>) -> Outcome<()> {
   let known = modes::names(world);

   if modes.is_some_and(|modes| modes.iter().any(|mode| !known.contains(mode))) {
      refuse!("passable lists movement modes ({})", known.join(", "));
   }

   let behavior = behavior(world, name)?;

   match modes {
      Some(modes) => {
         let in_order = known.into_iter().filter(|mode| modes.contains(mode));
         behavior.set(PASSABLE_KEY, Json::array(in_order));
      }
      None => {
         behavior.remove(PASSABLE_KEY);
      }
   }

   Ok(())
}
