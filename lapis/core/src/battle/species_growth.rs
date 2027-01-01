//! What a species can become: its transformation rules, its forms, and what defeating it trains.

use super::entries::no_entry;
use super::kinds::Kind;
use super::project::BattleProject;
use super::renames::records_of;
use super::structure::transformation::{FORM_ROLE_KEY, TRAINING_KEY, trigger_names};
use super::structure::{comma_words, listed, moved_place, place_in, set_or_remove};
use crate::compilers::battle::common::{name_of, number};
use crate::compilers::battle::growth::{
   BASE_FORM, Change, ITEM_PREFIX, MAX_FORMS, MAX_TRANSFORMS, TRIGGERS, form_names,
};
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, repr, repr_text};
use crate::refuse;

const TRANSFORMS_KEY: &str = "transforms";
const FORMS_KEY: &str = "forms";
const INTO_KEY: &str = "into";
const ON_KEY: &str = "on";
const TAKES_ITEM_KEY: &str = "takes_item";
const ALSO_KEY: &str = "also";

/// The key of a rule's expression.
pub const WHEN_KEY: &str = "when";

/// The fields of a transformation rule.
pub const TRANSFORM_FIELDS: [&str; 5] = [INTO_KEY, WHEN_KEY, ON_KEY, TAKES_ITEM_KEY, ALSO_KEY];

/// What a form can have of its own.
pub const FORM_OVERRIDES: [&str; 5] = ["types", "base", "passives", "front", "back"];

/// The fields of a form.
pub const FORM_FIELDS: [&str; 7] = ["types", "base", "passives", "front", "back", WHEN_KEY, ON_KEY];

/// The list effect logic names forms from.
const LOGIC_LIST: &str = "forms";

/// What a rename in the effect logic is called.
const RENAME_LABEL: &str = "Rename form";

/// A transformation rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformRow {
   /// The species it becomes.
   pub into: String,
   /// The rule's expression.
   pub when: String,
   /// The triggers it is looked at on, when it states them.
   pub on: Option<Vec<String>>,
   /// The triggers it is looked at on.
   pub triggers: Vec<String>,
   /// Whether its held item is used up.
   pub takes_item: bool,
   /// A second creature made beside it.
   pub also: Option<String>,
}

/// A form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormRow {
   /// Its number; 0 is the species' own form.
   pub number: usize,
   /// Its name.
   pub name: String,
   /// What it has of its own.
   pub overrides: Vec<&'static str>,
   /// The expression that chooses it.
   pub when: Option<String>,
   /// The triggers it is looked at on, when it states them.
   pub on: Option<Vec<String>>,
}

impl FormRow {
   /// Whether it is the rule back to the species' own form.
   pub fn is_base(&self) -> bool {
      self.number == 0
   }
}

/// What defeating a species trains.
#[derive(Clone, Debug, PartialEq)]
pub struct YieldRow {
   /// The stat.
   pub stat: String,
   /// The species field with the number.
   pub field: String,
   /// The number.
   pub value: Json,
   /// The highest one.
   pub highest: i64,
   /// Whether the species gives it itself.
   pub is_own: bool,
}

/// A rule a preview looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewRule {
   /// Whose it is.
   pub owner: String,
   /// Its expression.
   pub when: String,
   /// Whether it is looked at on the trigger.
   pub listens: bool,
   /// Whether it holds.
   pub holds: bool,
}

/// What happens to a creature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrowthPreview {
   /// The change; nothing when no rule holds.
   pub change: Option<Change>,
   /// Every rule of the species.
   pub rules: Vec<PreviewRule>,
}

/// What a creature gains from a foe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrainingPreview {
   /// The stats.
   pub stats: Vec<String>,
   /// Its training values before.
   pub before: Vec<i64>,
   /// Its training values after.
   pub after: Vec<i64>,
}

