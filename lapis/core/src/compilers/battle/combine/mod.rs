//! Combinations: methods that make a creature out of others and of items.

mod candidates;
mod lists;
mod preview;
mod preview_text;
mod records;
mod results;
mod scope;
mod values;

use std::rc::Rc;

use indexmap::IndexMap;

pub use candidates::{ListEntry, ListOffer};
pub use lists::{
   FROM_KEY, LIST_ENTRIES, LIST_NAMES, MAX_CANDIDATES, MAX_LIST_BITS, MAX_LIST_ELEMENTS, MAX_LIST_NAMES,
   MAX_LISTS, MAX_SOURCES, OWN_NAMES, list_roles,
};
pub use preview::{CombineInput, CombineOption, CombinePreview};
pub use records::{
   DEFAULT_COUNT, MIN_INPUTS, MethodRecord, RESERVED_ROLES, SlotNames, expression_texts, fewest_records,
   is_item_slot, item_roles, message_arguments, method_records, qualified_roles, record_places, slot_names,
   slot_roles,
};
pub use results::{
   DEFAULT_OUT_OF, MATCHER_KINDS, MAX_CELLS, MAX_OUT_OF, MAX_RULES, MAX_TABLES, MAX_WEIGHT, ORDER_INDEX,
   TYPE_KEY,
};
pub use scope::ScopeSlots;
pub use scope::{
   AGGREGATES, CANDIDATE, COUNT_INPUT, CombineScope, ExpressionKind, INPUT_PARTS, RESULT, SPECIES_WORD,
   TYPE_WORD, WordSource, has_type_word, requirement_scope,
};
pub use values::{InputValues, SlotInput};

use super::common::{
   NONE8, NONE16, Texts, check_keys, flag_or, integer, integer_or, name_of, number, pair, part, plain,
   position,
};
use super::field::{lead_triggers, message_numbers};
use super::growth::{Growth, MAX_RULES as MAX_GROWTH_RULES, WhenScope, compile_rule};
use super::layout::Layout;
use super::nursery::{DEFAULT_CYCLE_STEPS, MAX_CYCLE_STEPS};
use super::texts::MessageNames;
use crate::compilers::ruleset::contract;
use crate::compilers::ruleset::{Constants, Expression, Range};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;
use results::choice;

/// The structure's combination methods.
pub const COMBINE_KEY: &str = "combine_methods";

/// The kinds of methods.
pub const KINDS: [&str; 2] = ["nursery", IMMEDIATE];

/// A method that happens at once.
pub const IMMEDIATE: &str = "immediate";

/// What a method gives.
pub const DELIVERIES: [&str; 2] = [IMMEDIATE, EGG];

/// A method that gives an egg.
pub const EGG: &str = "egg";

/// What happens with the inputs.
pub const AFTERWARDS: [&str; 2] = ["kept", "consumed"];

/// What happens with the record of a slot.
pub const SLOT_AFTERWARDS: [&str; 3] = [AFTERWARDS[0], AFTERWARDS[1], "changed"];

/// What a slot takes.
pub const SLOT_KINDS: [&str; 2] = ["record", ITEM_KEY];

/// The key of a slot that takes items, and of a recipe's item.
pub const ITEM_KEY: &str = "item";

/// The key of how many items a slot takes.
pub const QUANTITY_KEY: &str = "quantity";

/// The key of what happens with held items.
pub const HELD_KEY: &str = "held_items";

/// What happens with the items consumed creatures hold.
pub const HELD_ITEMS: [&str; 3] = ["lost", "bag", "result"];

/// The role of a held item.
const HELD_ROLE: &str = "held_item";

/// Most items of one slot.
pub const MAX_QUANTITY: i64 = NONE16;

/// Most items a slot chooses from.
const MAX_SLOT_ITEMS: usize = 32;

/// Who chooses the moves and entries that are kept.
pub const CHOOSERS: [&str; 3] = ["ordered", "random", "player"];

/// Where the result's moves come from.
pub const MOVE_SOURCES: [&str; 4] = ["known", "combine_moves", "shared_level_up", "teachable_known"];

