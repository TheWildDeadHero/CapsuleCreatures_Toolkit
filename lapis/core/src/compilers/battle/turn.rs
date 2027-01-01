//! The formats of battles, and the order of what happens in a turn.

use super::common::{Texts, U8_MAX, check_keys, integer, integer_or, name_of, number, part, position};
use crate::compilers::manifests::items_of;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// Most parties of a battle.
pub const MAX_PARTIES: i64 = 6;

/// Most positions of a format.
pub const MAX_POSITIONS: usize = 6;

/// Fewest sides of a format.
pub const MIN_SIDES: usize = 2;

/// Most sides of a format.
pub const MAX_SIDES: usize = 4;

/// Whom a position reaches.
pub const FORMAT_RANGES: [&str; 2] = ["all", "adjacent"];

/// What happens to a move whose target has fainted.
pub const ON_TARGET_FAINTED: [&str; 2] = ["redirect", "fail"];

/// Most battlers of a battle.
pub const MAX_BATTLERS: i64 = 24;

/// Most attempts to escape that count.
pub const ESCAPE_ATTEMPTS_MAX: i64 = 255;

/// What effects come from.
pub const SOURCES: [&str; 7] = [
   "status", "volatile", "side", "field", "weather", "passive", "item",
];

/// What runs at the end of a turn.
pub const END_PHASES: [&str; 6] = ["weather", "battlers", "sides", "field", "regen", "delayed"];

/// The phases that must run once: countdowns run in them.
pub const ONCE_PHASES: [&str; 3] = ["weather", "sides", "field"];

/// The phases a turn has at most once.
pub const AT_MOST_ONCE_PHASES: [&str; 1] = [DELAYED_PHASE];

/// The phase that lands delayed hits; a turn has at most one.
pub const DELAYED_PHASE: &str = END_PHASES[5];

/// The phase that restores resources.
pub const REGEN_PHASE: &str = END_PHASES[4];

/// The phase of the battlers' own effects.
const BATTLERS_PHASE: &str = END_PHASES[1];

/// For whom a phase's effects run.
pub const PHASE_EACH: [&str; 2] = ["battler", "once"];

/// The phases that say for whom their effects run.
pub const EACH_PHASES: [&str; 2] = ["sides", "field"];

/// What decides between equal speeds.
pub const TIE_RULES: [&str; 2] = ["random_byte", "position"];

/// The orders creatures are sent out in.
pub const SEND_ORDERS: [&str; 2] = ["foes_first", "position"];

/// The orders switched-in creatures' effects run in.
pub const SWITCH_IN_ORDERS: [&str; 2] = ["speed", "send_out"];

/// Most phases of a turn's end.
pub const MAX_END_PHASES: usize = 8;

/// Lowest priority bracket.
pub const BRACKET_MIN: i64 = -64;

/// Highest priority bracket.
pub const BRACKET_MAX: i64 = 63;

/// The word that lets a move's own priority decide.
pub const MOVE_PRIORITY: &str = "priority";

/// The brackets of a structure that states none.
pub const DEFAULT_BRACKETS: [(&str, i64); 3] = [("run", 30), ("switch", 20), ("item", 25)];

/// The phases of a structure that states none.
pub const DEFAULT_PHASES: [&str; 4] = ["weather", "battlers", "sides", "field"];

/// The keys of a format.
const FORMAT_KEYS: [&str; 7] = [
   "name",
   "sides",
   "range",
   "layout",
   "stands",
   "party_max",
   "on_target_fainted",
];

/// The keys of a turn.
const TURN_KEYS: [&str; 5] = ["brackets", "tie", "end_of_turn", "effect_order", "switching"];

/// The keys of the brackets.
const BRACKET_KEYS: [&str; 4] = ["run", "switch", "item", "move"];

/// The keys of a phase.
const PHASE_KEYS: [&str; 3] = ["run", "sources", "each"];

/// The keys of the switching rules.
const SWITCHING_KEYS: [&str; 2] = ["send_out", "switch_in"];

