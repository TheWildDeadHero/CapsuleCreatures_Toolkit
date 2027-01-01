//! What effect logic can read and write: battlers, the move, the field, sides and the run itself.

use super::hooks::{MAX_COMBINE_INPUTS, MAX_COMBINE_METHOD, MAX_STEP_EFFECT};
use crate::compilers::ruleset::Range;

/// Battler slots (kMaxBattlers).
pub const MAX_BATTLERS: i64 = 24;

/// Field positions (kMaxPositions): the rounds of a `for` loop.
pub const MAX_POSITIONS: i64 = 6;

/// Sides (kMaxSides).
pub const MAX_SIDES: i64 = 4;

/// Parties (kMaxParties).
pub const MAX_PARTIES: i64 = 6;

/// Lowest int32.
pub const INT32_MIN: i64 = -2_147_483_648;

/// Highest int32.
pub const INT32_MAX: i64 = 0x7fffffff;

/// Lowest int8 (Push8).
pub const INT8_MIN: i64 = -128;

/// Highest int8.
pub const INT8_MAX: i64 = 127;

/// Largest byte.
pub const U8_MAX: i64 = 0xff;

/// Largest 16-bit value.
pub const U16_MAX: i64 = 0xffff;

/// Refs (Ref enum order; snake_case of the C++ names).
pub const REFS: [&str; 68] = [
   "hp",
   "max_hp",
   "level",
   "stat",
   "stage",
   "status",
   "status_counter",
   "status_aux",
   "counter",
   "word",
   "type",
   "passive",
   "item",
   "species",
   "last_move",
   "taken_amount",
   "taken_from",
   "taken_move",
   "taken_category",
   "taken_turn",
   "position",
   "side",
   "party",
   "species_field",
   "alive",
   "can_switch",
   "move_type",
   "move_category",
   "move_power",
   "move_accuracy",
   "move_priority",
   "move_base",
   "move_field",
   "weather_id",
   "weather_turns",
   "field_turns",
   "side_turns",
   "side_layers",
   "side_active",
   "turn",
   "hits",
   "crit",
   "battler",
   "value",
   "dealt",
   "move",
   "owner",
   "acted",
   "locked",
   "resource",
   "resource_max",
   "move_cost",
   "targeted_by",
   "delayed_turns",
   "human",
   "unowned",
   "gene",
   "player_side",
   "absorbed",
   "field_effect_active",
   "field_effect_remaining",
   "encounter_method",
   "map_kind",
   "battle_kind",
   "time_of_day",
   "caught",
   "base_stat",
   "combine_item",
];

/// Has kinds (HasKind order).
pub const HAS_KINDS: [&str; 7] = [
   "status",
   "volatile",
   "tag",
   "type",
   "move_flag",
   "side_cond",
   "field_cond",
];

/// Battler subject words, in code order.
pub const BATTLER_SUBJECTS: [&str; 4] = ["holder", "other", "user", "target"];

/// The subject word of a combination's inputs (`input.0`, `input.ROLE`: a slot role of the methods).
pub const INPUT_SUBJECT: &str = "input";

/// The field read of the step effect running (FIELD_REFS).
pub const STEP_EFFECT_REF: &str = "step_effect";

/// The field reads of the combine hook (FIELD_REFS): the method running, its input count.
pub const COMBINE_METHOD_REF: &str = "combine_method";

/// The input count's field read.
pub const COMBINE_INPUTS_REF: &str = "combine_inputs";

/// The field read of the item given to an item slot (`field.combine_item(ROLE)`).
pub const COMBINE_ITEM_REF: &str = "combine_item";

/// The structure list of the item slots' roles.
pub const COMBINE_ITEMS_LIST: &str = "combine_items";

/// The battler read whose argument is an item: emitted as the item pushed and the TransformsWith op.
pub const TRANSFORMS_WITH_REF: &str = "transforms_with";

/// Kinds whose names are values (a name in an expression resolves in one of these lists).
pub const VALUE_KINDS: [(&str, &str); 14] = [
   ("type", "types"),
   ("category", "categories"),
   ("status", "statuses"),
   ("weather", "weathers"),
   ("move", "moves"),
   ("item", "items"),
   ("passive", "passives"),
   ("species", "species"),
   ("step_effect", "step_effects"),
   ("combine_method", "combine_methods"),
   ("encounter_method", "encounter_methods"),
   ("map_kind", "map_kinds"),
   ("battle_kind", "battle_kinds"),
   ("time_of_day", "times_of_day"),
];

