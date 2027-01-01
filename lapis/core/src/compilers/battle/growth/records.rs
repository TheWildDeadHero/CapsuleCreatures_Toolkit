//! What the engine reads from a creature's record: its form, its stats, the values rules see, and what those rules
//! make of it. A record is an object with the values of its roles; `species` can name its species.

use indexmap::IndexMap;

use super::rules::Rule;
use super::scope::RolePart;
use super::training::TRAINING_ROLE;
use super::{BASE_FORM, ITEM_INPUT, ITEM_TRIGGERS, STAT_PREFIX, TRIGGER_INPUT, TRIGGERS, takes_item};
use crate::compilers::battle::CompiledBattle;
use crate::compilers::battle::common::{NONE8, PERCENT, U16_MAX, name_of, number, part};
use crate::compilers::battle::progression::{
   DERIVED, HALF_BITS, HALF_MASK, SPECIES_PREFIX, kind_of, role_inputs,
};
use crate::compilers::ruleset::evaluate;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::python_text::whole_number;
use crate::refuse;

/// The roles with a value for each stat.
const STAT_ROLES: [&str; 3] = ["stat_genes", TRAINING_ROLE, "stat_awaken"];

/// The base of whole numbers in texts.
const DECIMAL: u32 = 10;

/// What a form changes of its species.
const FORM_PARTS: [&str; 5] = ["base", "types", "passives", "front", "back"];

/// What happens to a creature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
   /// Nothing: the rule that blocks every change holds.
   Blocked,
   /// It becomes another species.
   Species {
      /// The species.
      into: String,
      /// A second creature made beside it.
      also: Option<String>,
      /// Whether its held item is used up.
      takes_item: bool,
   },
   /// It takes another form.
   Form {
      /// The form's number.
      number: i64,
      /// Its name.
      name: String,
   },
}

/// A value as a whole number, as Python's `int` reads it.
pub fn as_whole(value: &Json) -> Outcome<i64> {
   let found = match value {
      Json::Integer(value) => Some(*value),
      Json::Bool(value) => Some(i64::from(*value)),
      Json::Decimal(value) => Some(*value as i64),
      Json::Text(text) => match whole_number(text, DECIMAL).and_then(|value| i64::try_from(value).ok()) {
         Some(value) => Some(value),
         None => refuse!("invalid literal for int() with base 10: {}", repr_text(text)),
      },
      _ => None,
   };
   let kind = match value {
      Json::Null => "NoneType",
      Json::Array(_) => "list",
      _ => "dict",
   };
   found.ok_or_else(|| {
      StudioError::new(format!(
         "int() argument must be a string, a bytes-like object or a real number, not '{kind}'"
      ))
   })
}

/// A value the game gives: a number or one of its words, and its default when it is left out.
pub fn context_value(own: &Json, context: &Json) -> Outcome<i64> {
   let value = context.get(name_of(own)).unwrap_or(part(own, "default"));

   if value.as_text().is_none() {
      return as_whole(value);
   }

   match own.entries("values").iter().position(|word| word == value) {
      Some(place) => Ok(place as i64),
      None => refuse!("{} is not in list", repr(value)),
   }
}

/// The value of a record's role; 0 when it has none.
fn role_value(record: &Json, role: &str) -> Outcome<i64> {
   record.get(role).map_or(Ok(0), as_whole)
}

impl CompiledBattle {
   /// The place of a record's species.
   pub fn species_of(&self, record: &Json) -> Outcome<usize> {
      let index = match record.get("species") {
         Some(name) => self.species.iter().position(|own| own.get("name") == Some(name)),
         None => {
            let key = role_value(record, "species_key")?;
            self.species.iter().position(|own| number(own, "key") == key)
         }
      };

      match (index, record.get("species")) {
         (Some(index), _) => Ok(index),
         (None, Some(name)) => refuse!("{} is not in list", repr(name)),
         (None, None) => refuse!(""),
      }
   }

   /// The values expressions of derived roles read from a record.
   pub fn record_inputs(&self, record: &Json) -> Outcome<IndexMap<String, i64>> {
      let mut values = IndexMap::new();

      for (name, input) in role_inputs(&self.layout) {
         let value = role_value(record, &input.role)?;
         values.insert(name, (value >> input.shift) & input.highest);
      }

      let key = role_value(record, "species_key")?;
      let species = self.species.iter().rfind(|own| number(own, "key") == key);

      for field in &self.species_fields {
         let name = name_of(field);
         let value = match species {
            Some(species) => number(part(species, "fields"), name),
            None => number(field, "default"),
         };
         values.insert(format!("{SPECIES_PREFIX}{name}"), value);
      }

      Ok(values)
   }

