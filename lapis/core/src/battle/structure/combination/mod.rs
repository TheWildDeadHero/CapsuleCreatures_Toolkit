//! The combination methods: how creatures and items become a creature.

mod inheritance;
mod preview;
mod results;
mod slots;
mod texts;

use std::path::Path;

pub use inheritance::{MoveSettings, SourceSettings, amount_roles};
pub use preview::{PreviewState, parse_state};
pub use results::{DEFAULT_WEIGHT, cells_of, is_symmetric, parse_weight};
pub use slots::slot_afterwards_choices;
pub use texts::{
   chance_text, items_text, list_text, names_text, parse_items, parse_matchers, parse_names, rule_text,
};

use super::calls::names_entry;
use super::followers::follow_nursery_method;
use super::nurseries::input_counts;
use super::nursery_rules::scripts_in;
use super::species_fields::per_owner;
use super::{PLACE, moved_place, set_or_remove};
use crate::battle::effect_sources::{owner_name, write_source};
use crate::battle::project::BattleProject;
use crate::battle::renames::{Renaming, records_of};
use crate::compilers::battle::combine::{
   AFTERWARDS, COMBINE_KEY, DEFAULT_LEVEL, DELIVERIES, FROM_BOXES_KEY, HELD_ITEMS, HELD_KEY, IMMEDIATE,
   KINDS, MAX_LABEL_CHARS, MAX_METHODS, MESSAGE_MOMENTS, MIN_INPUTS, RESULT_CHOOSER_KEY, RESULT_CHOOSERS,
   RULE_KINDS, is_item_slot,
};
use crate::compilers::battle::limits::platform_limits;
use crate::compilers::effects::references::COMBINE_ITEMS_LIST;
use crate::compilers::script::Language;
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::python_text::lines;
use crate::refuse;
use crate::scripts::renames::{StatementName, follow_rename};

/// What menus show of a method.
pub const LABEL_KEY: &str = "label";

/// A method's inputs.
pub const INPUTS_KEY: &str = "inputs";

/// What the inputs' slots are named in expressions.
pub const ROLE_KEY: &str = "role";

/// What a slot asks of its creature.
pub const REQUIRES_KEY: &str = "requires";

/// What happens to the inputs of a method, or to that of a slot.
pub const AFTERWARDS_KEY: &str = "afterwards";

/// How the result arrives.
pub const DELIVERY_KEY: &str = "delivery";

/// Whether eggs may be inputs.
pub const EGGS_KEY: &str = "allow_eggs";

/// The level of the result.
pub const LEVEL_KEY: &str = "level";

/// The odds and the fee: objects with an expression.
pub const VALUE_KEYS: [&str; 2] = ["odds", "fee"];

/// The expression of the odds, of a fee and of a chance.
pub const VALUE_KEY: &str = "value";

/// The messages by moment.
pub const MESSAGES_KEY: &str = "messages";

const NAME_KEY: &str = "name";
const KIND_KEY: &str = "kind";
const COUNT_KEY: &str = "count";
const SLOTS_KEY: &str = "slots";
const TABLES_KEY: &str = "tables";
const RESULTS_KEY: &str = "results";
const MOVES_KEY: &str = "moves";
const SOURCES_KEY: &str = "sources";

/// The roles of a new method's first inputs.
const DEFAULT_ROLES: [&str; 2] = ["first", "second"];

/// What the roles of the others start with.
const ROLE_PREFIX: &str = "in";

/// The first word of the script statements about combinations.
const SCRIPT_WORD: &str = "combine";

/// The subject of the inputs in effect logic.
const INPUT_SUBJECT: &str = "input";

const RENAME_LABEL: &str = "Rename combination method";

/// What the undo step of the logic that follows a rename is called after.
const FOLLOW_LABEL: &str = " (logic)";

/// The choices of a method that are one of a few words: the key, what a refusal calls it, the words, and whether
/// the first word is what a method without the key has.
const CHOICES: [(&str, &str, &[&str], bool); 5] = [
   (KIND_KEY, "kind", &KINDS, false),
   (DELIVERY_KEY, "delivery", &DELIVERIES, true),
   (AFTERWARDS_KEY, "afterwards", &AFTERWARDS, true),
   (HELD_KEY, "held items", &HELD_ITEMS, true),
   (RESULT_CHOOSER_KEY, "result chooser", &RESULT_CHOOSERS, true),
];

