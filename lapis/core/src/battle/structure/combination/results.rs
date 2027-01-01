//! What a combination makes: the tables of groups and the result rules, in order.

use super::{RESULTS_KEY, TABLES_KEY, VALUE_KEY, name_of, rule_kind, rules_of, tables_of};
use crate::battle::Kind;
use crate::battle::project::BattleProject;
use crate::battle::renames::records_of;
use crate::battle::structure::calls::number_or_name;
use crate::battle::structure::{moved_place, place_in, set_or_remove};
use crate::compilers::battle::combine::{
   DEFAULT_OUT_OF, MAX_CELLS, MAX_RULES, RULE_KINDS, TYPE_KEY, WEIGHT_KEY,
};
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// The weight of a rule that gives none.
pub const DEFAULT_WEIGHT: i64 = 1;

const KEY_KEY: &str = "key";
const CELLS_KEY: &str = "cells";
const SYMMETRIC_KEY: &str = "symmetric";
const TABLE_KEY: &str = RULE_KINDS[1];

/// The cells of a table as text: the key values of the first and the second input, and the group.
pub fn cells_of(table: &Json) -> Vec<[String; 3]> {
   let cells = table.entries(CELLS_KEY).iter();
   let read = |cell: &Json| match cell.as_array().map(Vec::as_slice) {
      Some([first, second, group]) => Some([plain(first), plain(second), plain(group)]),
      _ => None,
   };
   cells.filter_map(read).collect()
}

/// Whether a table's pairs count in either order.
pub fn is_symmetric(table: &Json) -> bool {
   table.get(SYMMETRIC_KEY).and_then(Json::as_bool) != Some(false)
}

/// A rule's weight from what was typed; nothing for the usual one.
pub fn parse_weight(text: &str) -> Option<Json> {
   let weight = number_or_name(text.trim());
   Some(weight).filter(|weight| *weight != "".into() && *weight != DEFAULT_WEIGHT.into())
}

/// A table of a method.
pub(super) fn table_of<'a>(method: &'a Json, table: &str) -> Outcome<&'a Json> {
   let tables = tables_of(method);

   match tables.iter().find(|(name, _)| *name == table) {
      Some((_, table)) => Ok(table),
      None => {
         let names: Vec<&String> = tables.iter().map(|(name, _)| *name).collect();
         refuse!(
            "no table {} in {} (tables: {})",
            repr_text(table),
            name_of(method),
            crate::battle::structure::listed(&names)
         )
      }
   }
}

fn table_mut<'a>(method: &'a mut Json, table: &str) -> Option<&'a mut Json> {
   method.get_mut(TABLES_KEY)?.get_mut(table)
}

/// Checks the place of a rule.
fn check_rule(method: &Json, rule: i64) -> Outcome<usize> {
   let count = rules_of(method).len();

   match usize::try_from(rule).ok().filter(|rule| *rule < count) {
      Some(rule) => Ok(rule),
      None => refuse!(
         "rule {rule}: {} has rules 0 to {}",
         name_of(method),
         count as i64 - 1
      ),
   }
}

/// The place in a method's list of one of its rules; entries that are no rules have none.
fn place_of_rule(rules: &[Json], rule: usize) -> Option<usize> {
   let mut places = (0..rules.len()).filter(|place| rules[*place].as_object().is_some());
   places.nth(rule)
}

impl BattleProject {
   /// The values the key of a table takes: a field's words, or the types. None for a field of numbers.
   pub fn table_key_values(&self, key: &str) -> Vec<String> {
      if key == TYPE_KEY {
         return self.names(Kind::Types);
      }

      let fields = self.species_fields();
      let field = fields.into_iter().find(|field| field.name == key);
      field.map(|field| field.values).unwrap_or_default()
   }

   fn checked_table_name(&self, method: &Json, name: &str, current: Option<&str>) -> Outcome<String> {
      let name = name.trim();
      let is_taken = Some(name) != current && tables_of(method).iter().any(|(own, _)| *own == name);

      if name.is_empty() || is_taken {
         refuse!("a table needs a name of its own (got {})", repr_text(name));
      }

      Ok(name.to_string())
   }