/// The kinds of results.
pub const RULE_KINDS: [&str; 3] = ["recipe", "table", "expression"];

/// Which species of a table's group is taken.
pub const PICK_CHOICES: [&str; 4] = ["first", "last", "random", EVERY];

/// Every species of the group.
pub const EVERY: &str = "every";

/// What is taken when no species of the group fits.
pub const PICK_ELSE: [&str; 3] = ["none", "first", "last"];

/// The key of who chooses the result.
pub const RESULT_CHOOSER_KEY: &str = "result_chooser";

/// Who chooses the result.
pub const RESULT_CHOOSERS: [&str; 4] = ["first", "player", "random", "best"];

/// The key of a result's weight.
pub const WEIGHT_KEY: &str = "weight";

/// Most results offered.
pub const MAX_OPTIONS: usize = 16;

/// The matcher of anything.
pub const ANY_MATCHER: &str = "any";

/// The moments a method shows a message.
pub const MESSAGE_MOMENTS: [&str; 6] = [
   "unfit",
   "incompatible",
   "refused",
   "no_room",
   "combined",
   "not_enough",
];

/// The level of a result that gives none.
pub const DEFAULT_LEVEL: &str = "1";

/// Most methods.
pub const MAX_METHODS: i64 = contract::MAX_COMBINE_METHODS;

/// Most moves of a species that only combinations give.
pub const MAX_COMBINE_MOVES: usize = 32;

/// Longest label.
pub const MAX_LABEL_CHARS: usize = 16;

/// The key of a method's lists.
pub const LISTS_KEY: &str = "lists";

/// Whether a method takes creatures from the boxes.
pub const FROM_BOXES_KEY: &str = "from_boxes";

/// What a list's amount calls the entry.
pub const ENTRY: &str = "entry";

/// What it knows of the entry.
pub const ENTRY_PARTS: [&str; 5] = ["value", "best", "sum", "count", "own"];

/// The highest value of an expression.
pub const COMBINE_VALUE_MAX: i64 = contract::COMBINE_VALUE_MAX;

/// No expression.
pub const NO_EXPRESSION: i64 = NONE16;

/// No species.
const NO_RESULT: i64 = NONE16;

/// A source that reads every input.
const ANY_INPUT: i64 = NONE8;

/// The flag of a result whose empty move slots are filled.
const FILLS: i64 = 1;

/// The flag of a method that takes eggs.
const ALLOWS_EGGS: i64 = 2;

/// The flag of a method that pushes moves out.
const PUSHES: i64 = 4;

/// The flag of a method that takes creatures from the boxes.
const TAKES_FROM_BOXES: i64 = 8;

/// How a preview says a combination ended.
pub const STATUSES: [&str; 10] = [
   "ok",
   "wrong_count",
   "unfit",
   "incompatible",
   "refused",
   "not_immediate",
   "unsupported",
   "no_room",
   "bad_input",
   "not_enough",
];

/// A compiled expression of a combination, nursery or call.
#[derive(Clone, Debug)]
pub struct ValueExpression {
   /// Its tree.
   pub tree: Expression,
   /// Its text.
   pub text: String,
   /// The inputs it reads, sorted.
   pub used: Vec<String>,
   /// The range of its values.
   pub range: Range,
   /// Whose it is.
   pub owner: String,
   /// The constants and words it can name.
   pub constants: Rc<Constants>,
}

impl ValueExpression {
   fn to_json(&self) -> Json {
      Json::object([
         ("expr", self.text.as_str().into()),
         ("used", super::common::names_from(&self.used)),
         ("range", pair(self.range)),
         ("owner", self.owner.as_str().into()),
      ])
   }
}