/// A change in words.
pub fn change_text(change: Option<&Change>) -> String {
   match change {
      None => "nothing happens".to_string(),
      Some(Change::Blocked) => "blocked (the structure's blocked expression holds)".to_string(),
      Some(Change::Form { number, name }) => format!("takes the form {name} (form {number})"),
      Some(Change::Species {
         into,
         also,
         takes_item,
      }) => {
         let beside = also.as_ref().map(|also| format!(" (and {also} joins the party)"));
         let used = if *takes_item {
            ", using up the held item"
         } else {
            ""
         };
         format!("becomes {into}{}{used}", beside.unwrap_or_default())
      }
   }
}

/// The objects of a list.
fn records<'a>(entry: &'a Json, key: &str) -> impl Iterator<Item = &'a Json> {
   entry
      .entries(key)
      .iter()
      .filter(|entry| entry.as_object().is_some())
}

fn is_base(form: &str) -> bool {
   form.to_lowercase() == BASE_FORM
}

/// The name of a form as text.
fn form_name(form: &Json) -> String {
   form.get("name").map_or(String::new(), json::plain)
}

/// The triggers a rule states.
fn stated_triggers(entry: &Json) -> Option<Vec<String>> {
   Some(entry.list(ON_KEY)?.iter().map(json::plain).collect())
}

/// Reads triggers from a list or words between commas; none for nothing.
fn checked_triggers(on: &Json) -> Outcome<Option<Json>> {
   let given = match on {
      Json::Text(words) if !words.is_empty() => Json::array(comma_words(words)),
      on if !on.is_true() => return Ok(None),
      on => on.clone(),
   };
   let are_triggers = |given: &Vec<Json>| {
      given
         .iter()
         .all(|own| own.as_text().is_some_and(|own| TRIGGERS.contains(&own)))
   };

   if !given.as_array().is_some_and(are_triggers) {
      refuse!(
         "on: triggers among {} (got {})",
         TRIGGERS.join(", "),
         repr(&given)
      );
   }

   let mut triggers: Vec<Json> = Vec::new();

   for trigger in given.as_array().into_iter().flatten() {
      if !triggers.contains(trigger) {
         triggers.push(trigger.clone());
      }
   }

   Ok(Some(Json::Array(triggers)))
}

/// Changes a list of a species; it goes when it is empty afterwards.
fn change_list(species: &mut Json, key: &str, change: impl FnOnce(&mut Vec<Json>)) {
   let entries = species.list_or_new(key);
   change(entries);

   if entries.is_empty() {
      species.remove(key);
   }
}

/// What a new transformation rule holds.
#[derive(Clone, Debug, Default)]
pub struct NewTransform<'a> {
   /// The species it becomes.
   pub into: &'a str,
   /// Its expression.
   pub when: &'a str,
   /// Its triggers, between commas.
   pub on: Option<&'a str>,
   /// Whether its held item is used up.
   pub takes_item: bool,
   /// A second creature made beside it.
   pub also: Option<&'a str>,
}

impl BattleProject {
   /// The names of every form of the battle.
   pub fn form_names(&self) -> Vec<String> {
      let species = self.list(Kind::Species.key());
      let species: Vec<Json> = species
         .iter()
         .filter(|own| own.as_object().is_some())
         .cloned()
         .collect();
      form_names(&species)
   }

   /// How many transformation rules a species has.
   pub fn transform_count(&self, species: &str) -> usize {
      self
         .entry(Kind::Species, species)
         .map_or(0, |entry| records(&entry, TRANSFORMS_KEY).count())
   }

   /// A species' transformation rules.
   pub fn transforms(&self, species: &str) -> Outcome<Vec<TransformRow>> {
      let entry = self.entry(Kind::Species, species)?;

      // Compiling a large battle takes long, and only rules need it.
      if records(&entry, TRANSFORMS_KEY).next().is_none() {
         return Ok(Vec::new());
      }

      let battle = self.compile(None).ok();
      let growth = battle.as_ref().map(|battle| &battle.transform.species);
      let growth = growth.and_then(|all| all.iter().find(|own| name_of(own) == species));
      let compiled = growth.map_or(&[][..], |own| own.entries(TRANSFORMS_KEY));
      let row = |(index, rule): (usize, &Json)| {
         let text = |key: &str| rule.get(key).map_or(String::new(), json::plain);
         TransformRow {
            into: text(INTO_KEY),
            when: text(WHEN_KEY),
            on: stated_triggers(rule),
            triggers: compiled
               .get(index)
               .map_or(Vec::new(), |own| trigger_names(number(own, "triggers"))),
            takes_item: rule.get(TAKES_ITEM_KEY).is_some_and(Json::is_true),
            also: rule.given(ALSO_KEY).map(json::plain),
         }
      };
      Ok(records(&entry, TRANSFORMS_KEY).enumerate().map(row).collect())
   }