   /// Adds an empty table by a species field or by type, inside a step of the battle.
   pub fn add_combine_table(&self, name: &str, table: &str, key: &str) -> Outcome<()> {
      let table = self.checked_table_name(&self.combine_method(name)?, table, None)?;
      self.amend_combine_method(name, |method| {
         let empty = Json::object([(KEY_KEY, key.into()), (CELLS_KEY, Json::Array(Vec::new()))]);
         method.object_or_new(TABLES_KEY).set(&table, empty);
         Ok(())
      })
   }

   /// Removes a table no rule uses, inside a step of the battle.
   pub fn remove_combine_table(&self, name: &str, table: &str) -> Outcome<()> {
      let method = self.combine_method(name)?;
      table_of(&method, table)?;
      let rules = rules_of(&method).into_iter().enumerate();
      let users = rules.filter(|(_, rule)| rule.text(TABLE_KEY) == Some(table));
      let users: Vec<String> = users.map(|(place, _)| place.to_string()).collect();

      if !users.is_empty() {
         refuse!(
            "table {} is used by rule(s) {}",
            repr_text(table),
            users.join(", ")
         );
      }

      self.amend_combine_method(name, |method| {
         let tables = method.object_or_new(TABLES_KEY);
         tables.remove(table);

         if !tables.is_true() {
            method.remove(TABLES_KEY);
         }

         Ok(())
      })
   }

   /// Renames a table, and in the rules that use it, inside a step of the battle.
   pub fn rename_combine_table(&self, name: &str, old: &str, new: &str) -> Outcome<()> {
      let method = self.combine_method(name)?;
      table_of(&method, old)?;
      let new = self.checked_table_name(&method, new, Some(old))?;
      self.amend_combine_method(name, |method| {
         let tables = method.get(TABLES_KEY).and_then(Json::as_object);
         let tables = tables.into_iter().flatten().map(|(key, table)| {
            let key = if key == old { &new } else { key };
            (key.clone(), table.clone())
         });
         let tables = Json::Object(tables.collect());
         method.set(TABLES_KEY, tables);

         for rule in records_of(method, RESULTS_KEY).filter(|rule| rule.text(TABLE_KEY) == Some(old)) {
            rule.set(TABLE_KEY, new.as_str());
         }

         Ok(())
      })
   }

   fn amend_combine_table(
      &self,
      name: &str,
      table: &str,
      change: impl FnOnce(&mut Json) -> Outcome<()>,
   ) -> Outcome<()> {
      table_of(&self.combine_method(name)?, table)?;
      self.amend_combine_method(name, |method| table_mut(method, table).map_or(Ok(()), change))
   }

   /// Sets what a table is by, inside a step of the battle.
   pub fn set_combine_table_key(&self, name: &str, table: &str, key: &str) -> Outcome<()> {
      self.amend_combine_table(name, table, |table| {
         table.set(KEY_KEY, key);
         Ok(())
      })
   }

   /// Sets whether the two inputs of a table may change places, inside a step of the battle.
   pub fn set_combine_table_symmetric(&self, name: &str, table: &str, is_symmetric: bool) -> Outcome<()> {
      self.amend_combine_table(name, table, |table| {
         set_or_remove(table, SYMMETRIC_KEY, (!is_symmetric).then(|| false.into()));
         Ok(())
      })
   }

