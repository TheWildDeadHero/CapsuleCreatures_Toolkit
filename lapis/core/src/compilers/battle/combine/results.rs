//! What a combination makes: recipes, tables of species groups and expressions.

use indexmap::IndexMap;

use super::scope::{CombineScope, ExpressionKind, field_names};
use super::{
   ANY_MATCHER, EVERY, ITEM_KEY, MethodCompiler, NO_EXPRESSION, NO_RESULT, PICK_CHOICES, PICK_ELSE,
   RESULT_CHOOSER_KEY, RESULT_CHOOSERS, RULE_KINDS, WEIGHT_KEY,
};
use crate::compilers::battle::common::{
   NONE8, NONE16, check_keys, integer, integer_or, is_lower_name, joined, name_of, number, part, position,
};
use crate::compilers::battle::field::is_written;
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// What an input of a recipe is compared by.
pub const MATCHER_KINDS: [&str; 6] = ["species", "field", TYPE_KEY, ANY_MATCHER, "when", ITEM_KEY];

/// The key of a table by type.
pub const TYPE_KEY: &str = "type";

/// The order of a pick that is the species' own.
pub const ORDER_INDEX: &str = "index";

/// Most tables of a method.
pub const MAX_TABLES: usize = 8;

/// Most cells of a table.
pub const MAX_CELLS: usize = 1024;

/// Most results of a method.
pub const MAX_RULES: usize = 32;

/// The parts a chance is out of when it does not say.
pub const DEFAULT_OUT_OF: i64 = 100;

/// Most parts a chance is out of.
pub const MAX_OUT_OF: i64 = NONE16;

/// Highest weight of a result.
pub const MAX_WEIGHT: i64 = NONE16;

/// The keys of a table.
const TABLE_KEYS: [&str; 4] = ["key", "inputs", "symmetric", "cells"];

/// The keys of a result.
const RULE_KEYS: [&str; 8] = [
   "recipe",
   "result",
   "table",
   "pick",
   "expression",
   "when",
   "chance",
   WEIGHT_KEY,
];

/// The keys of a chance.
const CHANCE_KEYS: [&str; 2] = ["value", "out_of"];

/// The keys of a pick.
const PICK_KEYS: [&str; 4] = ["where", "order", "choose", "else"];

/// The position of a species field.
fn field_position(fields: &[Json], name: &str) -> Option<usize> {
   fields.iter().position(|field| name_of(field) == name)
}

/// The number of a name or a value.
fn number_of(value: &Json, key: &str, fields: &[Json], types: &[String], at: &str) -> Outcome<i64> {
   if key == TYPE_KEY {
      return match position(types, Some(value)) {
         Some(number) => Ok(number as i64),
         None => refuse!("{at}: {} is not a type ({})", repr(value), types.join(", ")),
      };
   }

   let field = field_position(fields, key).map_or(&Json::Null, |index| &fields[index]);
   let Some(name) = value.as_text() else {
      return integer(value, 0, number(field, "max"), at);
   };
   let values = field.entries("values");

   match values.iter().position(|own| own.as_text() == Some(name)) {
      Some(number) => Ok(number as i64),
      None => refuse!(
         "{at}: {} is not a value of {} ({})",
         repr_text(name),
         repr_text(key),
         joined(values.iter().filter_map(Json::as_text), "none")
      ),
   }
}