/// A combination method with its usual values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombineMethod {
   /// Its name.
   pub name: String,
   /// What menus show.
   pub label: String,
   /// Where it runs.
   pub kind: String,
   /// The fewest inputs.
   pub least: i64,
   /// The most inputs.
   pub most: i64,
   /// The slots' roles.
   pub roles: Vec<String>,
   /// How the result arrives.
   pub delivery: String,
   /// What happens to the inputs.
   pub afterwards: String,
   /// What happens to the items consumed creatures hold.
   pub held_items: String,
   /// The result rules.
   pub rules: usize,
   /// The tables' names.
   pub tables: Vec<String>,
}

/// The most inputs of a method every platform takes.
pub fn most_inputs() -> i64 {
   platform_limits(None).map_or(MIN_INPUTS, |limits| limits.combine_inputs)
}

/// The objects of a list.
fn records<'a>(holder: &'a Json, key: &str) -> impl Iterator<Item = &'a Json> {
   let entries = holder.entries(key).iter();
   entries.filter(|entry| entry.as_object().is_some())
}

/// The slots of a method.
pub fn slots_of(method: &Json) -> Vec<&Json> {
   let inputs = method.get(INPUTS_KEY);
   inputs.map_or(Vec::new(), |inputs| records(inputs, SLOTS_KEY).collect())
}

/// A role as texts show it; empty for a slot without one.
fn role_of(slot: &Json) -> String {
   slot.get(ROLE_KEY).map_or(String::new(), plain)
}

/// The roles of a method's slots.
pub fn roles_of(method: &Json) -> Vec<String> {
   slots_of(method).into_iter().map(role_of).collect()
}

/// The roles of the slots that take a creature.
pub fn record_roles(method: &Json) -> Vec<String> {
   let slots = slots_of(method).into_iter();
   slots.filter(|slot| !is_item_slot(slot)).map(role_of).collect()
}

/// The tables of a method by name.
pub fn tables_of(method: &Json) -> Vec<(&String, &Json)> {
   let tables = method.get(TABLES_KEY).and_then(Json::as_object);
   let tables = tables.into_iter().flatten();
   tables.filter(|(_, table)| table.as_object().is_some()).collect()
}

/// The result rules of a method.
pub fn rules_of(method: &Json) -> Vec<&Json> {
   records(method, RESULTS_KEY).collect()
}

/// The lists a method's result inherits besides its moves.
pub fn lists_of(method: &Json) -> Vec<&Json> {
   records(method, crate::compilers::battle::combine::LISTS_KEY).collect()
}

/// The sources of a method's moves.
pub fn sources_of(method: &Json) -> Vec<&Json> {
   let moves = method.get(MOVES_KEY);
   moves.map_or(Vec::new(), |moves| records(moves, SOURCES_KEY).collect())
}

/// The kind of a result rule; empty for a broken one.
pub fn rule_kind(rule: &Json) -> &'static str {
   RULE_KINDS
      .into_iter()
      .find(|kind| rule.has(kind))
      .unwrap_or_default()
}

/// Who chooses among a method's results.
pub fn result_chooser_of(method: &Json) -> String {
   method
      .get(RESULT_CHOOSER_KEY)
      .map_or(RESULT_CHOOSERS[0].to_string(), plain)
}

/// Whether a method offers every rule that matches instead of taking the first.
pub fn offers_results(method: &Json) -> bool {
   result_chooser_of(method) != RESULT_CHOOSERS[0]
}

/// Whether the inputs of a method may come out of the storage boxes.
pub fn takes_from_boxes(method: &Json) -> bool {
   method.get(FROM_BOXES_KEY).and_then(Json::as_bool) == Some(true)
}

/// The roles of a new method's inputs.
fn default_roles(count: i64) -> impl Iterator<Item = String> {
   let role = |place: usize| match DEFAULT_ROLES.get(place) {
      Some(role) => (*role).to_string(),
      None => format!("{ROLE_PREFIX}{place}"),
   };
   (0..usize::try_from(count).unwrap_or_default()).map(role)
}