   /// Sets the group of a pair in a table, or none, inside a step of the battle.
   pub fn set_combine_cell(
      &self,
      name: &str,
      table: &str,
      (first, second): (&Json, &Json),
      group: Option<Json>,
   ) -> Outcome<()> {
      self.amend_combine_table(name, table, |table| {
         let is_symmetric = is_symmetric(table);
         let cells = table.list_or_new(CELLS_KEY);
         cells.retain(|cell| {
            let Some([a, b, _]) = cell.as_array().map(Vec::as_slice) else {
               return true;
            };
            let is_pair = (a, b) == (first, second) || (is_symmetric && (b, a) == (first, second));
            !is_pair
         });
         let Some(group) = group else {
            return Ok(());
         };

         if cells.len() >= MAX_CELLS {
            refuse!("a table holds at most {MAX_CELLS} cells");
         }

         cells.push(Json::array([first.clone(), second.clone(), group]));
         Ok(())
      })
   }

   /// Adds a result rule, inside a step of the battle; last without a place.
   pub fn add_combine_rule(&self, name: &str, rule: Json, index: Option<i64>) -> Outcome<()> {
      let method = self.combine_method(name)?;

      if rules_of(&method).len() >= MAX_RULES {
         refuse!("at most {MAX_RULES} rules");
      }

      if rule_kind(&rule).is_empty() {
         refuse!("a rule is one of {}", RULE_KINDS.join(", "));
      }

      self.amend_combine_method(name, |method| {
         let rules = method.list_or_new(RESULTS_KEY);
         rules.insert(place_in(rules.len(), index), rule);
         Ok(())
      })
   }

   /// Removes a result rule, inside a step of the battle. The last one stays.
   pub fn remove_combine_rule(&self, name: &str, rule: i64) -> Outcome<()> {
      let method = self.combine_method(name)?;
      let rule = check_rule(&method, rule)?;

      if rules_of(&method).len() == 1 {
         refuse!("a method needs a result rule");
      }

      self.amend_combine_method(name, |method| {
         let rules = method.list_or_new(RESULTS_KEY);

         if let Some(place) = place_of_rule(rules, rule) {
            rules.remove(place);
         }

         Ok(())
      })
   }

   /// Moves a result rule up or down, inside a step of the battle.
   pub fn move_combine_rule(&self, name: &str, rule: i64, distance: isize) -> Outcome<()> {
      let method = self.combine_method(name)?;
      let rule = check_rule(&method, rule)?;
      let Some(to) = moved_place(rule, distance, rules_of(&method).len()) else {
         return Ok(());
      };
      self.amend_combine_method(name, |method| {
         let rules = method.list_or_new(RESULTS_KEY);

         if let (Some(from), Some(to)) = (place_of_rule(rules, rule), place_of_rule(rules, to)) {
            rules.swap(from, to);
         }

         Ok(())
      })
   }

   /// Sets a part of a result rule, or removes it, inside a step of the battle.
   pub fn set_combine_rule(&self, name: &str, rule: i64, part: &str, value: Option<Json>) -> Outcome<()> {
      let rule = check_rule(&self.combine_method(name)?, rule)?;
      self.amend_combine_method(name, |method| {
         if let Some(rule) = records_of(method, RESULTS_KEY).nth(rule) {
            let value = value.filter(|value| !value.is_null() && *value != "".into());
            set_or_remove(rule, part, value);
         }

         Ok(())
      })
   }

   /// Sets how often a result rule counts, inside a step of the battle; always when the expression is empty.
   pub fn set_combine_chance(
      &self,
      name: &str,
      rule: i64,
      expression: &str,
      out_of: Option<i64>,
   ) -> Outcome<()> {
      let text = Some(expression.trim()).filter(|text| !text.is_empty());
      let chance = text.map(|text| {
         let mut chance = Json::object([(VALUE_KEY, text.into())]);

         if let Some(out_of) = out_of.filter(|out_of| *out_of != DEFAULT_OUT_OF) {
            chance.set("out_of", out_of);
         }

         chance
      });
      self.set_combine_rule(name, rule, "chance", chance)
   }

   /// Sets how much a result rule counts among those offered, inside a step of the battle.
   pub fn set_combine_weight(&self, name: &str, rule: i64, text: &str) -> Outcome<()> {
      self.set_combine_rule(name, rule, WEIGHT_KEY, parse_weight(text))
   }
}