/// The compiled combinations of a battle, with its eggs and nurseries.
#[derive(Clone, Debug, Default)]
pub struct Combinations {
   /// The methods.
   pub methods: Vec<Json>,
   /// The expressions of methods, nurseries and calls.
   pub expressions: Vec<ValueExpression>,
   /// The moves only combinations give, by species.
   pub combine_moves: Vec<Vec<i64>>,
   /// The first stage of every species; empty when nothing reads it.
   pub base: Vec<i64>,
   /// The place of each slot role; nothing for one with several.
   pub slot_roles: IndexMap<String, Option<usize>>,
   /// What slots' requirements can name, when something reads it.
   pub scope: Option<Rc<WhenScope>>,
   /// The rules for eggs, or `null`.
   pub eggs: Json,
   /// The flag for eggs that come from another game.
   pub transfer_flags: i64,
   /// The nurseries.
   pub nurseries: Vec<Json>,
   /// Whether the structure names its nurseries.
   pub has_named_nurseries: bool,
}

impl Combinations {
   /// The combinations as a value.
   pub fn to_json(&self) -> Json {
      let places = self.slot_roles.iter().map(|(role, place)| {
         let place = place.map_or(Json::Null, Json::from);
         (role.clone(), place)
      });
      Json::object([
         ("methods", Json::array(self.methods.iter().cloned())),
         (
            "exprs",
            Json::array(self.expressions.iter().map(ValueExpression::to_json)),
         ),
         (
            "combine_moves",
            Json::array(
               self
                  .combine_moves
                  .iter()
                  .map(|moves| Json::array(moves.iter().copied())),
            ),
         ),
         ("base", Json::array(self.base.iter().copied())),
         ("slot_roles", Json::Object(places.collect())),
         ("eggs", self.eggs.clone()),
         ("transfer_flags", self.transfer_flags.into()),
         ("nurseries", Json::array(self.nurseries.iter().cloned())),
         ("nurseries_named", self.has_named_nurseries.into()),
         ("nursery", self.nurseries.first().cloned().unwrap_or(Json::Null)),
      ])
   }
}

/// What combinations are compiled with.
pub struct CombineSource<'a> {
   /// The battle's manifest.
   pub battle: &'a Json,
   /// The record's layout.
   pub layout: &'a Layout,
   /// The words expressions can use.
   pub words: WordSource<'a>,
   /// The number of every species.
   pub species_numbers: &'a IndexMap<&'a str, i64>,
   /// The names of the items.
   pub items: &'a [String],
   /// The compiled stats.
   pub stats: &'a [Json],
   /// Most inputs of a method.
   pub most_inputs: i64,
   /// The names of the messages.
   pub messages: &'a MessageNames,
   /// Encodes the labels.
   pub texts: &'a Texts,
}

/// Compiles one method.
struct MethodCompiler<'a> {
   source: &'a CombineSource<'a>,
   record: &'a MethodRecord<'a>,
   requirement: &'a Rc<WhenScope>,
   growth: &'a mut Growth,
   expressions: &'a mut Vec<ValueExpression>,
}

/// The moves only combinations give each species.
fn combine_moves(source: &CombineSource<'_>, at: &str) -> Outcome<Vec<Vec<i64>>> {
   let entries = source.battle.entries("species");
   let places: IndexMap<&str, usize> = entries
      .iter()
      .enumerate()
      .map(|(index, entry)| (name_of(entry), index))
      .collect();
   let numbers: IndexMap<&str, i64> = source.words.moves.iter().map(String::as_str).zip(0..).collect();
   let mut all = Vec::new();

   for species in source.words.species {
      let name = name_of(species);
      let index = places[name];
      let at = format!("{at}: species[{index}] ({name}).combine_moves");
      let given = entries[index]
         .get("combine_moves")
         .map_or(Some(&[][..]), |given| given.as_array().map(Vec::as_slice));
      let is_distinct =
         |moves: &[Json]| (1..moves.len()).all(|index| !moves[..index].contains(&moves[index]));
      let Some(given) = given.filter(|given| given.len() <= MAX_COMBINE_MOVES && is_distinct(given)) else {
         refuse!("{at}: a list of move names (each once), at most {MAX_COMBINE_MOVES}");
      };
      let number = |name: &Json| match name.as_text().and_then(|name| numbers.get(name)) {
         Some(number) => Ok(*number),
         None => refuse!("{at}: {} is not a move", repr(name)),
      };
      all.push(given.iter().map(number).collect::<Outcome<Vec<i64>>>()?);
   }

   Ok(all)
}