/// The word for "none" of a kind (`user.targeted_by == none`): what a ref of that kind reads when there is none.
pub const NONE_WORD: &str = "none";

/// Its value per kind: 16-bit ids read 65535, 8-bit ones 255 (the engine's kNone16 / kNone8).
pub const NONE_VALUES: [(&str, i64); 11] = [
   ("move", 0xffff),
   ("item", 0xffff),
   ("species", 0xffff),
   ("type", 0xff),
   ("category", 0xff),
   ("status", 0xff),
   ("weather", 0xff),
   ("passive", 0xff),
   ("encounter_method", 0xff),
   ("map_kind", 0xff),
   ("battle_kind", 0xff),
];

/// Kinds `holder.has(NAME)` looks a name up in, in order.
pub const HAS_LOOKUP: [(&str, &str); 3] =
   [("volatile", "volatiles"), ("tag", "tags"), ("status", "statuses")];

/// A 0 or 1.
const BOOL: Range = (0, 1);

/// A byte.
const BYTE: Range = (0, U8_MAX);

/// Something effect logic reads.
#[derive(Clone, Copy, Debug)]
pub struct Reference {
   /// Its name in the sources.
   pub name: &'static str,
   /// Its name in [`REFS`]; none for those with an instruction of their own.
   pub code: Option<&'static str>,
   /// The kind of its value ([`VALUE_KINDS`], bool, battler or int).
   pub kind: &'static str,
   /// The list its argument is a name of, or `index` for a number.
   pub argument: Option<&'static str>,
   /// The values it can have.
   pub range: Range,
   /// Whether logic may write it.
   pub writable: bool,
   /// For a test, what it tests ([`HAS_KINDS`]; `?` when the name's list decides).
   pub has: Option<&'static str>,
}

/// A number up to 16 bits.
const fn number(name: &'static str, code: &'static str) -> Reference {
   Reference {
      name,
      code: Some(code),
      kind: "int",
      argument: None,
      range: (0, U16_MAX),
      writable: false,
      has: None,
   }
}

/// A test of a name.
const fn test(name: &'static str, argument: &'static str, has: Option<&'static str>) -> Reference {
   Reference {
      name,
      code: None,
      kind: "bool",
      argument: Some(argument),
      range: BOOL,
      writable: false,
      has,
   }
}

impl Reference {
   /// The same with another kind of value.
   const fn of_kind(self, kind: &'static str) -> Self {
      Self { kind, ..self }
   }

   /// The same with an argument.
   const fn with(self, argument: &'static str) -> Self {
      Self {
         argument: Some(argument),
         ..self
      }
   }

   /// The same with another range.
   const fn within(self, range: Range) -> Self {
      Self { range, ..self }
   }

   /// The same, writable.
   const fn writable(self) -> Self {
      Self {
         writable: true,
         ..self
      }
   }
}

/// What a battler has: `holder.hp`.
pub const BATTLER_REFS: [Reference; 42] = [
   number("hp", "hp"),
   number("max_hp", "max_hp"),
   number("level", "level").within(BYTE),
   number("stat", "stat").with("stats"),
   number("stage", "stage")
      .with("stages")
      .within((INT8_MIN, INT8_MAX)),
   number("status", "status").of_kind("status").within(BYTE),
   number("status_counter", "status_counter").within(BYTE).writable(),
   number("status_aux", "status_aux").within(BYTE).writable(),
   number("counter", "counter")
      .with("counters")
      .within(BYTE)
      .writable(),
   number("word", "word").with("words").writable(),
   number("type", "type").of_kind("type").with("index").within(BYTE),
   number("passive", "passive").of_kind("passive").within(BYTE),
   number("item", "item").of_kind("item"),
   number("species", "species").of_kind("species"),
   number("last_move", "last_move").of_kind("move"),
   number("taken.amount", "taken_amount"),
   number("taken.from", "taken_from")
      .of_kind("battler")
      .within((0, MAX_BATTLERS - 1)),
   number("taken.move", "taken_move").of_kind("move"),
   number("taken.category", "taken_category")
      .of_kind("category")
      .within(BYTE),
   number("taken.turn", "taken_turn"),
   number("position", "position").within((0, MAX_POSITIONS - 1)),
   number("side", "side").within((0, MAX_SIDES - 1)),
   number("party", "party").within((0, MAX_PARTIES - 1)),
   number("species_field", "species_field").with("species_fields"),
   number("alive", "alive").of_kind("bool").within(BOOL),
   number("can_switch", "can_switch").of_kind("bool").within(BOOL),
   number("acted", "acted").of_kind("bool").within(BOOL),
   number("locked", "locked").of_kind("bool").within(BOOL),
   test("has", "has", Some("?")),
   test("has_type", "types", Some("type")),
   Reference {
      code: None,
      ..number("role", "")
   }
   .with("roles")
   .within((0, INT32_MAX)),
   number("resource", "resource").with("resources").writable(),
   number("resource_max", "resource_max").with("resources"),
   number("targeted_by", "targeted_by").of_kind("move"),
   number("delayed_turns", "delayed_turns").within(BYTE),
   number("human", "human").of_kind("bool").within(BOOL),
   number("unowned", "unowned").of_kind("bool").within(BOOL),
   number("player_side", "player_side").of_kind("bool").within(BOOL),
   number("gene", "gene").with("stats").within(BYTE),
   number("caught", "caught").of_kind("bool").within(BOOL),
   number("base", "base_stat").with("stats"),
   test("transforms_with", "items", None),
];