/// A value that is one of some words.
fn check_choice<T: AsRef<str>>(value: &str, choices: &[T], what: &str) -> Outcome<()> {
   if !choices.iter().any(|own| own.as_ref() == value) {
      let choices: Vec<&str> = choices.iter().map(AsRef::as_ref).collect();
      refuse!("{what}: one of {} (got {})", choices.join(", "), repr_text(value));
   }

   Ok(())
}

/// The name of a method as refusals show it.
fn name_of(method: &Json) -> String {
   method.get(NAME_KEY).map_or("None".to_string(), plain)
}

fn is_named(method: &Json, name: &str) -> bool {
   method.as_object().is_some() && method.text(NAME_KEY) == Some(name)
}

/// The words after "combine" that start a statement about a method.
fn statement_kinds() -> Outcome<Vec<String>> {
   Ok(Language::current()?.words("CombineOp").to_vec())
}

/// Renames a subject of the inputs in a tree of effect logic, or only looks for it. Tells whether it is there.
fn follow_subject(node: &mut Json, old: &str, new: Option<&str>) -> bool {
   let follow = |value: &mut Json| {
      let rest = value.as_text().and_then(|text| text.strip_prefix(old));
      let renamed = rest.filter(|rest| rest.is_empty() || rest.starts_with('.'));
      let Some(rest) = renamed.map(str::to_string) else {
         return follow_subject(value, old, new);
      };

      if let Some(new) = new {
         *value = format!("{new}{rest}").into();
      }

      true
   };

   match node {
      Json::Object(values) => values.values_mut().map(follow).fold(false, |is, own| is | own),
      Json::Array(values) => {
         let values = values.iter_mut().filter(|value| value.as_text().is_none());
         values.map(follow).fold(false, |is, own| is | own)
      }
      _ => false,
   }
}

impl BattleProject {
   /// The combination methods, in order.
   pub fn combine_methods(&self) -> Vec<Json> {
      let methods = self.list(COMBINE_KEY);
      let named = methods.iter().filter(|method| method.text(NAME_KEY).is_some());
      named.cloned().collect()
   }

   /// Their names.
   pub fn combine_method_names(&self) -> Vec<String> {
      self.combine_methods().iter().map(name_of).collect()
   }

   /// A combination method.
   pub fn combine_method(&self, name: &str) -> Outcome<Json> {
      let methods = self.combine_methods();

      match methods.iter().find(|method| is_named(method, name)) {
         Some(method) => Ok(method.clone()),
         None => refuse!(
            "no combination method {} (methods: {})",
            repr_text(name),
            super::listed(&self.combine_method_names())
         ),
      }
   }

   /// A combination method's own values, with the usual ones of what it leaves out.
   pub fn combine_method_row(&self, method: &Json) -> CombineMethod {
      let name = name_of(method);
      let text = |key: &str, usual: &str| method.get(key).map_or(usual.to_string(), plain);
      let (least, most) = input_counts(method);
      CombineMethod {
         label: text(LABEL_KEY, &name),
         kind: text(KIND_KEY, IMMEDIATE),
         least,
         most,
         roles: roles_of(method),
         delivery: text(DELIVERY_KEY, DELIVERIES[0]),
         afterwards: text(AFTERWARDS_KEY, AFTERWARDS[0]),
         held_items: text(HELD_KEY, HELD_ITEMS[0]),
         rules: rules_of(method).len(),
         tables: tables_of(method)
            .into_iter()
            .map(|(name, _)| name.clone())
            .collect(),
         name,
      }
   }

   /// The effect logic that names a method.
   pub fn combine_method_users(&self, name: &str) -> Outcome<Vec<String>> {
      Ok(per_owner(&self.logic_references(
         &[COMBINE_KEY],
         name,
         None,
         "",
      )?))
   }

