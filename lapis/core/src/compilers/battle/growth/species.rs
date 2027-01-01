//! What each species can become: other species and forms of its own.

use std::collections::HashSet;

use indexmap::IndexMap;

use super::{BASE_FORM, GrowthSource, Rule, WhenScope, compile_rule};
use crate::compilers::battle::common::{NONE16, check_keys, flag_or, is_true, name_of, number, part};
use crate::compilers::battle::content::{
   base_stats, passives_and_filler, picture_key, short_list, species_numbers, types_and_filler,
};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// Most species a species can become.
pub const MAX_TRANSFORMS: usize = 8;

/// Most forms of a species.
pub const MAX_FORMS: usize = 15;

/// The flag of a transformation that uses the item up.
pub const TAKES_ITEM: i64 = 1;

/// The keys of a transformation.
const TRANSFORM_KEYS: [&str; 5] = ["into", "when", "on", "takes_item", "also"];

/// The keys of a form.
const FORM_KEYS: [&str; 8] = ["name", "types", "base", "passives", "front", "back", "when", "on"];

/// The keys of the entry that gives the rule back to the species' own form.
const BASE_KEYS: [&str; 3] = ["name", "when", "on"];

/// Whether a text can name a form.
fn is_form_name(name: &str) -> bool {
   name.starts_with(|c: char| c.is_ascii_alphabetic())
      && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Compiles the growth of every species.
pub(super) struct SpeciesGrowth<'a> {
   /// What growth is compiled with.
   pub source: &'a GrowthSource<'a>,
   /// The compiled transformation rules.
   pub transformation: &'a Json,
   /// What rules can name.
   pub scope: &'a WhenScope,
   /// The names of the stats.
   pub stat_names: Vec<String>,
   /// The rules so far.
   pub rules: Vec<Rule>,
}

