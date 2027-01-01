//! The effects that happen every few steps, as the structure states them.

use super::followers::follow_step_effect;
use super::{PLACE, listed, moved_place, place_in, set_or_remove, swap};
use crate::battle::effect_owners::owner_reference;
use crate::battle::project::BattleProject;
use crate::battle::renames::{Renaming, records_of};
use crate::battle::structure::species_fields::per_owner;
use crate::compilers::battle::field::{
   DAMAGE_RULES, MAX_EVERY, MAX_LABEL_CHARS, MAX_STEP_EFFECTS, STEP_EFFECTS_KEY, STEP_MOMENTS,
   compile_step_effects, step_variable,
};
use crate::compilers::battle::logic::GLOBAL_KIND;
use crate::compilers::battle::texts::{MessageNames, declared_messages};
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;
use crate::scripts::renames::{StatementName, follow_rename};

/// The hook the effects run.
pub const HOOK: &str = "steps";

/// The steps between two times of a new effect.
pub const NEW_EVERY: i64 = 4;

/// What an edit of an effect's logic is called when it follows a rename.
const RENAME_LABEL: &str = "Rename step effect";

/// The order the engine runs the logic in: the game's own rules, then what a member has.
const HANDLER_ORDER: [&str; 4] = [GLOBAL_KIND, "status", "passive", "item"];

/// An effect's name and how often it happens; 0 while its number of steps is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRule {
   /// Its name.
   pub name: String,
   /// The steps between two times.
   pub every: i64,
}

/// An effect with its defaults filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepEffect {
   /// Its name.
   pub name: String,
   /// What menus show.
   pub label: String,
   /// The steps between two times; 0 while the number is wrong.
   pub every: i64,
   /// What happens to a member it takes to 0 hit points.
   pub damage: String,
   /// The messages by moment.
   pub messages: Vec<(String, String)>,
   /// The game script that runs after it did something.
   pub script: Option<String>,
   /// The variable that counts its steps.
   pub variable: String,
   /// The logic that names it.
   pub users: Vec<String>,
}

impl StepEffect {
   /// The effect in a line.
   pub fn text(&self) -> String {
      let messages: Vec<String> = self
         .messages
         .iter()
         .map(|(moment, key)| format!("{moment} {key}"))
         .collect();
      let or = |names: &[String], none: &str| {
         if names.is_empty() {
            none.to_string()
         } else {
            names.join(", ")
         }
      };
      format!(
         "{} ({}): every {} steps, {}; {}; script {}; counter {}; used by {}",
         self.name,
         self.label,
         self.every,
         self.damage,
         or(&messages, "no messages"),
         self.script.as_deref().unwrap_or("none"),
         self.variable,
         or(&self.users, "nobody")
      )
   }
}

/// Logic that runs with the effects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepHandler {
   /// The kind of its owner.
   pub kind: String,
   /// The owner.
   pub name: String,
   /// The source it is in.
   pub file: String,
}

fn checked_every(every: i64) -> Outcome<i64> {
   if !(1..=MAX_EVERY).contains(&every) {
      refuse!("every: 1 to {MAX_EVERY} steps (got {every})");
   }

   Ok(every)
}

impl BattleProject {
   /// The effects of the structure with a name.
   pub fn step_effects(&self) -> Vec<Json> {
      let effects = self.list(STEP_EFFECTS_KEY);
      effects
         .iter()
         .filter(|effect| effect.text("name").is_some())
         .cloned()
         .collect()
   }

   /// How often each effect happens.
   pub fn step_rules(&self) -> Vec<StepRule> {
      let rule = |effect: &Json| StepRule {
         name: effect.text("name").unwrap_or_default().to_string(),
         every: effect.integer("every").unwrap_or_default(),
      };
      self.step_effects().iter().map(rule).collect()
   }

   /// The names of the effects.
   pub fn step_effect_names(&self) -> Vec<String> {
      self.step_rules().into_iter().map(|rule| rule.name).collect()
   }

   /// The effects with their defaults and what names them.
   pub fn step_effect_rows(&self) -> Outcome<Vec<StepEffect>> {
      let row = |effect: &Json| {
         let name = effect.text("name").unwrap_or_default();
         let messages = effect.get("messages").and_then(Json::as_object);
         let messages = messages.into_iter().flatten();
         Ok(StepEffect {
            name: name.to_string(),
            label: effect.get("label").map_or(name.to_string(), plain),
            every: effect.integer("every").unwrap_or_default(),
            damage: effect.get("damage").map_or(DAMAGE_RULES[0].to_string(), plain),
            messages: messages
               .filter_map(|(moment, key)| Some((moment.clone(), key.as_text()?.to_string())))
               .collect(),
            script: effect
               .text("script")
               .filter(|script| !script.is_empty())
               .map(str::to_string),
            variable: step_variable(name),
            users: per_owner(&self.logic_references(&[STEP_EFFECTS_KEY], name, None, "")?),
         })
      };
      self.step_effects().iter().map(row).collect()
   }