/// The turn of a structure that has none, or leaves some of it out.
pub fn default_turn() -> Json {
   let mut brackets: Json = Json::Object(
      DEFAULT_BRACKETS
         .into_iter()
         .map(|(key, value)| (key.to_string(), value.into()))
         .collect(),
   );
   brackets.set("move", MOVE_PRIORITY);
   let phases = DEFAULT_PHASES.map(|phase| Json::object([("run", phase.into())]));
   Json::object([
      ("brackets", brackets),
      ("tie", TIE_RULES[0].into()),
      ("end_of_turn", Json::array(phases)),
      ("effect_order", Json::array(SOURCES)),
      (
         "switching",
         Json::object([
            ("send_out", SEND_ORDERS[0].into()),
            ("switch_in", SWITCH_IN_ORDERS[0].into()),
         ]),
      ),
   ])
}

/// The side of each position, by position.
fn read_sides(entry: &Json, at: &str) -> Outcome<(Vec<Vec<usize>>, Vec<usize>)> {
   let entries = part(entry, "sides").as_array();
   let Some(entries) = entries.filter(|sides| (MIN_SIDES..=MAX_SIDES).contains(&sides.len())) else {
      refuse!("{at}.sides: 2-4 lists of positions");
   };
   let mut side_of: Vec<Option<usize>> = vec![None; MAX_POSITIONS];
   let mut sides = Vec::new();

   for (side, positions) in entries.iter().enumerate() {
      let place = format!("{at}.sides[{side}]");
      let Some(positions) = positions.as_array().filter(|list| !list.is_empty()) else {
         refuse!("{place}: a non-empty list of positions");
      };
      let mut own = Vec::new();

      for position in positions {
         let position = integer(position, 0, MAX_POSITIONS as i64 - 1, &place)? as usize;

         if side_of[position].is_some() {
            refuse!("{at}: position {position} is on two sides");
         }

         side_of[position] = Some(side);
         own.push(position);
      }

      sides.push(own);
   }

   let count = side_of.iter().flatten().count();
   let used: Vec<usize> = side_of.iter().map_while(|side| *side).collect();

   if used.len() != count {
      refuse!("{at}: positions must be 0..{}", count - 1);
   }

   Ok((sides, used))
}

/// Whether two positions reach each other when only neighbours do.
fn is_near(sides: &[Vec<usize>], side_of: &[usize], from: usize, to: usize) -> bool {
   let place = |position: usize| {
      let side = &sides[side_of[position]];
      side.iter().position(|own| *own == position).unwrap_or_default()
   };
   let (a, b) = (place(from), place(to));

   if side_of[from] == side_of[to] {
      a.abs_diff(b) == 1
   } else {
      (sides[side_of[from]].len() - 1 - a).abs_diff(b) <= 1
   }
}

/// Whom every position reaches, as bits.
fn reaches(entry: &Json, sides: &[Vec<usize>], side_of: &[usize], at: &str) -> Outcome<Vec<i64>> {
   let given = match entry.get("range") {
      None => Some(0),
      range => position(&FORMAT_RANGES, range),
   };
   let Some(range) = given else {
      refuse!("{at}.range: {}", FORMAT_RANGES.join(" or "));
   };
   let is_adjacent = range == 1;

   if is_adjacent && (sides.len() != 2 || sides[0].len() != sides[1].len()) {
      refuse!("{at}: adjacent range needs two sides of equal size");
   }

   let count = side_of.len();
   let bits = |from: usize| -> i64 {
      (0..count)
         .filter(|&to| to != from && (!is_adjacent || is_near(sides, side_of, from, to)))
         .map(|to| 1 << to)
         .sum()
   };
   Ok((0..MAX_POSITIONS)
      .map(|from| if from < count { bits(from) } else { 0 })
      .collect())
}

/// Two lists of coordinates, filled up with zeros.
fn coordinates(points: &[Json], room: usize, at: &str) -> Outcome<[Vec<i64>; 2]> {
   let mut found = [Vec::new(), Vec::new()];

   for (axis, values) in found.iter_mut().enumerate() {
      for point in points {
         let numbers = items_of(Some(point));
         let value = numbers.get(axis).unwrap_or(&Json::Null);
         values.push(integer(value, 0, U8_MAX, at)?);
      }

      values.resize(room, 0);
   }

   Ok(found)
}

/// Compiles the formats.
pub fn compile_formats(entries: &[Json], at: &str, texts: &Texts, party_size: i64) -> Outcome<Vec<Json>> {
   let mut formats = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}: formats[{index}] ({})", name_of(entry));
      formats.push(compile_format(entry, &place, texts, party_size)?);
   }

   Ok(formats)
}