   /// A species' forms.
   pub fn forms(&self, species: &str) -> Outcome<Vec<FormRow>> {
      let entry = self.entry(Kind::Species, species)?;
      let mut count = 0;
      let row = |form: &Json| {
         let name = form_name(form);
         let number = if is_base(&name) {
            0
         } else {
            count += 1;
            count
         };
         FormRow {
            number,
            name,
            overrides: FORM_OVERRIDES.into_iter().filter(|key| form.has(key)).collect(),
            when: form.given(WHEN_KEY).map(json::plain),
            on: stated_triggers(form),
         }
      };
      Ok(records(&entry, FORMS_KEY).map(row).collect())
   }

   /// A form as the species writes it.
   pub fn form(&self, species: &str, name: &str) -> Outcome<Json> {
      let index = self.form_place(species, name)?;
      let entry = self.entry(Kind::Species, species)?;
      Ok(records(&entry, FORMS_KEY).nth(index).cloned().unwrap_or_default())
   }

   /// What defeating a species trains, by stat.
   pub fn yields(&self, species: &str) -> Outcome<Vec<YieldRow>> {
      let values = self.species_field_values(species)?;
      let training = self.value(TRAINING_KEY);
      let given = training
         .as_ref()
         .and_then(|training| training.get("yields")?.as_object());
      let row = |(stat, field): (&String, &Json)| {
         let own = values
            .iter()
            .find(|own| Some(own.field.name.as_str()) == field.as_text())?;
         Some(YieldRow {
            stat: stat.clone(),
            field: own.field.name.clone(),
            value: own.value.clone(),
            highest: own.field.highest,
            is_own: own.is_own,
         })
      };
      Ok(given.into_iter().flatten().filter_map(row).collect())
   }

   /// The words of items growth rules can use, sorted.
   pub fn item_words(&self) -> Vec<String> {
      let Ok(battle) = self.compile(None) else {
         return Vec::new();
      };
      let words = battle.transform.scope.constants.keys();
      let mut words: Vec<String> = words
         .filter(|word| word.starts_with(ITEM_PREFIX))
         .cloned()
         .collect();
      words.sort();
      words
   }