/// What the move has: `move.power`.
pub const MOVE_REFS: [Reference; 9] = [
   number("type", "move_type").of_kind("type").within(BYTE),
   number("category", "move_category")
      .of_kind("category")
      .within(BYTE),
   number("power", "move_power"),
   number("accuracy", "move_accuracy"),
   number("priority", "move_priority").within((INT8_MIN, INT8_MAX)),
   number("base", "move_base").with("resources").within(BYTE),
   number("cost", "move_cost").with("resources"),
   number("field", "move_field").with("move_fields"),
   test("has", "move_flags", Some("move_flag")),
];

/// What the field has: `field.weather`.
pub const FIELD_REFS: [Reference; 14] = [
   number("weather", "weather_id").of_kind("weather").within(BYTE),
   number("weather_turns", "weather_turns").within(BYTE),
   number("turns", "field_turns")
      .with("field_conditions")
      .within(BYTE),
   test("has", "field_conditions", Some("field_cond")),
   number("effect_active", "field_effect_active")
      .of_kind("bool")
      .with("field_effects")
      .within(BOOL),
   number("effect_remaining", "field_effect_remaining").with("field_effects"),
   number("step_effect", "value")
      .of_kind("step_effect")
      .within((0, MAX_STEP_EFFECT)),
   number("combine_method", "value")
      .of_kind("combine_method")
      .within((0, MAX_COMBINE_METHOD)),
   number("combine_inputs", "dealt").within((0, MAX_COMBINE_INPUTS)),
   number("combine_item", "combine_item")
      .of_kind("item")
      .with("combine_items"),
   number("encounter_method", "encounter_method")
      .of_kind("encounter_method")
      .within(BYTE),
   number("map_kind", "map_kind").of_kind("map_kind").within(BYTE),
   number("battle_kind", "battle_kind")
      .of_kind("battle_kind")
      .within(BYTE),
   number("time_of_day", "time_of_day")
      .of_kind("time_of_day")
      .within(BYTE),
];

/// What a side has: `side(holder).layers(NAME)`.
pub const SIDE_REFS: [Reference; 4] = [
   number("turns", "side_turns").with("side_conditions").within(BYTE),
   number("layers", "side_layers")
      .with("side_conditions")
      .within(BYTE),
   number("active_count", "side_active").within((0, MAX_POSITIONS)),
   test("has", "side_conditions", Some("side_cond")),
];

/// What the run has: `value`.
pub const GLOBAL_REFS: [Reference; 8] = [
   number("turn", "turn"),
   number("hits", "hits").within(BYTE),
   number("crit", "crit").of_kind("bool").within(BOOL),
   number("absorbed", "absorbed").of_kind("bool").within(BOOL),
   number("value", "value").within((INT32_MIN, INT32_MAX)),
   number("dealt", "dealt").within((0, INT32_MAX)),
   number("move", "move").of_kind("move"),
   number("owner", "owner"),
];

/// A reference of a table by its name.
pub fn reference(table: &'static [Reference], name: &str) -> Option<&'static Reference> {
   table.iter().find(|entry| entry.name == name)
}

/// The number the engine knows a reference by.
pub fn reference_index(code: &str) -> usize {
   REFS.iter().position(|name| *name == code).unwrap_or_default()
}