fn compile_format(entry: &Json, at: &str, texts: &Texts, party_size: i64) -> Outcome<Json> {
   check_keys(entry, &FORMAT_KEYS, at)?;
   let (sides, side_of) = read_sides(entry, at)?;
   let count = side_of.len();
   let reach = reaches(entry, &sides, &side_of, at)?;
   let places = part(entry, "layout").as_array();
   let Some(places) = places.filter(|places| places.len() == count) else {
      refuse!("{at}.layout: one [x, y] per position");
   };
   let [x, y] = coordinates(places, MAX_POSITIONS, &format!("{at}.layout"))?;
   let first: Json = Json::array(sides.iter().map(|side| places[side[0]].clone()));
   let stands = entry.get("stands").unwrap_or(&first).as_array();
   let is_point = |point: &Json| point.as_array().is_some_and(|point| point.len() == 2);
   let Some(stands) = stands.filter(|stands| stands.len() == sides.len() && stands.iter().all(is_point))
   else {
      refuse!("{at}.stands: one [x, y] per side");
   };
   let [stand_x, stand_y] = coordinates(stands, MAX_SIDES, &format!("{at}.stands"))?;
   let fainted = match entry.get("on_target_fainted") {
      None => Some(0),
      given => position(&ON_TARGET_FAINTED, given),
   };
   let Some(fainted) = fainted else {
      refuse!("{at}.on_target_fainted: {}", ON_TARGET_FAINTED.join(" or "));
   };
   let mut all_sides = side_of.clone();
   all_sides.resize(MAX_POSITIONS, 0);
   let name = texts.text(part(entry, "name"), &format!("{at}.name"))?;
   let party_max = integer_or(
      entry,
      "party_max",
      party_size,
      (1, party_size),
      &format!("{at}.party_max"),
   )?;
   Ok(Json::object([
      ("name", name),
      ("positions", count.into()),
      ("sides", sides.len().into()),
      ("side_of", Json::array(all_sides)),
      ("reach", Json::array(reach)),
      ("x", Json::array(x)),
      ("y", Json::array(y)),
      ("stand_x", Json::array(stand_x)),
      ("stand_y", Json::array(stand_y)),
      ("party_max", party_max.into()),
      ("otf", fainted.into()),
   ]))
}

fn choice(value: &Json, names: &[&str], at: &str) -> Outcome<i64> {
   match position(names, Some(value)) {
      Some(index) => Ok(index as i64),
      None => refuse!("{at}: one of {}, got {}", names.join(", "), repr(value)),
   }
}

fn source_list(value: &Json, at: &str, is_complete: bool) -> Outcome<Vec<i64>> {
   let Some(names) = value.as_array().filter(|names| !names.is_empty()) else {
      refuse!("{at}: a non-empty list of {}", SOURCES.join(", "));
   };
   let mut ids: Vec<i64> = Vec::new();
   let mut is_twice = false;

   for name in names {
      let id = choice(name, &SOURCES, at)?;
      is_twice |= ids.contains(&id);
      ids.push(id);
   }

   if is_twice {
      refuse!("{at}: a source is listed twice");
   }

   if is_complete && ids.len() != SOURCES.len() {
      let missing: Vec<&str> = (0..)
         .zip(SOURCES)
         .filter(|(id, _)| !ids.contains(id))
         .map(|(_, name)| name)
         .collect();
      refuse!(
         "{at}: must list every source (missing {}): a source left out would never run its handlers",
         missing.join(", ")
      );
   }

   Ok(ids)
}