   /// What happens to a record of a species on a trigger, with the item it happens with and the game's values.
   pub fn preview_growth(
      &self,
      species: &str,
      roles: &Json,
      trigger: &str,
      item: Option<&str>,
      context: &Json,
   ) -> Outcome<GrowthPreview> {
      let battle = self.compile(None)?;

      if !TRIGGERS.contains(&trigger) {
         refuse!(
            "trigger: one of {} (got {})",
            TRIGGERS.join(", "),
            repr_text(trigger)
         );
      }

      if let Some(item) = item
         && !battle.names.entries("items").contains(&item.into())
      {
         refuse!("no item {}", repr_text(item));
      }

      let growth = &battle.transform;
      let Some(own) = growth.species.iter().find(|own| name_of(own) == species) else {
         return Err(no_entry(Kind::Species, species));
      };
      let contexts = growth.transformation.entries("contexts");

      for (name, value) in context.as_object().into_iter().flatten() {
         let Some(known) = contexts.iter().find(|known| name_of(known) == name) else {
            let names: Vec<&str> = contexts.iter().map(name_of).collect();
            refuse!(
               "no context value {} (Structure > Growth: {})",
               repr_text(name),
               listed(&names)
            );
         };
         let values = known.entries("values");

         if value.as_text().is_some() && !values.contains(value) {
            let values: Vec<String> = values.iter().map(json::plain).collect();
            refuse!("{name}: one of {} (got {})", values.join(", "), repr(value));
         }
      }

      let mut record = Json::object([("species", species.into()), ("level", 1.into())]);

      for (role, value) in roles.as_object().into_iter().flatten() {
         record.set(role, value.clone());
      }

      let unfit =
         |problem: StudioError| StudioError::new(format!("the record does not fit the layout: {problem}"));
      let values = battle
         .when_values(&record, trigger, item, context)
         .map_err(unfit)?;
      let change = battle.find_change(&record, trigger, &values).map_err(unfit)?;
      let rule_of = |entry: &Json| {
         entry
            .integer("rule")
            .map(|rule| (rule as usize, number(entry, "triggers")))
      };
      let blocked = growth.blocked.map(|rule| (rule, growth.rules[rule].triggers));
      let transforms = own.entries(TRANSFORMS_KEY).iter().filter_map(rule_of);
      let forms = own.entries(FORMS_KEY).iter().filter_map(rule_of);
      let base = own
         .integer("base_rule")
         .map(|rule| (rule as usize, number(own, "base_triggers")));
      let bit = TRIGGERS
         .iter()
         .position(|own| *own == trigger)
         .unwrap_or_default();
      let rule = |(index, triggers): (usize, i64)| {
         let rule = &growth.rules[index];
         Ok(PreviewRule {
            owner: rule.owner.clone(),
            when: rule.text.clone(),
            listens: triggers >> bit & 1 == 1,
            holds: battle.rule_holds(rule, &values)?,
         })
      };
      let rules = blocked.into_iter().chain(transforms).chain(forms).chain(base);
      Ok(GrowthPreview {
         change,
         rules: rules.map(rule).collect::<Outcome<_>>()?,
      })
   }

   /// What defeating a foe trains, from training values (0 when none are given).
   pub fn preview_training(
      &self,
      foe: &str,
      level: i64,
      training: Option<Vec<i64>>,
   ) -> Outcome<TrainingPreview> {
      let battle = self.compile(None)?;

      if battle.transform.training.is_null() {
         refuse!("the structure has no training (Structure > Growth)");
      }

      if !battle.species.iter().any(|own| name_of(own) == foe) {
         return Err(no_entry(Kind::Species, foe));
      }

      let stats: Vec<String> = battle
         .stats
         .iter()
         .map(|stat| name_of(stat).to_string())
         .collect();
      let before = training.unwrap_or_else(|| vec![0; stats.len()]);

      if before.len() != stats.len() {
         refuse!("one training value per stat ({})", stats.join(" "));
      }

      self.check_level(level)?;
      let after = battle.training_gain(&before, foe, level)?;
      Ok(TrainingPreview { stats, before, after })
   }

   /// Changes a species; refused when a battle that compiled does not compile after it.
   fn change_species(&self, species: &str, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      self.guarded(|| self.amend_entry(Kind::Species, species, change))
   }

   fn check_species_name(&self, value: &Json, what: &str) -> Outcome<()> {
      let is_known = value
         .as_text()
         .is_some_and(|name| self.has_entry(Kind::Species, name));

      if !is_known {
         refuse!("{what}: a species of the battle (got {})", repr(value));
      }

      Ok(())
   }

   /// Adds a transformation rule, at a place or at the end. Gives its place.
   pub fn add_transform(&self, species: &str, new: &NewTransform<'_>, index: Option<i64>) -> Outcome<usize> {
      let count = records(&*self.entry(Kind::Species, species)?, TRANSFORMS_KEY).count();
      self.check_species_name(&new.into.into(), INTO_KEY)?;

      if let Some(also) = new.also {
         self.check_species_name(&also.into(), ALSO_KEY)?;
      }

      if new.when.trim().is_empty() {
         refuse!("when: the rule's expression (e.g. level >= 16)");
      }

      if count >= MAX_TRANSFORMS {
         refuse!("at most {MAX_TRANSFORMS} rules per species (the engine's limit)");
      }

      let mut rule = Json::object([(INTO_KEY, new.into.into()), (WHEN_KEY, new.when.trim().into())]);

      if let Some(on) = checked_triggers(&new.on.map_or(Json::Null, Json::from))? {
         rule.set(ON_KEY, on);
      }

      if new.takes_item {
         rule.set(TAKES_ITEM_KEY, true);
      }

      if let Some(also) = new.also {
         rule.set(ALSO_KEY, also);
      }

      let at = place_in(count, index);
      self.change_species(species, |entry| {
         entry.list_or_new(TRANSFORMS_KEY).insert(at, rule);
      })?;
      Ok(at)
   }