   /// The value of a derived role: one number, a list, or a number for every stat.
   fn derived_value(&self, entry: &Json, values: &mut IndexMap<String, i64>) -> Outcome<Json> {
      let Some(formula) = self.generation.formula(entry) else {
         return Ok(Json::Null);
      };
      let count = number(entry, "count");
      let found = (0..count.max(1)).map(|element| formula.run(values, element));
      let found = found.collect::<Outcome<Vec<i64>>>()?;
      let role = entry.text("role").unwrap_or_default();

      if count == 1 {
         return Ok(found[0].into());
      }

      if STAT_ROLES.contains(&role) {
         let by_stat = self.stats.iter().zip(found);
         let by_stat = by_stat.map(|(stat, value)| (name_of(stat).to_string(), value.into()));
         return Ok(Json::Object(by_stat.collect()));
      }

      Ok(Json::array(found))
   }

   /// The derived roles of a record, computed from its other roles.
   pub fn derived_values(&self, record: &Json) -> Outcome<Json> {
      let mut values = self.record_inputs(record)?;
      let mut derived = Json::object([]);

      for entry in self
         .generation
         .entries
         .iter()
         .filter(|entry| kind_of(entry) == DERIVED)
      {
         let value = self.derived_value(entry, &mut values)?;
         derived.set(entry.text("role").unwrap_or_default(), value);
      }

      Ok(derived)
   }

   /// A record with its derived roles computed again, one after the other, except those to keep.
   pub fn rederive(&self, record: &Json, keep: &[&str]) -> Outcome<Json> {
      let mut record = record.clone();

      for entry in self
         .generation
         .entries
         .iter()
         .filter(|entry| kind_of(entry) == DERIVED)
      {
         let role = entry.text("role").unwrap_or_default();

         if keep.contains(&role) || self.layout.role(role).is_none() {
            continue;
         }

         let value = self.derived_value(entry, &mut self.record_inputs(&record)?)?;
         record.set(role, value);
      }

      Ok(record)
   }

   /// The number of a record's form; 0 is its species' own.
   pub fn form_of(&self, record: &Json) -> Outcome<i64> {
      let Some(role) = self.transform.transformation.text("form_role_name") else {
         return Ok(0);
      };

      match record.get(role) {
         Some(form) => as_whole(form),
         None => role_value(&self.derived_values(record)?, role),
      }
   }

   /// A compiled species as one of its forms is.
   pub fn form_view(&self, species: usize, form: i64) -> Json {
      let mut view = self.species[species].clone();
      let forms = self.transform.species[species].entries("forms");
      let form = usize::try_from(form - 1).ok().and_then(|index| forms.get(index));

      for (form, key) in form
         .into_iter()
         .flat_map(|form| FORM_PARTS.map(|key| (form, key)))
      {
         view.set(key, part(form, key).clone());
      }

      view
   }

   /// A record's stats, as the engine computes them.
   pub fn record_stats(&self, record: &Json) -> Outcome<Vec<i64>> {
      let species = self.form_view(self.species_of(record)?, self.form_of(record)?);
      let trait_number = role_value(record, "trait")?;
      let own_trait = usize::try_from(trait_number)
         .ok()
         .and_then(|index| self.traits.get(index));
      let level = record.get("level").map_or(Ok(1), as_whole)?;
      let level = level.min(number(&self.rules, "level_max")).max(1);
      let mut stats = Vec::new();

      for (index, stat) in self.stats.iter().enumerate() {
         let name = stat.text("formula").unwrap_or_default();
         let Some(formula) = self.ruleset.formula(name) else {
            refuse!("unknown formula {}", repr_text(name));
         };
         let of_stat = |role: &str| match record.get(role) {
            Some(values @ Json::Object(_)) => role_value(values, name_of(stat)),
            _ => Ok(0),
         };
         let [genes, training, awaken] = STAT_ROLES;
         let element = |values: &Json, key: &str| values.entries(key).get(index).and_then(Json::as_integer);
         let values = [
            ("base", element(&species, "base").unwrap_or(0)),
            ("gene", of_stat(genes)?),
            ("training", of_stat(training)?),
            ("awaken", of_stat(awaken)?),
            ("level", level),
            (
               "trait_pct",
               own_trait.and_then(|own| element(own, "pct")).unwrap_or(PERCENT),
            ),
         ];
         let values = values.map(|(name, value)| (name.to_string(), value)).into();
         stats.push(formula.run(&values)?.clamp(1, U16_MAX));
      }

      Ok(stats)
   }