/// The first stage of every species: the one nothing transforms into.
pub fn base_stages(growth: &Growth) -> Vec<i64> {
   let count = growth.species.len();
   let mut parents: Vec<Option<usize>> = vec![None; count];

   for (index, species) in growth.species.iter().enumerate() {
      for transform in species.entries("transforms") {
         let into = number(transform, "into") as usize;

         if parents[into].is_none() && into != index {
            parents[into] = Some(index);
         }
      }
   }

   let base = |species: usize| {
      let line = std::iter::successors(Some(species), |own| parents[*own]);
      line.take(count + 1).last().unwrap_or(species) as i64
   };
   (0..count).map(base).collect()
}

/// Compiles the combination methods. Their conditions join the growth rules.
pub fn compile_combine(
   source: &CombineSource<'_>,
   growth: &mut Growth,
   structure_at: &str,
   at: &str,
) -> Outcome<Combinations> {
   let methods = method_records(source.battle.get(COMBINE_KEY), source.most_inputs, structure_at)?;
   let mut made = Combinations {
      combine_moves: combine_moves(source, at)?,
      ..Combinations::default()
   };

   if methods.is_empty() {
      return Ok(made);
   }

   let requirement = Rc::new(requirement_scope(&growth.scope, &source.words));

   for (index, record) in methods.iter().enumerate() {
      let at = format!("{structure_at}: {COMBINE_KEY}[{index}] ({})", record.name);
      let mut compiler = MethodCompiler {
         source,
         record,
         requirement: &requirement,
         growth,
         expressions: &mut made.expressions,
      };
      made.methods.push(compiler.compile(&at)?);
   }

   made.base = base_stages(growth);
   made.slot_roles = slot_roles(&slot_names(&methods));
   made.scope = Some(requirement);
   Ok(made)
}