   fn transform_place(&self, species: &str, index: i64) -> Outcome<usize> {
      let count = records(&*self.entry(Kind::Species, species)?, TRANSFORMS_KEY).count();

      match usize::try_from(index) {
         Ok(index) if index < count => Ok(index),
         _ => refuse!("{species} has {count} rule(s): no rule {index}"),
      }
   }

   /// Removes a transformation rule.
   pub fn remove_transform(&self, species: &str, index: i64) -> Outcome<()> {
      let index = self.transform_place(species, index)?;
      self.change_species(species, |entry| {
         change_list(entry, TRANSFORMS_KEY, |rules| {
            rules.remove(index);
         })
      })
   }

   /// Moves a transformation rule up or down: the first that holds counts. Tells whether there was room.
   pub fn move_transform(&self, species: &str, index: i64, distance: isize) -> Outcome<bool> {
      let from = self.transform_place(species, index)?;
      let count = records(&*self.entry(Kind::Species, species)?, TRANSFORMS_KEY).count();
      let Some(to) = moved_place(from, distance, count) else {
         return Ok(false);
      };
      self.change_species(species, |entry| {
         entry.list_or_new(TRANSFORMS_KEY).swap(from, to);
      })?;
      Ok(true)
   }

   /// Sets one of [`TRANSFORM_FIELDS`]; null takes it away.
   pub fn set_transform(&self, species: &str, index: i64, field: &str, value: Json) -> Outcome<()> {
      let index = self.transform_place(species, index)?;
      let is_nothing = value.is_null() || value.as_text() == Some("");

      if !TRANSFORM_FIELDS.contains(&field) {
         refuse!(
            "a rule's field is one of {} (got {})",
            TRANSFORM_FIELDS.join(", "),
            repr_text(field)
         );
      }

      let value = match field {
         INTO_KEY => {
            self.check_species_name(&value, INTO_KEY)?;
            Some(value)
         }
         ON_KEY => checked_triggers(&value)?,
         TAKES_ITEM_KEY => value.is_true().then_some(Json::Bool(true)),
         WHEN_KEY => match value.as_text().map(str::trim).filter(|when| !when.is_empty()) {
            Some(when) => Some(when.into()),
            None => refuse!("when: the rule's expression"),
         },
         _ if is_nothing => None,
         _ => {
            self.check_species_name(&value, ALSO_KEY)?;
            Some(value)
         }
      };
      self.change_species(species, |entry| {
         set_or_remove(&mut entry.list_or_new(TRANSFORMS_KEY)[index], field, value)
      })
   }

   fn form_place(&self, species: &str, name: &str) -> Outcome<usize> {
      let entry = self.entry(Kind::Species, species)?;
      let names: Vec<String> = records(&entry, FORMS_KEY)
         .map(|form| form_name(form).to_lowercase())
         .collect();

      match names.iter().position(|own| *own == name.to_lowercase()) {
         Some(index) => Ok(index),
         None => refuse!(
            "{species} has no form {} (forms: {})",
            repr_text(name),
            listed(&names)
         ),
      }
   }