   /// The effects in lines.
   pub fn step_effect_lines(&self) -> Outcome<Vec<String>> {
      Ok(self.step_effect_rows()?.iter().map(StepEffect::text).collect())
   }

   /// The battle's messages by number; nothing for one of the engine's it does not have.
   pub(super) fn declared_messages(&self) -> MessageNames {
      let messages = self.value("messages").map(|messages| messages.clone());
      let messages = messages.filter(|messages| messages.as_object().is_some());
      declared_messages(&messages.unwrap_or_else(|| Json::object([])))
   }

   /// What the engine says about the effects.
   pub fn check_step_effects(&self) -> Outcome<()> {
      let battle = self.merged();
      compile_step_effects(battle.get(STEP_EFFECTS_KEY), &self.declared_messages(), PLACE).map(drop)
   }

   fn change_steps<T>(&self, change: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
      self.guarded_section(|| self.check_step_effects(), change)
   }

   fn step_effect(&self, name: &str) -> Outcome<Json> {
      let found = self
         .step_effects()
         .into_iter()
         .find(|effect| effect.text("name") == Some(name));
      match found {
         Some(effect) => Ok(effect),
         None => refuse!(
            "no step effect {} (step effects: {})",
            repr_text(name),
            listed(&self.step_effect_names())
         ),
      }
   }

   fn amend_step_effect(&self, name: &str, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      self.step_effect(name)?;
      self.change_steps(|| {
         self.amend(STEP_EFFECTS_KEY, |data| {
            let mut effects = records_of(data, STEP_EFFECTS_KEY);

            if let Some(effect) = effects.find(|effect| effect.text("name") == Some(name)) {
               change(effect);
            }
         });
         Ok(())
      })
   }

   fn checked_step_name(&self, name: &str, current: Option<&str>) -> Outcome<String> {
      let name = name.trim();

      if name.is_empty() {
         refuse!("a step effect needs a name");
      }

      if Some(name) != current && self.step_effect_names().iter().any(|own| own == name) {
         refuse!("there is already a step effect {}", repr_text(name));
      }

      Ok(name.to_string())
   }

   /// Adds an effect, at a place or at the end. Gives its name.
   pub fn add_step_effect(&self, name: &str, every: i64, index: Option<i64>) -> Outcome<String> {
      let name = self.checked_step_name(name, None)?;
      let every = checked_every(every)?;

      if self.step_effects().len() >= MAX_STEP_EFFECTS {
         refuse!("at most {MAX_STEP_EFFECTS} step effects");
      }

      self.change_steps(|| {
         self.amend(STEP_EFFECTS_KEY, |data| {
            let effects = data.list_or_new(STEP_EFFECTS_KEY);
            let place = place_in(effects.len(), index);
            effects.insert(
               place,
               Json::object([("name", name.as_str().into()), ("every", every.into())]),
            );
         });
         Ok(())
      })?;
      Ok(name)
   }

   /// What names an effect: logic, the eggs, the nurseries and the calls.
   pub fn step_effect_users(&self, name: &str) -> Outcome<Vec<String>> {
      let mut users = per_owner(&self.logic_references(&[STEP_EFFECTS_KEY], name, None, "")?);
      let mut renaming = Renaming {
         old: name,
         new: None,
         found: Vec::new(),
      };
      follow_step_effect(&mut self.structure().data().clone(), &mut renaming);
      users.extend(renaming.found);
      Ok(users)
   }

   /// Removes an effect nothing names.
   pub fn remove_step_effect(&self, name: &str) -> Outcome<()> {
      self.step_effect(name)?;
      let users = self.step_effect_users(name)?;

      if !users.is_empty() {
         refuse!("step effect {} is used by {}", repr_text(name), users.join(", "));
      }

      self.change_steps(|| {
         self.amend(STEP_EFFECTS_KEY, |data| {
            let effects = data.list_or_new(STEP_EFFECTS_KEY);

            if let Some(index) = effects
               .iter()
               .position(|effect| effect.text("name") == Some(name))
            {
               effects.remove(index);
            }
         });
         Ok(())
      })
   }

   /// Renames an effect; the logic, the eggs, the nurseries and the calls follow, and the game's scripts with
   /// [`BattleProject::follow_step_effect_in_scripts`]. Gives the places that did.
   pub fn rename_step_effect(&self, old: &str, new: &str) -> Outcome<Vec<String>> {
      let new = self.checked_step_name(new, Some(old))?;
      self.step_effect(old)?;
      self.change_steps(|| {
         let mut renaming = Renaming {
            old,
            new: Some(&new),
            found: Vec::new(),
         };
         self.structure().amend(|structure| {
            for effect in records_of(structure, STEP_EFFECTS_KEY)
               .filter(|effect| effect.text("name") == Some(old))
               .take(1)
            {
               effect.set("name", new.as_str());
            }

            follow_step_effect(structure, &mut renaming);
         });
         let mut places = self.logic_references(&[STEP_EFFECTS_KEY], old, Some(&new), RENAME_LABEL)?;
         places.extend(renaming.found.iter().map(|place| format!("{PLACE}: {place}")));
         Ok(places)
      })
   }