/// A list's or a choice's position with what a message says when it is another.
pub(super) fn choice(entry: &Json, key: &str, options: &[&'static str], at: &str) -> Outcome<&'static str> {
   let found = match entry.get(key) {
      None => Some(0),
      given => position(options, given),
   };

   match found {
      Some(index) => Ok(options[index]),
      None => refuse!("{at}.{key}: one of {}", options.join(", ")),
   }
}

impl MethodCompiler<'_> {
   /// Compiles the tables of a method.
   pub(super) fn tables(&self, source: Option<&Json>, at: &str) -> Outcome<IndexMap<String, Json>> {
      let mut tables = IndexMap::new();
      let Some(source) = source.filter(|source| !source.is_null()) else {
         return Ok(tables);
      };
      let Some(source) = source.as_object().filter(|source| source.len() <= MAX_TABLES) else {
         refuse!("{at}: {{name: table}}, at most {MAX_TABLES}");
      };

      for (name, table) in source {
         let at = format!("{at}.{name}");

         if !is_lower_name(name) {
            refuse!("{at}: a table's name is a lower-case identifier");
         }

         tables.insert(name.clone(), self.table(table, &at)?);
      }

      Ok(tables)
   }

   fn table(&self, table: &Json, at: &str) -> Outcome<Json> {
      check_keys(table, &TABLE_KEYS, at)?;
      let fields = self.source.words.species_fields;
      let roles = &self.record.roles;
      let given = table.text("key").unwrap_or_default();
      let is_type = given == TYPE_KEY;
      let field = field_position(fields, given);

      if !is_type && field.is_none() {
         refuse!(
            "{at}.key: a species field ({}) or {}",
            field_names(fields, "none declared"),
            repr_text(TYPE_KEY)
         );
      }

      let missing = Json::array([0, 1]);
      let inputs = table.get("inputs").unwrap_or(&missing);
      let slot = |value: &Json| {
         let slot = value.as_integer().or(value.as_bool().map(i64::from))?;
         usize::try_from(slot).ok().filter(|slot| *slot < roles.len())
      };
      let slots = match inputs.as_array().map(Vec::as_slice) {
         Some([first, second]) => slot(first).zip(slot(second)).filter(|(a, b)| a != b),
         _ => None,
      };
      let Some(slots) = slots else {
         refuse!(
            "{at}.inputs: two different input slots (0 to {})",
            roles.len() as i64 - 1
         );
      };

      if [slots.0, slots.1]
         .iter()
         .any(|slot| self.record.records[*slot].is_none())
      {
         refuse!("{at}.inputs: a table is keyed by records' species, not by an item slot");
      }

      let is_symmetric = crate::compilers::battle::common::flag_or(table, "symmetric", true, at)?;
      let cells = match table.get("cells") {
         None => Some(&[][..]),
         Some(cells) => cells
            .as_array()
            .map(Vec::as_slice)
            .filter(|cells| cells.len() <= MAX_CELLS),
      };
      let Some(cells) = cells else {
         refuse!("{at}.cells: a list of [a, b, value], at most {MAX_CELLS}");
      };
      let mut seen = std::collections::HashSet::new();
      let mut rows = Vec::new();

      for (index, cell) in cells.iter().enumerate() {
         let at = format!("{at}.cells[{index}]");
         let Some([first, second, value]) = cell.as_array().map(Vec::as_slice) else {
            refuse!("{at}: [a, b, value]");
         };
         let number = |value: &Json| number_of(value, given, fields, self.source.words.types, &at);
         let (a, b, value) = (number(first)?, number(second)?, number(value)?);
         let pair = if is_symmetric {
            (a.min(b), a.max(b))
         } else {
            (a, b)
         };

         if !seen.insert(pair) {
            refuse!("{at}: the pair {}, {} is given twice", repr(first), repr(second));
         }

         rows.push(Json::array([a, b, value]));
      }

      Ok(Json::object([
         ("key", given.into()),
         ("key_kind", i64::from(is_type).into()),
         ("field", field.map_or(NONE8, |field| field as i64).into()),
         ("inputs", inputs.clone()),
         ("symmetric", is_symmetric.into()),
         ("cells", Json::Array(rows)),
         ("names", Json::array(cells.iter().cloned())),
      ]))
   }

   /// What an input of a recipe must be: a kind, a field and a value.
   fn matcher(&mut self, value: &Json, owner: &str, at: &str) -> Outcome<Json> {
      let species = self.source.species_numbers;
      let made = |kind: &str, field: i64, value: i64| {
         let kind = MATCHER_KINDS
            .iter()
            .position(|own| *own == kind)
            .unwrap_or_default();
         Ok(Json::array([kind as i64, field, value]))
      };

      if let Some(name) = value.as_text() {
         return match species.get(name) {
            None if name == ANY_MATCHER => made(ANY_MATCHER, NONE8, 0),
            None => refuse!("{at}: {} is not a species", repr_text(name)),
            Some(number) => made(MATCHER_KINDS[0], NONE8, *number),
         };
      }

      let entry = value.as_object().filter(|entry| entry.len() == 1);
      let Some((key, value)) = entry.and_then(|entry| entry.iter().next()) else {
         refuse!(
            "{at}: a species name, {}, {{FIELD: VALUE}}, {{\"type\": TYPE}}, {{\"{ITEM_KEY}\": ITEM}} or {{\"when\": \
             EXPR}}",
            repr_text(ANY_MATCHER)
         );
      };
      let fields = self.source.words.species_fields;
      let types = self.source.words.types;
      let field = field_position(fields, key);

      match (key.as_str(), field) {
         ("when", None) => {
            let at = format!("{at}.when");

            if !is_written(value) {
               refuse!("{at}: an expression over the input's record");
            }

            made("when", NONE8, self.add_condition(value, owner, &at)?)
         }
         (ITEM_KEY, None) => made(
            ITEM_KEY,
            NONE8,
            self.item_number(value, &format!("{at}.{ITEM_KEY}"))?,
         ),
         (TYPE_KEY, _) => made(TYPE_KEY, NONE8, number_of(value, key, fields, types, at)?),
         (_, Some(field)) => made("field", field as i64, number_of(value, key, fields, types, at)?),
         _ => refuse!(
            "{at}: {} is not a species field ({})",
            repr_text(key),
            field_names(fields, "none declared")
         ),
      }
   }

   fn pick(&mut self, source: Option<&Json>, scope: &CombineScope, owner: &str, at: &str) -> Outcome<Json> {
      let source = match source {
         None | Some(Json::Null) => Json::Object(Default::default()),
         Some(Json::Text(text)) => Json::object([("where", text.as_str().into())]),
         Some(source) => source.clone(),
      };
      check_keys(&source, &PICK_KEYS, at)?;
      let condition = match source.given("where") {
         None => NO_EXPRESSION,
         Some(text) => scope.compile(
            text,
            ExpressionKind::Pick,
            self.expressions,
            owner,
            &format!("{at}.where"),
         )?,
      };
      let fields = self.source.words.species_fields;
      let order = source.get("order").map_or(Some(ORDER_INDEX), Json::as_text);
      let order = order.unwrap_or_default();
      let field = field_position(fields, order);

      if order != ORDER_INDEX && field.is_none() {
         refuse!(
            "{at}.order: {} or a species field ({})",
            repr_text(ORDER_INDEX),
            field_names(fields, "none")
         );
      }

      let choose = choice(&source, "choose", &PICK_CHOICES, at)?;
      let other = choice(&source, "else", &PICK_ELSE, at)?;
      let field = field.filter(|_| order != ORDER_INDEX);
      Ok(Json::object([
         ("where", condition.into()),
         ("order", field.map_or(NONE8, |field| field as i64).into()),
         ("order_name", order.into()),
         ("choose", choose.into()),
         ("else", other.into()),
      ]))
   }

   /// The expression of a result's chance, and what it is out of.
   fn chance(
      &mut self,
      source: Option<&Json>,
      scope: &CombineScope,
      owner: &str,
      at: &str,
   ) -> Outcome<(i64, i64)> {
      let Some(source) = source.filter(|source| !source.is_null()) else {
         return Ok((NO_EXPRESSION, 1));
      };
      check_keys(source, &CHANCE_KEYS, at)?;
      let out_of = integer_or(
         source,
         "out_of",
         DEFAULT_OUT_OF,
         (1, MAX_OUT_OF),
         &format!("{at}.out_of"),
      )?;
      let place = format!("{at}.value");
      let value = part(source, "value");
      let chance = scope.compile(value, ExpressionKind::Base, self.expressions, owner, &place)?;
      Ok((chance, out_of))
   }

   fn weight(&mut self, source: Option<&Json>, scope: &CombineScope, owner: &str, at: &str) -> Outcome<i64> {
      let text = match source {
         None | Some(Json::Null) => return Ok(NO_EXPRESSION),
         Some(Json::Text(text)) => text.clone(),
         Some(given) => integer(given, 1, MAX_WEIGHT, at)?.to_string(),
      };
      scope.compile(&text.into(), ExpressionKind::Fee, self.expressions, owner, at)
   }

   /// Compiles the results of a method.
   pub(super) fn results(
      &mut self,
      scope: &CombineScope,
      tables: &IndexMap<String, Json>,
      offers: bool,
      at: &str,
   ) -> Outcome<Vec<Json>> {
      let method = self.record.source;
      let Some(results) = method
         .list("results")
         .filter(|results| (1..=MAX_RULES).contains(&results.len()))
      else {
         refuse!("{at}.results: 1 to {MAX_RULES} result rules");
      };
      let mut rules = Vec::new();

      for (index, result) in results.iter().enumerate() {
         let place = format!("{at}.results[{index}]");
         rules.push(self.result(result, index, scope, tables, offers, &place)?);
      }

      Ok(rules)
   }

   fn result(
      &mut self,
      entry: &Json,
      index: usize,
      scope: &CombineScope,
      tables: &IndexMap<String, Json>,
      offers: bool,
      at: &str,
   ) -> Outcome<Json> {
      check_keys(entry, &RULE_KEYS, at)?;
      let kinds: Vec<&str> = RULE_KINDS.into_iter().filter(|kind| entry.has(kind)).collect();
      let [kind] = kinds[..] else {
         refuse!("{at}: one of recipe (with result), table (with pick) or expression");
      };
      let method = self.record.name;
      let owner = format!("{method} rule {index}");
      let mut rule = Json::object([
         ("kind", kind.into()),
         ("when", NO_EXPRESSION.into()),
         ("expr", NO_EXPRESSION.into()),
         ("matchers", Json::Array(Vec::new())),
         ("table", Json::Null),
         ("result", NO_RESULT.into()),
         ("pick", Json::Null),
      ]);

      if let Some(text) = entry.get("when") {
         let (owner, at) = (format!("{owner} when"), format!("{at}.when"));
         let when = scope.compile(text, ExpressionKind::Base, self.expressions, &owner, &at)?;
         rule.set("when", when);
      }

      let place = format!("{at}.chance");
      let (chance, out_of) = self.chance(entry.get("chance"), scope, &format!("{owner} chance"), &place)?;
      rule.set("chance", chance);
      rule.set("out_of", out_of);

      if entry.has(WEIGHT_KEY) && !offers {
         refuse!(
            "{at}.{WEIGHT_KEY}: only a method whose {RESULT_CHOOSER_KEY} is not {} weighs its results",
            repr_text(RESULT_CHOOSERS[0])
         );
      }

      let place = format!("{at}.{WEIGHT_KEY}");
      let weight = self.weight(entry.get(WEIGHT_KEY), scope, &format!("{owner} weight"), &place)?;
      rule.set(WEIGHT_KEY, weight);

      match kind {
         "recipe" => self.recipe(entry, index, &mut rule, at)?,
         "table" => {
            let given = part(entry, "table");
            let found = given.as_text().and_then(|name| tables.get_index_of(name));
            let Some(number) = found else {
               refuse!(
                  "{at}.table: one of the method's tables ({})",
                  joined(tables.keys(), "none")
               );
            };
            rule.set("table", number);
            rule.set("table_name", given.clone());
            let place = format!("{at}.pick");
            let pick = self.pick(entry.get("pick"), scope, &format!("{owner} pick"), &place)?;

            if pick.text("choose") == Some(EVERY) && !offers {
               refuse!(
                  "{at}.pick.choose: {} needs a method whose {RESULT_CHOOSER_KEY} is not {}",
                  repr_text(EVERY),
                  repr_text(RESULT_CHOOSERS[0])
               );
            }

            rule.set("pick", pick);
         }
         _ => {
            let (owner, at) = (format!("{owner} expression"), format!("{at}.expression"));
            let text = part(entry, "expression");
            let expression = scope.compile(text, ExpressionKind::Base, self.expressions, &owner, &at)?;
            rule.set("expr", expression);
         }
      }

      if kind != "recipe" && entry.has("result") {
         refuse!("{at}.result: only a recipe names its result");
      }

      if kind != "table" && entry.has("pick") {
         refuse!("{at}.pick: only a table rule picks");
      }

      Ok(rule)
   }

   fn recipe(&mut self, entry: &Json, index: usize, rule: &mut Json, at: &str) -> Outcome<()> {
      let (least, most) = (self.record.least, self.record.most);
      let Some(inputs) = entry
         .list("recipe")
         .filter(|inputs| (least..=most).contains(&(inputs.len() as i64)))
      else {
         refuse!("{at}.recipe: {least} to {most} matchers (one per input)");
      };
      let owner = format!("{}:{} rule {index}", super::COMBINE_KEY, self.record.name);
      let mut matchers = Vec::new();

      for (place, input) in inputs.iter().enumerate() {
         matchers.push(self.matcher(input, &owner, &format!("{at}.recipe[{place}]"))?);
      }

      let result = part(entry, "result");
      let Some(number) = result
         .as_text()
         .and_then(|name| self.source.species_numbers.get(name))
      else {
         refuse!("{at}.result: a species");
      };
      rule.set("matchers", Json::Array(matchers));
      rule.set("result", *number);
      rule.set("result_name", result.clone());
      Ok(())
   }
}