/// Compiles the turn.
pub fn compile_turn(source: Option<&Json>, at: &str) -> Outcome<Json> {
   let usual = default_turn();
   let empty = Json::Object(Default::default());
   let source = source.filter(|source| !source.is_null()).unwrap_or(&empty);
   let at = format!("{at}: turn");
   check_keys(source, &TURN_KEYS, &at)?;
   let of = |key: &str| source.get(key).unwrap_or(part(&usual, key));
   let given = source.get("brackets").unwrap_or(&empty);
   check_keys(given, &BRACKET_KEYS, &format!("{at}.brackets"))?;
   let mut brackets = Json::Object(Default::default());

   for (key, missing) in DEFAULT_BRACKETS {
      let value = given.get(key).cloned().unwrap_or(missing.into());
      brackets.set(key, bracket(&value, &format!("{at}.brackets.{key}"))?);
   }

   let own = given
      .get("move")
      .filter(|own| own.as_text() != Some(MOVE_PRIORITY));
   let place = format!("{at}.brackets.move ({} or a bracket)", repr_text(MOVE_PRIORITY));
   let bracket_of_moves = own.map(|own| bracket(own, &place)).transpose()?;
   brackets.set("move", bracket_of_moves.unwrap_or_default());
   brackets.set("move_priority", i64::from(bracket_of_moves.is_none()));
   let order = source_list(of("effect_order"), &format!("{at}.effect_order"), true)?;
   let end = compile_phases(of("end_of_turn"), &order, &at)?;
   let switching = source.get("switching").unwrap_or(&empty);
   check_keys(switching, &SWITCHING_KEYS, &format!("{at}.switching"))?;
   let rule = |key: &str, names: &[&str]| {
      let missing = part(part(&usual, "switching"), key);
      let value = switching.get(key).unwrap_or(missing);
      choice(value, names, &format!("{at}.switching.{key}"))
   };
   let tie = choice(of("tie"), &TIE_RULES, &format!("{at}.tie"))?;
   Ok(Json::object([
      ("brackets", brackets),
      ("tie", tie.into()),
      ("send_order", rule("send_out", &SEND_ORDERS)?.into()),
      ("start_hooks", rule("switch_in", &SWITCH_IN_ORDERS)?.into()),
      ("effect_order", Json::array(order)),
      ("end", Json::Array(end)),
   ]))
}

fn bracket(value: &Json, at: &str) -> Outcome<i64> {
   integer(value, BRACKET_MIN, BRACKET_MAX, at)
}

/// Compiles the phases of a turn's end.
fn compile_phases(source: &Json, order: &[i64], at: &str) -> Outcome<Vec<Json>> {
   let at = format!("{at}.end_of_turn");
   let Some(entries) = source
      .as_array()
      .filter(|list| (1..=MAX_END_PHASES).contains(&list.len()))
   else {
      refuse!("{at}: a list of 1-{MAX_END_PHASES} phases");
   };
   let mut phases = Vec::new();
   let mut runs = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}[{index}]");
      check_keys(entry, &PHASE_KEYS, &place)?;
      let phase = choice(part(entry, "run"), &END_PHASES, &format!("{place}.run"))?;
      let run = END_PHASES[phase as usize];

      if entry.has("sources") && run != BATTLERS_PHASE {
         refuse!("{place}.sources: only a battlers phase lists sources");
      }

      if entry.has("each") && !EACH_PHASES.contains(&run) {
         refuse!("{place}.each: only a sides or field phase says for whom its residual runs");
      }

      let sources = match entry.get("sources") {
         Some(sources) => source_list(sources, &format!("{place}.sources"), false)?,
         None if run == BATTLERS_PHASE => order.to_vec(),
         None => Vec::new(),
      };
      let each = match entry.get("each") {
         Some(each) => choice(each, &PHASE_EACH, &format!("{place}.each"))?,
         None => 0,
      };
      phases.push(Json::object([
         ("phase", phase.into()),
         ("each", each.into()),
         ("sources", Json::array(sources)),
      ]));
      runs.push(run);
   }

   let count = |name: &str| runs.iter().filter(|run| **run == name).count();

   if let Some(name) = ONCE_PHASES.into_iter().find(|name| count(name) != 1) {
      refuse!("{at}: the {name} phase must appear exactly once (the {name} countdowns run in it)");
   }

   if count(BATTLERS_PHASE) == 0 {
      refuse!("{at}: needs a battlers phase (the residual hooks)");
   }

   if count(DELAYED_PHASE) > 1 {
      refuse!("{at}: the {DELAYED_PHASE} phase may appear only once");
   }

   Ok(phases)
}

/// Whether a compiled turn has a phase.
pub fn has_phase(turn: &Json, name: &str) -> bool {
   let mut ends = turn.entries("end").iter();
   ends.any(|phase| {
      END_PHASES
         .get(number(phase, "phase") as usize)
         .is_some_and(|own| *own == name)
   })
}

/// Checks that delayed effects have a phase to land in.
pub fn check_delayed_phase(uses_delay: bool, turn: &Json, at: &str) -> Outcome<()> {
   if !uses_delay || has_phase(turn, DELAYED_PHASE) {
      return Ok(());
   }

   Err(StudioError::new(format!(
      "{at}: turn.end_of_turn: effect logic uses `delay` or `delay_hit`, so it needs a {{\"run\": \"delayed\"}} phase \
       (where the pending effects land)"
   )))
}