impl SpeciesGrowth<'_> {
   /// Compiles all species, in the order of the compiled ones.
   pub fn compile(&mut self, entries: &[Json], at: &str) -> Outcome<Vec<Json>> {
      let places: IndexMap<&str, usize> = entries
         .iter()
         .enumerate()
         .map(|(index, entry)| (name_of(entry), index))
         .collect();
      let numbers = species_numbers(self.source.species);
      let mut grown = Vec::new();

      for species in self.source.species {
         let name = name_of(species);
         let index = places[name];
         let at = format!("{at}: species[{index}] ({name})");
         let entry = &entries[index];
         let transforms = self.transforms(entry, name, &numbers, &at)?;
         let (forms, base_rule) = self.forms(entry, species, &at)?;
         let base_triggers = base_rule.map_or(0, |rule| self.rules[rule].triggers);
         grown.push(Json::object([
            ("name", name.into()),
            ("transforms", Json::Array(transforms)),
            ("forms", Json::Array(forms)),
            ("base_rule", base_rule.map_or(Json::Null, Json::from)),
            ("base_triggers", base_triggers.into()),
         ]));
      }

      Ok(grown)
   }

   /// Compiles a rule and returns its number.
   fn add_rule(&mut self, entry: &Json, owner: &str, at: &str) -> Outcome<usize> {
      let rule = compile_rule(part(entry, "when"), entry.get("on"), owner, self.scope, at)?;
      self.rules.push(rule);
      Ok(self.rules.len() - 1)
   }

   fn transforms(
      &mut self,
      entry: &Json,
      name: &str,
      numbers: &IndexMap<&str, i64>,
      at: &str,
   ) -> Outcome<Vec<Json>> {
      let entries = entry
         .get("transforms")
         .map_or(Some(&[][..]), |given| given.as_array().map(Vec::as_slice));
      let Some(entries) = entries.filter(|entries| entries.len() <= MAX_TRANSFORMS) else {
         refuse!("{at}.transforms: a list of at most {MAX_TRANSFORMS} rules");
      };
      let number_of = |value: &Json| value.as_text().and_then(|name| numbers.get(name).copied());
      let mut transforms = Vec::new();

      for (index, entry) in entries.iter().enumerate() {
         let at = format!("{at}.transforms[{index}]");
         check_keys(entry, &TRANSFORM_KEYS, &at)?;
         let into = entry
            .text("into")
            .filter(|into| *into != name)
            .unwrap_or_default();
         let Some(target) = numbers.get(into) else {
            refuse!("{at}.into: another species");
         };
         let beside = part(entry, "also");
         let also = if beside.is_null() {
            Some(NONE16)
         } else {
            number_of(beside)
         };
         let Some(also) = also else {
            refuse!("{at}.also: a species (made beside it into a free party slot)");
         };
         let takes_item = flag_or(entry, "takes_item", false, &at)?;

         if !entry.has("when") {
            refuse!("{at}.when: required (the rule's expression)");
         }

         let rule = self.add_rule(entry, &format!("{name} -> {into}"), &at)?;
         transforms.push(Json::object([
            ("into", (*target).into()),
            ("into_name", into.into()),
            ("also", also.into()),
            ("also_name", beside.clone()),
            ("rule", rule.into()),
            ("flags", if takes_item { TAKES_ITEM } else { 0 }.into()),
            ("triggers", self.rules[rule].triggers.into()),
         ]));
      }

      Ok(transforms)
   }

   /// Refuses a form with a rule when the record cannot keep it.
   fn require_stored_form(&self, at: &str) -> Outcome<()> {
      if !is_true(self.transformation, "form_stored") {
         refuse!(
            "{at}.when: a form chosen by rules is written to the record: the form role {} must be stored",
            repr(part(self.transformation, "form_role_name"))
         );
      }

      Ok(())
   }

   /// The forms of a species, and the rule that gives it its own form back.
   fn forms(&mut self, entry: &Json, species: &Json, at: &str) -> Outcome<(Vec<Json>, Option<usize>)> {
      let name = name_of(species);
      let entries = entry
         .get("forms")
         .map_or(Some(&[][..]), |given| given.as_array().map(Vec::as_slice));
      let Some(entries) = entries.filter(|entries| entries.len() <= MAX_FORMS) else {
         refuse!("{at}.forms: a list of at most {MAX_FORMS} forms");
      };

      if !entries.is_empty() && part(self.transformation, "form_role").is_null() {
         refuse!("{at}.forms: the structure's transformation.form_role names no record role for the form");
      }

      let mut seen = HashSet::from([BASE_FORM.to_string()]);
      let mut base_rule = None;
      let mut forms = Vec::new();

      for (index, entry) in entries.iter().enumerate() {
         let at = format!("{at}.forms[{index}]");
         check_keys(entry, &FORM_KEYS, &at)?;
         let form = entry.text("name").unwrap_or_default();

         if form.to_lowercase() == BASE_FORM {
            let has_more = entry
               .as_object()
               .is_some_and(|keys| keys.keys().any(|key| !BASE_KEYS.contains(&key.as_str())));

            if base_rule.is_some() || has_more || !entry.has("when") {
               refuse!(
                  "{at}: a {} entry gives the rule back to the species' own form: only when (and on), once",
                  repr_text(BASE_FORM)
               );
            }

            self.require_stored_form(&at)?;
            base_rule = Some(self.add_rule(entry, &format!("{name} form {BASE_FORM}"), &at)?);
            continue;
         }

         if !is_form_name(form) || !seen.insert(form.to_lowercase()) {
            refuse!(
               "{at}.name: a new word ({} is the species itself)",
               repr_text(BASE_FORM)
            );
         }

         forms.push(self.form(entry, species, &at)?);
      }

      Ok((forms, base_rule))
   }

   fn form(&mut self, entry: &Json, species: &Json, at: &str) -> Outcome<Json> {
      let form = name_of(entry);
      let lookups = self.source.lookups;
      let mut made = Json::object([("name", form.into())]);

      for key in ["base", "types", "passives", "front", "back"] {
         made.set(key, part(species, key).clone());
      }

      made.set("rule", Json::Null);
      made.set("triggers", 0);

      if let Some(types) = entry.get("types") {
         let most = self.source.types_per_species;
         let Some(types) = short_list(Some(types), most) else {
            refuse!("{at}.types: 1 to {most} types");
         };
         let types = types_and_filler(types, lookups, &format!("{at}.types"))?;
         made.set("types", Json::array(types));
      }

      if entry.has("base") {
         let base = base_stats(entry.get("base"), &self.stat_names, at)?;
         made.set("base", Json::array(base));
      }

      if let Some(passives) = entry.get("passives") {
         let slots = self.source.passive_slots.len();
         let Some(passives) = passives.as_array().filter(|passives| passives.len() <= slots) else {
            refuse!("{at}.passives: up to {slots}, one per passive slot");
         };
         let passives = passives_and_filler(passives, slots, lookups, &format!("{at}.passives"))?;
         made.set("passives", Json::array(passives));
      }

      for side in ["front", "back"] {
         if entry.has(side) {
            made.set(side, picture_key(entry.get(side), &format!("{at}.{side}"))?);
         }
      }

      if entry.has("when") {
         self.require_stored_form(at)?;
         let owner = format!("{} form {form}", name_of(species));
         let rule = self.add_rule(entry, &owner, at)?;
         made.set("rule", rule);
         made.set("triggers", self.rules[rule].triggers);
      } else if entry.has("on") {
         refuse!("{at}.on: only a form with `when` has triggers");
      }

      Ok(made)
   }
}

/// The names of the forms of all species: the species' own form first.
pub fn form_names(entries: &[Json]) -> Vec<String> {
   let mut names = indexmap::IndexSet::from([BASE_FORM.to_string()]);

   for form in entries.iter().flat_map(|entry| entry.entries("forms")) {
      if let Some(name) = form.text("name").filter(|name| name.to_lowercase() != BASE_FORM) {
         names.insert(name.to_string());
      }
   }

   names.into_iter().collect()
}

/// Whether a transformation uses the item up.
pub fn takes_item(transform: &Json) -> bool {
   number(transform, "flags") & TAKES_ITEM != 0
}