   /// Adds a form with what it has of its own. Gives its place.
   pub fn add_form(
      &self,
      species: &str,
      name: &str,
      when: Option<&str>,
      on: Option<&str>,
      overrides: &[(&str, Json)],
   ) -> Outcome<usize> {
      let entry = self.entry(Kind::Species, species)?.clone();
      let name = name.trim();

      if name.is_empty() {
         refuse!("a form's name is a word");
      }

      let names: Vec<String> = records(&entry, FORMS_KEY).map(form_name).collect();

      if names.iter().any(|own| own.to_lowercase() == name.to_lowercase()) {
         refuse!("{species} already has a form {}", repr_text(name));
      }

      if names.iter().filter(|own| !is_base(own)).count() >= MAX_FORMS && !is_base(name) {
         refuse!("at most {MAX_FORMS} forms per species (the engine's limit)");
      }

      let mut form = Json::object([("name", name.into())]);

      for (key, value) in overrides {
         if !FORM_OVERRIDES.contains(key) {
            refuse!(
               "a form overrides {} (got {})",
               FORM_OVERRIDES.join(", "),
               repr_text(key)
            );
         }

         form.set(key, value.clone());
      }

      if let Some(when) = when.map(str::trim).filter(|when| !when.is_empty()) {
         form.set(WHEN_KEY, when);
      }

      if let Some(on) = checked_triggers(&on.map_or(Json::Null, Json::from))? {
         form.set(ON_KEY, on);
      }

      let index = entry.entries(FORMS_KEY).len();
      self.change_species(species, |entry| entry.list_or_new(FORMS_KEY).push(form))?;
      Ok(index)
   }

   /// Removes a form.
   pub fn remove_form(&self, species: &str, name: &str) -> Outcome<()> {
      let index = self.form_place(species, name)?;
      self.change_species(species, |entry| {
         change_list(entry, FORMS_KEY, |forms| {
            forms.remove(index);
         })
      })
   }

   /// What removing a form does to saved records, which keep their form's number.
   pub fn form_removal_warning(&self, species: &str, name: &str) -> Outcome<Option<String>> {
      if is_base(name) {
         return Ok(None);
      }

      let transformation = self.transformation();
      let Some(role) = transformation.get(FORM_ROLE_KEY).filter(|role| role.is_true()) else {
         return Ok(None);
      };
      let forms = self.forms(species)?;
      let numbered: Vec<&FormRow> = forms.iter().filter(|form| !form.is_base()).collect();
      let Some(own) = numbered.iter().find(|form| form.name == name) else {
         return Ok(None);
      };
      let after = &numbered[own.number..];
      let moved = |form: &&FormRow| {
         let (number, name) = (form.number, repr_text(&form.name));
         format!("{name} ({number} -> {})", number - 1)
      };
      let moved: Vec<String> = after.iter().map(moved).collect();
      let moved = if moved.is_empty() {
         String::new()
      } else {
         format!("; the forms after it move down: {}", moved.join(", "))
      };
      let next = after
         .first()
         .map_or("no form".to_string(), |form| repr_text(&form.name));
      Ok(Some(format!(
         "Saved {species} records keep their form number in the {} role: number {} ({}) then names {next}{moved}",
         repr(role),
         own.number,
         repr_text(name)
      )))
   }

   /// The effect logic that names a form.
   pub fn form_users(&self, name: &str) -> Outcome<Vec<String>> {
      self.logic_references(&[LOGIC_LIST], name, None, "")
   }

   /// Renames a form; effect logic follows, unless another species has a form of that name. Gives how many places did.
   pub fn rename_form(&self, species: &str, old: &str, new: &str) -> Outcome<usize> {
      let index = self.form_place(species, old)?;
      let new = new.trim();

      if is_base(old) || is_base(new) {
         refuse!(
            "{} is the species' own form: it is not renamed",
            repr_text(BASE_FORM)
         );
      }

      if self
         .forms(species)?
         .iter()
         .any(|form| form.name.to_lowercase() == new.to_lowercase())
      {
         refuse!("{species} already has a form {}", repr_text(new));
      }

      let has_old = |entry: &Json| {
         let is_other = entry.text("name") != Some(species);
         is_other && records(entry, FORMS_KEY).any(|form| form_name(form) == old)
      };
      let shared: Vec<String> = {
         let all = self.list(Kind::Species.key());
         let shared = all.iter().filter(|entry| has_old(entry));
         shared
            .map(|entry| entry.get("name").map_or("None".to_string(), json::plain))
            .collect()
      };

      if !shared.is_empty() {
         let users = self.form_users(old)?;

         if !users.is_empty() {
            refuse!(
               "other species ({}) have a form {} too and the effect logic names it ({}): rename it in each species \
                and the logic together, or give this species' form a name of its own in the logic first",
               shared.join(", "),
               repr_text(old),
               users.join(", ")
            );
         }
      }

      let mut count = 0;
      self.guarded(|| {
         if shared.is_empty() {
            count = self
               .logic_references(&[LOGIC_LIST], old, Some(new), RENAME_LABEL)?
               .len();
         }

         self.amend_entry(Kind::Species, species, |entry| {
            if let Some(form) = records_of(entry, FORMS_KEY).nth(index) {
               form.set("name", new);
            }
         })
      })?;
      Ok(count)
   }