   /// Every value a growth rule reads, for a record, what happens to it, the item it happens with and the values the
   /// game gives (numbers, or their names).
   pub fn when_values(
      &self,
      record: &Json,
      trigger: &str,
      item: Option<&str>,
      context: &Json,
   ) -> Outcome<IndexMap<String, i64>> {
      let derived = self.derived_values(record)?;
      let role = |name: &str| record.get(name).or_else(|| derived.get(name));
      let mut values = IndexMap::new();

      for (name, parts) in &self.transform.scope.roles {
         let value = role(name).cloned().unwrap_or(Json::Integer(0));

         for (input, part) in parts {
            let read = match part {
               RolePart::Whole => as_whole(&value)?,
               RolePart::High => (as_whole(&value)? >> HALF_BITS) & HALF_MASK,
               RolePart::Low => as_whole(&value)? & HALF_MASK,
               RolePart::Element(index) => {
                  let element = value.as_array().and_then(|values| values.get(*index));
                  element.map_or(Ok(0), as_whole)?
               }
               RolePart::Stat(stat) => value.get(stat).map_or(Ok(0), as_whole)?,
            };
            values.insert(input.clone(), read);
         }
      }

      for (stat, value) in self.stats.iter().zip(self.record_stats(record)?) {
         values.insert(format!("{STAT_PREFIX}{}", name_of(stat)), value);
      }

      let species = &self.species[self.species_of(record)?];

      for name in self.species_fields.iter().map(name_of) {
         let value = number(part(species, "fields"), name);
         values.insert(format!("{SPECIES_PREFIX}{name}"), value);
      }

      let place = |words: &[Json], word: &str| words.iter().position(|own| own.as_text() == Some(word));
      let trigger_number = TRIGGERS
         .iter()
         .position(|own| *own == trigger)
         .unwrap_or_default();
      let item = item.filter(|_| ITEM_TRIGGERS.contains(&trigger));
      let item = item.and_then(|item| place(self.names.entries("items"), item));
      values.insert(TRIGGER_INPUT.to_string(), trigger_number as i64);
      values.insert(ITEM_INPUT.to_string(), item.map_or(0, |index| index as i64 + 1));

      for own in self.transform.transformation.entries("contexts") {
         let name = name_of(own);
         values.insert(name.to_string(), context_value(own, context)?);
      }

      Ok(values)
   }

   /// Whether a growth rule holds for some values.
   pub fn rule_holds(&self, rule: &Rule, values: &IndexMap<String, i64>) -> Outcome<bool> {
      let scope = rule.scope.as_deref().unwrap_or(&self.transform.scope);
      Ok(evaluate(&rule.tree, values, &scope.constants, None)? != 0)
   }

   /// What happens to a creature, by the first rule that holds; nothing when none does.
   pub fn find_change(
      &self,
      record: &Json,
      trigger: &str,
      values: &IndexMap<String, i64>,
   ) -> Outcome<Option<Change>> {
      let growth = &self.transform;
      let bit = TRIGGERS
         .iter()
         .position(|own| *own == trigger)
         .map_or(0, |index| 1 << index);
      let holds = |rule: usize| self.rule_holds(&growth.rules[rule], values);
      let rule_of = |entry: &Json, key: &str| entry.integer(key).map(|rule| rule as usize);

      if let Some(blocked) = growth.blocked
         && holds(blocked)?
      {
         return Ok(Some(Change::Blocked));
      }

      let species = &growth.species[self.species_of(record)?];

      for transform in species.entries("transforms") {
         if number(transform, "triggers") & bit != 0 && holds(number(transform, "rule") as usize)? {
            return Ok(Some(Change::Species {
               into: transform.text("into_name").unwrap_or_default().to_string(),
               also: transform.text("also_name").map(str::to_string),
               takes_item: takes_item(transform),
            }));
         }
      }

      let now = self.form_of(record)?;

      for (form, form_number) in species.entries("forms").iter().zip(1..) {
         let rule =
            rule_of(form, "rule").filter(|_| number(form, "triggers") & bit != 0 && form_number != now);

         if let Some(rule) = rule
            && holds(rule)?
         {
            return Ok(Some(Change::Form {
               number: form_number,
               name: name_of(form).to_string(),
            }));
         }
      }

      let listens = now != 0 && number(species, "base_triggers") & bit != 0;

      match rule_of(species, "base_rule").filter(|_| listens) {
         Some(rule) if holds(rule)? => Ok(Some(Change::Form {
            number: 0,
            name: BASE_FORM.to_string(),
         })),
         _ => Ok(None),
      }
   }

   /// A creature's training values after it defeats a foe, one per stat. The foe is one of the battle's species.
   pub fn training_gain(&self, training: &[i64], foe: &str, level: i64) -> Outcome<Vec<i64>> {
      let mut after = training.to_vec();
      let rules = &self.transform.training;
      let formulas = self.ruleset.named_formulas();
      let formula = rules.text("gain").and_then(|name| formulas.get(name));
      let foe = self.species.iter().find(|own| name_of(own) == foe);
      let (Some(formula), Some(foe)) = (formula, foe) else {
         return Ok(after);
      };
      let mut total: i64 = after.iter().sum();

      for (index, field) in rules.entries("yields").iter().enumerate() {
         let field = field.as_integer().filter(|field| *field != NONE8);
         let field = field.and_then(|field| self.species_fields.get(field as usize));
         let gives = field.map_or(0, |field| number(part(foe, "fields"), name_of(field)));

         if gives == 0 {
            continue;
         }

         let gain = formula
            .call(&[gives, after[index], total, level])?
            .min(number(rules, "total_cap") - total)
            .min(number(rules, "stat_cap") - after[index]);

         if gain > 0 {
            after[index] += gain;
            total += gain;
         }
      }

      Ok(after)
   }
}