   /// The lines of the game's scripts that name a method.
   pub fn scripts_with_combine_method(&self, name: &str) -> Outcome<Vec<String>> {
      let manifest = self.scripts_manifest();
      let Some(folder) = manifest.as_deref().and_then(Path::parent) else {
         return Ok(Vec::new());
      };
      let kinds = statement_kinds()?;
      let mut found = Vec::new();

      for path in scripts_in(folder) {
         let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
         };
         let file = path.strip_prefix(folder).unwrap_or(&path).to_string_lossy();
         let file = file.replace(std::path::MAIN_SEPARATOR, "/");
         let lines = lines(&text).into_iter().zip(1..);
         let named = lines.filter(|(line, _)| names_entry(line, SCRIPT_WORD, &kinds, name));
         found.extend(named.map(|(_, number)| format!("{file}: line {number}")));
      }

      Ok(found)
   }

   /// Changes the list of methods; refused when the battle compiled before and does not after it.
   fn amend_combine_methods(&self, change: impl FnOnce(&mut Vec<Json>)) -> Outcome<()> {
      self.guarded(|| {
         self.amend(COMBINE_KEY, |data| change(data.list_or_new(COMBINE_KEY)));
         Ok(())
      })
   }

   /// Changes a method, without a check of the battle.
   fn change_combine_method<T>(
      &self,
      name: &str,
      change: impl FnOnce(&mut Json) -> Outcome<T>,
   ) -> Outcome<T> {
      self.combine_method(name)?;
      self.amend(COMBINE_KEY, |data| {
         let method = records_of(data, COMBINE_KEY).find(|method| is_named(method, name));

         match method {
            Some(method) => change(method),
            None => refuse!("no combination method {}", repr_text(name)),
         }
      })
   }

   /// Changes a method; refused when the battle compiled before and does not after it.
   fn amend_combine_method(&self, name: &str, change: impl FnOnce(&mut Json) -> Outcome<()>) -> Outcome<()> {
      self.guarded(|| self.change_combine_method(name, change))
   }

   fn checked_combine_name(&self, name: &str, current: Option<&str>) -> Outcome<String> {
      let name = name.trim();

      if name.is_empty() {
         refuse!("a combination method needs a name");
      }

      if Some(name) != current && self.combine_method_names().iter().any(|own| own == name) {
         refuse!("there is already a combination method {}", repr_text(name));
      }

      Ok(name.to_string())
   }

   /// Adds a method that happens at once and gives its first input's species, inside a step of the battle.
   pub fn add_combine_method(&self, name: &str, count: i64, index: Option<i64>) -> Outcome<()> {
      let name = self.checked_combine_name(name, None)?;
      let most = most_inputs();

      if self.combine_methods().len() as i64 >= MAX_METHODS {
         refuse!("at most {MAX_METHODS} combination methods");
      }

      if !(MIN_INPUTS..=most).contains(&count) {
         refuse!("inputs: {MIN_INPUTS} to {most} (got {count})");
      }

      let slot = |role: String| Json::object([(ROLE_KEY, role.into())]);
      let rule = Json::object([(RULE_KINDS[2], format!("{}.species", DEFAULT_ROLES[0]).into())]);
      let inputs = Json::object([
         (COUNT_KEY, count.into()),
         (SLOTS_KEY, Json::array(default_roles(count).map(slot))),
      ]);
      let method = Json::object([
         (NAME_KEY, name.into()),
         (KIND_KEY, IMMEDIATE.into()),
         (INPUTS_KEY, inputs),
         (RESULTS_KEY, Json::array([rule])),
      ]);
      self.amend_combine_methods(|methods| methods.insert(super::place_in(methods.len(), index), method))
   }

   /// The effect logic that reads the inputs of a method by its name.
   fn readers_of_inputs(&self, name: &str) -> Outcome<Vec<String>> {
      let mut found = Vec::new();

      for role in roles_of(&self.combine_method(name)?) {
         let qualified = format!("{name}.{role}");
         found.extend(self.follow_input_subject(&qualified, None)?);
         let items = self.logic_references(&[COMBINE_ITEMS_LIST], &qualified, None, "")?;
         found.extend(per_owner(&items));
      }

      found.sort();
      found.dedup();
      Ok(found)
   }

   /// Removes a method that no logic, no script and no nursery names, inside a step of the battle.
   pub fn remove_combine_method(&self, name: &str) -> Outcome<()> {
      self.combine_method(name)?;
      let mut users = self.combine_method_users(name)?;
      users.extend(self.scripts_with_combine_method(name)?);
      let mut renaming = Renaming {
         old: name,
         new: None,
         found: Vec::new(),
      };
      follow_nursery_method(&mut self.structure().data().clone(), &mut renaming);
      users.extend(renaming.found);

      for reader in self.readers_of_inputs(name)? {
         if !users.contains(&reader) {
            users.push(reader);
         }
      }

      if !users.is_empty() {
         refuse!(
            "combination method {} is used by {}",
            repr_text(name),
            users.join(", ")
         );
      }

      self.amend_combine_methods(|methods| {
         if let Some(place) = methods.iter().position(|method| is_named(method, name)) {
            methods.remove(place);
         }
      })
   }

   /// Renames a method, inside a step of the battle; the nurseries and the effect logic follow, and the game's
   /// scripts with [`BattleProject::follow_combine_method_in_scripts`]. Gives the places that did.
   pub fn rename_combine_method(&self, old: &str, new: &str) -> Outcome<Vec<String>> {
      let new = self.checked_combine_name(new, Some(old))?;
      self.combine_method(old)?;
      self.guarded(|| {
         let roles = self.change_combine_method(old, |method| {
            method.set(NAME_KEY, new.as_str());
            Ok(roles_of(method))
         })?;
         let mut renaming = Renaming {
            old,
            new: Some(&new),
            found: Vec::new(),
         };
         self
            .structure()
            .amend(|structure| follow_nursery_method(structure, &mut renaming));
         let mut readers = Vec::new();

         for role in roles {
            let (before, after) = (format!("{old}.{role}"), format!("{new}.{role}"));
            readers.extend(self.follow_input(&before, &after)?);
         }

         readers.sort();
         readers.dedup();
         let mut places = self.logic_references(&[COMBINE_KEY], old, Some(&new), RENAME_LABEL)?;
         places.extend(readers);
         places.extend(renaming.found.iter().map(|place| format!("{PLACE}: {place}")));
         Ok(places)
      })
   }

   /// Renames a method in the game's scripts, which are saved at once. Gives the places.
   pub fn follow_combine_method_in_scripts(&self, old: &str, new: &str) -> Outcome<Vec<String>> {
      let kinds = statement_kinds()?;
      let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
      let name = StatementName {
         word: SCRIPT_WORD,
         kinds: &kinds,
         ..StatementName::default()
      };
      let places = follow_rename(self.scripts_manifest().as_deref(), &name, old, new.trim());
      Ok(places.iter().map(|place| format!("scripts: {place}")).collect())
   }

   /// The effect logic that reads an input (`input.ROLE` or `input.METHOD.ROLE`); with a new name it is renamed.
   fn follow_input_subject(&self, old: &str, new: Option<&str>) -> Outcome<Vec<String>> {
      let before = format!("{INPUT_SUBJECT}.{old}");
      let after = new.map(|new| format!("{INPUT_SUBJECT}.{new}"));
      let mut found = Vec::new();

      for mut source in self.parsed_sources()? {
         let mut changed = Vec::new();

         for (index, (owner, _)) in source.owners.iter_mut().enumerate() {
            if follow_subject(owner, &before, after.as_deref()) {
               let (kind, name) = owner_name(owner);
               found.push(format!("{}: {kind} {name}", source.relative));
               changed.push(index);
            }
         }

         if !changed.is_empty() && after.is_some() {
            let text = source.with_owners_rewritten(|index| changed.contains(&index))?;
            write_source(&source.document, &text, &format!("{RENAME_LABEL}{FOLLOW_LABEL}"))?;
         }
      }

      Ok(found)
   }

   /// Renames an input in the effect logic: what reads it, and the item given to it.
   fn follow_input(&self, old: &str, new: &str) -> Outcome<Vec<String>> {
      let mut places = self.follow_input_subject(old, Some(new))?;
      places.extend(self.logic_references(&[COMBINE_ITEMS_LIST], old, Some(new), RENAME_LABEL)?);
      Ok(places)
   }

   /// Moves a method up or down, inside a step of the battle.
   pub fn move_combine_method(&self, name: &str, distance: isize) -> Outcome<()> {
      let names = self.combine_method_names();
      let Some(from) = names.iter().position(|own| own == name) else {
         refuse!("no combination method {}", repr_text(name));
      };

      match moved_place(from, distance, names.len()) {
         Some(to) => self.amend_combine_methods(|methods| super::swap(methods, from, to)),
         None => Ok(()),
      }
   }

   /// Sets a key of a method; its usual value leaves it out.
   fn set_combine_key(&self, name: &str, key: &str, value: Option<Json>) -> Outcome<()> {
      self.amend_combine_method(name, |method| {
         set_or_remove(method, key, value);
         Ok(())
      })
   }

   /// Sets what menus show of a method; its name when it is empty.
   pub fn set_combine_label(&self, name: &str, label: &str) -> Outcome<()> {
      let label = label.trim();

      if label.chars().count() > MAX_LABEL_CHARS {
         refuse!("a label is at most {MAX_LABEL_CHARS} letters");
      }

      let label = Some(label).filter(|label| !label.is_empty() && *label != name);
      self.set_combine_key(name, LABEL_KEY, label.map(Json::from))
   }

   /// Sets one of a method's choices: its kind, its delivery, what happens to the inputs and to what they hold, or
   /// who chooses the result.
   pub fn set_combine_choice(&self, name: &str, key: &str, value: &str) -> Outcome<()> {
      let Some((_, what, words, is_first_usual)) = CHOICES.iter().find(|(own, ..)| *own == key) else {
         refuse!("{}: no choice of a combination method", repr_text(key));
      };
      check_choice(value, words, what)?;
      let is_usual = *is_first_usual && value == words[0];
      self.set_combine_key(name, key, (!is_usual).then(|| value.into()))
   }

   /// Sets one of a method's switches: whether eggs may be inputs, or whether inputs may come out of the boxes.
   pub fn set_combine_switch(&self, name: &str, key: &str, is_on: bool) -> Outcome<()> {
      self.set_combine_key(name, key, is_on.then(|| true.into()))
   }

   /// Sets the expression of the result's level; the usual one when it is empty.
   pub fn set_combine_level(&self, name: &str, expression: &str) -> Outcome<()> {
      let text = Some(expression.trim()).filter(|text| !text.is_empty() && *text != DEFAULT_LEVEL);
      self.set_combine_key(name, LEVEL_KEY, text.map(Json::from))
   }

   /// Sets the expression of the odds or the fee; none when it is empty.
   pub fn set_combine_value(&self, name: &str, key: &str, expression: &str) -> Outcome<()> {
      if !VALUE_KEYS.contains(&key) {
         refuse!("{}: odds or fee", repr_text(key));
      }

      let text = Some(expression.trim()).filter(|text| !text.is_empty());
      let value = text.map(|text| Json::object([(VALUE_KEY, text.into())]));
      self.set_combine_key(name, key, value)
   }

   /// Sets the message a method shows at a moment, or none.
   pub fn set_combine_message(&self, name: &str, moment: &str, key: Option<&str>) -> Outcome<()> {
      check_choice(moment, &MESSAGE_MOMENTS, "moment")?;
      let key = key.filter(|key| !key.is_empty());

      if let Some(key) = key.filter(|key| !self.message_keys().iter().any(|own| own == key)) {
         refuse!("{} is not one of the battle's messages", repr_text(key));
      }

      self.amend_combine_method(name, |method| {
         let given = method.get(MESSAGES_KEY);
         let given = given.filter(|messages| messages.as_object().is_some());
         let mut messages = given.cloned().unwrap_or_else(|| Json::object([]));
         set_or_remove(&mut messages, moment, key.map(Json::from));
         let is_empty = messages.as_object().is_none_or(|messages| messages.is_empty());
         let mut ordered = Json::object([]);

         for moment in MESSAGE_MOMENTS {
            if let Some(key) = messages.get(moment) {
               ordered.set(moment, key.clone());
            }
         }

         set_or_remove(method, MESSAGES_KEY, (!is_empty).then_some(ordered));
         Ok(())
      })
   }
}