   /// Sets one of [`FORM_FIELDS`]; null puts the species' own back.
   pub fn set_form(&self, species: &str, name: &str, field: &str, value: Json) -> Outcome<()> {
      let index = self.form_place(species, name)?;

      if !FORM_FIELDS.contains(&field) {
         refuse!(
            "a form's field is one of {} (got {})",
            FORM_FIELDS.join(", "),
            repr_text(field)
         );
      }

      let value = match (field, value) {
         (ON_KEY, value) => checked_triggers(&value)?,
         (_, Json::Null) => None,
         (WHEN_KEY, Json::Text(when)) => Some(when.trim()).filter(|when| !when.is_empty()).map(Json::from),
         (_, value) => Some(value),
      };
      self.change_species(species, |entry| {
         let form = &mut entry.list_or_new(FORMS_KEY)[index];

         if value.is_none() && field == WHEN_KEY {
            form.remove(ON_KEY);
         }

         set_or_remove(form, field, value);
      })
   }

   /// Sets what defeating a species trains in a stat; null puts the field's default back. Tells whether that changed
   /// anything.
   pub fn set_yield(&self, species: &str, stat: &str, value: Json) -> Outcome<bool> {
      let yields = self.yields(species)?;
      let Some(row) = yields.iter().find(|row| row.stat == stat) else {
         refuse!(
            "the training names no yield for {} (Structure > Growth: training yields)",
            repr_text(stat)
         );
      };
      self.set_species_field_value(species, &row.field, value)
   }

   /// A species' rules, forms and yields as text.
   pub fn growth_lines(&self, species: &str) -> Outcome<Vec<String>> {
      let mut lines = Vec::new();

      for (index, row) in self.transforms(species)?.iter().enumerate() {
         let on = match &row.on {
            Some(on) => on.join(","),
            None if row.triggers.is_empty() => "(auto: ?)".to_string(),
            None => format!("(auto: {})", row.triggers.join(",")),
         };
         let item = if row.takes_item { " takes item" } else { "" };
         let also = row.also.as_ref().filter(|also| !also.is_empty());
         let also = also.map_or(String::new(), |also| format!(" also {also}"));
         lines.push(format!(
            "{index} -> {} when {} on {on}{item}{also}",
            row.into, row.when
         ));
      }

      for form in self.forms(species)? {
         let head = if form.is_base() {
            format!("form 0 {} (back to its own)", form.name)
         } else {
            format!("form {} {}", form.number, form.name)
         };
         let own = if form.overrides.is_empty() {
            String::new()
         } else {
            format!(" overrides {}", form.overrides.join(","))
         };
         let on = form
            .on
            .filter(|on| !on.is_empty())
            .map(|on| format!(" on {}", on.join(",")));
         let rule = match form.when.filter(|when| !when.is_empty()) {
            Some(when) => format!(" when {when}{}", on.unwrap_or_default()),
            None => " (effect logic only)".to_string(),
         };
         lines.push(format!("{head}{own}{rule}"));
      }

      lines.extend(self.yields(species)?.iter().map(YieldRow::text));

      if lines.is_empty() {
         lines.push(format!("{species}: no rules, forms or yields"));
      }

      Ok(lines)
   }
}

impl YieldRow {
   /// The number with its field: "vigor 2 (yield_vigor, default)".
   pub fn numbers(&self) -> String {
      let missing = if self.is_own { "" } else { ", default" };
      format!(
         "{} {} ({}{missing})",
         self.stat,
         json::plain(&self.value),
         self.field
      )
   }

   fn text(&self) -> String {
      format!("yield {}", self.numbers())
   }
}