   /// Renames an effect's counter in the game's scripts, which are saved at once. Gives the places.
   pub fn follow_step_effect_in_scripts(&self, old: &str, new: &str) -> Vec<String> {
      let name = StatementName {
         implicit: vec![(step_variable(old), step_variable(new))],
         ..StatementName::default()
      };
      let places = follow_rename(self.scripts_manifest().as_deref(), &name, old, new);
      places.iter().map(|place| format!("scripts: {place}")).collect()
   }

   /// Moves an effect up or down.
   pub fn move_step_effect(&self, name: &str, distance: isize) -> Outcome<()> {
      let names = self.step_effect_names();
      let Some(from) = names.iter().position(|own| own == name) else {
         refuse!("no step effect {}", repr_text(name));
      };
      let Some(to) = moved_place(from, distance, names.len()) else {
         return Ok(());
      };
      self.change_steps(|| {
         self.amend(STEP_EFFECTS_KEY, |data| {
            swap(data.list_or_new(STEP_EFFECTS_KEY), from, to)
         });
         Ok(())
      })
   }

   /// Sets what menus show; without a text its name.
   pub fn set_step_label(&self, name: &str, label: &str) -> Outcome<()> {
      let label = label.trim();

      if label.chars().count() > MAX_LABEL_CHARS {
         refuse!("a label is at most {MAX_LABEL_CHARS} letters");
      }

      let label = Some(label).filter(|label| !label.is_empty() && *label != name);
      self.amend_step_effect(name, |effect| {
         set_or_remove(effect, "label", label.map(Json::from))
      })
   }

   /// Sets the steps between two times.
   pub fn set_step_every(&self, name: &str, every: i64) -> Outcome<()> {
      let every = checked_every(every)?;
      self.amend_step_effect(name, |effect| effect.set("every", every))
   }

   /// Sets what happens to a member the effect takes to 0 hit points.
   pub fn set_step_damage(&self, name: &str, damage: &str) -> Outcome<()> {
      if !DAMAGE_RULES.contains(&damage) {
         refuse!(
            "damage: one of {} (got {})",
            DAMAGE_RULES.join(", "),
            repr_text(damage)
         );
      }

      let damage = Some(damage).filter(|damage| *damage != DAMAGE_RULES[0]);
      self.amend_step_effect(name, |effect| {
         set_or_remove(effect, "damage", damage.map(Json::from))
      })
   }

   /// Sets the message shown at a moment, or none.
   pub fn set_step_message(&self, name: &str, moment: &str, key: Option<&str>) -> Outcome<()> {
      if !STEP_MOMENTS.contains(&moment) {
         refuse!(
            "moment: one of {} (got {})",
            STEP_MOMENTS.join(", "),
            repr_text(moment)
         );
      }

      let key = key.filter(|key| !key.is_empty());

      if let Some(key) = key.filter(|key| !self.message_keys().iter().any(|own| own == key)) {
         refuse!("{} is not one of the battle's messages", repr_text(key));
      }

      self.amend_step_effect(name, |effect| {
         let given = effect
            .get("messages")
            .filter(|messages| messages.as_object().is_some());
         let mut messages = given.cloned().unwrap_or_else(|| Json::object([]));
         set_or_remove(&mut messages, moment, key.map(Json::from));
         let is_empty = messages.as_object().is_none_or(|messages| messages.is_empty());
         let mut ordered = Json::object([]);

         for moment in STEP_MOMENTS {
            if let Some(key) = messages.get(moment) {
               ordered.set(moment, key.clone());
            }
         }

         set_or_remove(effect, "messages", (!is_empty).then_some(ordered));
      })
   }

   /// Sets the game script that runs after the effect did something, or none.
   pub fn set_step_script(&self, name: &str, script: &str) -> Outcome<()> {
      let script = Some(script.trim()).filter(|script| !script.is_empty());
      self.amend_step_effect(name, |effect| {
         set_or_remove(effect, "script", script.map(Json::from))
      })
   }

   /// The logic that runs with the effects, in the engine's order.
   pub fn step_handlers(&self) -> Outcome<Vec<StepHandler>> {
      let mut found = Vec::new();

      for row in self.logic_owners(None)? {
         let tree = self.owner_tree(&owner_reference(&row.kind, &row.name))?;
         let runs = tree
            .entries("handlers")
            .iter()
            .any(|handler| handler.text("on") == Some(HOOK));

         if runs {
            found.push(StepHandler {
               kind: row.kind,
               name: row.name,
               file: row.file,
            });
         }
      }

      let place = |handler: &StepHandler| {
         let place = HANDLER_ORDER.iter().position(|kind| *kind == handler.kind);
         place.unwrap_or(HANDLER_ORDER.len())
      };
      found.sort_by_key(place);
      Ok(found)
   }
}