impl MethodCompiler<'_> {
   /// Adds a condition over a record to the growth rules and returns its number.
   fn add_condition(&mut self, text: &Json, owner: &str, at: &str) -> Outcome<i64> {
      let mut rule = compile_rule(text, Some(&lead_triggers()), owner, self.requirement, at)?;
      rule.scope = Some(self.requirement.clone());
      self.growth.rules.push(rule);
      let count = self.growth.rules.len();

      if count > MAX_GROWTH_RULES {
         refuse!("{at}: more than {MAX_GROWTH_RULES} conditions in all");
      }

      Ok(count as i64 - 1)
   }

   /// The number of an item, from 1.
   fn item_number(&self, name: &Json, at: &str) -> Outcome<i64> {
      match position(self.source.items, Some(name)) {
         Some(index) => Ok(index as i64 + 1),
         None => refuse!("{at}: {} is not an item", repr(name)),
      }
   }

   /// What a slot takes.
   fn slot(&self, slot: &Json, afterwards: &str, at: &str) -> Outcome<Json> {
      let is_item = is_item_slot(slot);
      let afterwards = slot.text("afterwards").unwrap_or(afterwards);
      let given = part(slot, ITEM_KEY);
      let is_known = position(self.source.items, Some(given)).is_some();
      let takes_any = is_item && given.as_text() == Some(ANY_MATCHER) && !is_known;
      let mut items = Vec::new();

      if is_item && !takes_any {
         let alone = [given.clone()];
         let names = given.as_array().map_or(&alone[..], Vec::as_slice);
         let is_distinct = (1..names.len()).all(|index| {
            let name = plain(Some(&names[index]));
            names[..index].iter().all(|other| plain(Some(other)) != name)
         });

         if !(1..=MAX_SLOT_ITEMS).contains(&names.len()) || !is_distinct {
            refuse!(
               "{at}.{ITEM_KEY}: an item, a list of 1 to {MAX_SLOT_ITEMS} different items or {}",
               repr_text(ANY_MATCHER)
            );
         }

         let place = format!("{at}.{ITEM_KEY}");

         for name in names {
            items.push(self.item_number(name, &place)?);
         }
      }

      Ok(Json::object([
         ("kind", SLOT_KINDS[usize::from(is_item)].into()),
         ("items", Json::array(items)),
         ("any", takes_any.into()),
         ("afterwards", afterwards.into()),
      ]))
   }

   /// The expression of how many items a slot takes.
   fn quantity(&mut self, source: &Json, scope: &CombineScope, owner: &str, at: &str) -> Outcome<i64> {
      let text = match source {
         Json::Null | Json::Integer(1) => return Ok(NO_EXPRESSION),
         Json::Decimal(one) if *one == 1.0 => return Ok(NO_EXPRESSION),
         Json::Text(text) => text.clone(),
         given => integer(given, 1, MAX_QUANTITY, at)?.to_string(),
      };
      scope.compile(&text.into(), ExpressionKind::Base, self.expressions, owner, at)
   }

   /// The expression of a part that only has a value.
   fn value(&mut self, key: &str, kind: ExpressionKind, scope: &CombineScope, at: &str) -> Outcome<i64> {
      let Some(given) = self.record.source.given(key) else {
         return Ok(NO_EXPRESSION);
      };
      let at = format!("{at}.{key}");
      check_keys(given, &["value"], &at)?;
      let owner = format!("{} {key}", self.record.name);
      let place = format!("{at}.value");
      scope.compile(part(given, "value"), kind, self.expressions, &owner, &place)
   }

   /// What happens with the items consumed creatures hold.
   fn held_items(&self, at: &str) -> Outcome<&'static str> {
      let held = choice(self.record.source, HELD_KEY, &HELD_ITEMS, at)?;
      let at = format!("{at}.{HELD_KEY}");

      if held != HELD_ITEMS[0] && self.record.kind != IMMEDIATE {
         refuse!(
            "{at}: a nursery has no bag at hand; only {}",
            repr_text(HELD_ITEMS[0])
         );
      }

      if held != HELD_ITEMS[0] && !self.source.layout.roles.iter().any(|role| role == HELD_ROLE) {
         refuse!("{at}: the monster layout has no {HELD_ROLE} role");
      }

      Ok(held)
   }

   fn compile(&mut self, at: &str) -> Outcome<Json> {
      let record = self.record;
      let source = record.source;
      let requirement = self.requirement.clone();
      let words = &self.source.words;
      let mut scope = CombineScope::of_method(record, self.growth, requirement, words, at)?;
      let afterwards = choice(source, "afterwards", &AFTERWARDS, at)?;
      let mut takes = Vec::new();
      let mut conditions = Vec::new();

      for (index, slot) in record.slots.iter().enumerate() {
         takes.push(self.slot(slot, afterwards, &format!("{at}.inputs.slots[{index}]"))?);
      }

      for (index, slot) in record.slots.iter().enumerate() {
         let owner = format!("{COMBINE_KEY}:{}.{}", record.name, record.roles[index]);
         let place = format!("{at}.inputs.slots[{index}].requires");
         conditions.push(match slot.given("requires") {
            Some(text) => self.add_condition(text, &owner, &place)?,
            None => NO_EXPRESSION,
         });
      }

      for (index, (slot, take)) in record.slots.iter().zip(&mut takes).enumerate() {
         let owner = format!("{} {} quantity", record.name, record.roles[index]);
         let place = format!("{at}.inputs.slots[{index}].{QUANTITY_KEY}");
         let quantity = self.quantity(part(slot, QUANTITY_KEY), &scope, &owner, &place)?;
         take.set(QUANTITY_KEY, quantity);
      }

      let held = self.held_items(at)?;
      let odds = self.value("odds", ExpressionKind::Base, &scope, at)?;
      let fee = self.value("fee", ExpressionKind::Fee, &scope, at)?;
      let default_level = DEFAULT_LEVEL.into();
      let level = scope.compile(
         source.get("level").unwrap_or(&default_level),
         ExpressionKind::Level,
         self.expressions,
         &format!("{} level", record.name),
         &format!("{at}.level"),
      )?;
      let tables = self.tables(source.get("tables"), &format!("{at}.tables"))?;

      // The list of results is checked before who chooses among them.
      if source
         .list("results")
         .is_none_or(|results| !(1..=MAX_RULES).contains(&results.len()))
      {
         refuse!("{at}.results: 1 to {MAX_RULES} result rules");
      }

      let chooser = choice(source, RESULT_CHOOSER_KEY, &RESULT_CHOOSERS, at)?;
      let offers = chooser != RESULT_CHOOSERS[0];
      let rules = self.results(&scope, &tables, offers, at)?;
      let delivery = choice(source, "delivery", &DELIVERIES, at)?;
      let allows_eggs = flag_or(source, "allow_eggs", false, at)?;

      if source.has("cycle_steps") && delivery != EGG {
         refuse!("{at}.cycle_steps: only a method delivering eggs counts egg cycles");
      }

      let cycle_steps = integer_or(
         source,
         "cycle_steps",
         DEFAULT_CYCLE_STEPS,
         (1, MAX_CYCLE_STEPS),
         &format!("{at}.cycle_steps"),
      )?;
      let moves = self.moves(source.get("moves"), &format!("{at}.moves"))?;
      let lists = self.lists(source.get(LISTS_KEY), &mut scope, &format!("{at}.{LISTS_KEY}"))?;
      let from_boxes = flag_or(source, FROM_BOXES_KEY, false, at)?;

      if from_boxes && record.kind == KINDS[0] {
         refuse!("{at}.{FROM_BOXES_KEY}: a nursery method takes the records left in its nursery");
      }

      let flags = [
         (super::common::is_true(&moves, "fill"), FILLS),
         (allows_eggs, ALLOWS_EGGS),
         (super::common::is_true(&moves, "push"), PUSHES),
         (from_boxes, TAKES_FROM_BOXES),
      ];
      let flags: i64 = flags
         .iter()
         .filter(|(is_set, _)| *is_set)
         .map(|(_, flag)| flag)
         .sum();
      let empty = Json::Object(Default::default());
      let shown = source.given("messages").unwrap_or(&empty);
      let place = format!("{at}.messages");
      let label = self
         .source
         .texts
         .text(&record.label.as_str().into(), &format!("{at}.label"))?;
      check_keys(shown, &MESSAGE_MOMENTS, &place)?;
      let messages = message_numbers(shown, &MESSAGE_MOMENTS, self.source.messages, &place)?;
      let records = record
         .records
         .iter()
         .map(|place| place.map_or(Json::Null, Json::from));
      Ok(Json::object([
         ("name", record.name.into()),
         ("label", record.label.as_str().into()),
         ("kind", record.kind.into()),
         ("min", record.least.into()),
         ("max", record.most.into()),
         ("roles", Json::array(record.roles.iter().copied())),
         ("records", Json::array(records)),
         ("label_text", label),
         ("slots", Json::array(conditions)),
         ("takes", Json::Array(takes)),
         (HELD_KEY, held.into()),
         (
            "requires",
            Json::array(record.slots.iter().map(|slot| part(slot, "requires").clone())),
         ),
         ("odds", odds.into()),
         ("fee", fee.into()),
         ("level", level.into()),
         ("tables", Json::Object(tables.into_iter().collect())),
         ("rules", Json::Array(rules)),
         ("afterwards", afterwards.into()),
         (RESULT_CHOOSER_KEY, chooser.into()),
         ("delivery", delivery.into()),
         ("allow_eggs", allows_eggs.into()),
         (FROM_BOXES_KEY, from_boxes.into()),
         ("moves", moves),
         (LISTS_KEY, Json::Array(lists)),
         ("flags", flags.into()),
         (
            "cycle_steps",
            if delivery == EGG { cycle_steps } else { 0 }.into(),
         ),
         ("messages", Json::array(messages)),
         ("message_keys", shown.clone()),
      ]))
   }
}
