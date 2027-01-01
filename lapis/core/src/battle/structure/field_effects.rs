//! The effects that run outside of battles for a number of steps or minutes.

use super::record_lists::RecordList;
use super::species_fields::per_owner;
use super::{PLACE, set_or_remove};
use crate::battle::project::BattleProject;
use crate::compilers::battle::field::{
   FIELD_EFFECTS_KEY, MAX_EXPIRY_CHARS, MAX_FIELD_EFFECTS, MAX_LABEL_CHARS, STACKS, UNITS,
   compile_field_effects, effect_variable, end_script,
};
use crate::compilers::script::Language;
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;
use crate::scripts::renames::{StatementName, follow_rename};

/// What an edit of effect logic is called when it follows a rename.
const RENAME_LABEL: &str = "Rename field effect";

/// The script statement about field effects, and the engine's list of the words after it.
const STATEMENT: &str = "field_effect";
const STATEMENT_KINDS: &str = "FieldEffectOp";

const EFFECTS: RecordList = RecordList {
   key: FIELD_EFFECTS_KEY,
   word: "field effect",
   check: BattleProject::check_field_effects,
};

/// A field effect with its defaults filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldEffect {
   /// Its name.
   pub name: String,
   /// What menus show.
   pub label: String,
   /// What it counts.
   pub unit: String,
   /// What starting it while it runs does.
   pub stack: String,
   /// The message shown when it ends; empty for none.
   pub expiry: String,
   /// Whether a save keeps it.
   pub persists: bool,
   /// The script variable of what is left of it.
   pub variable: String,
   /// The script that shows its message.
   pub end_script: Option<String>,
   /// The effect logic that names it.
   pub users: Vec<String>,
}

impl FieldEffect {
   /// The effect in a line.
   pub fn text(&self) -> String {
      let expiry = if self.expiry.is_empty() {
         "no message".to_string()
      } else {
         repr_text(&self.expiry)
      };
      let users = if self.users.is_empty() {
         "nobody".to_string()
      } else {
         self.users.join(", ")
      };
      format!(
         "{} ({}): {}, {}, {}; ends with {expiry}; variable {}; used by {users}",
         self.name,
         self.label,
         self.unit,
         self.stack,
         if self.persists { "persists" } else { "ends on load" },
         self.variable,
      )
   }
}

fn checked_unit(unit: &str) -> Outcome<()> {
   if !UNITS.contains(&unit) {
      refuse!("unit: one of {} (got {})", UNITS.join(", "), repr_text(unit));
   }

   Ok(())
}

/// What menus show for a record; nothing when it is its name.
pub(super) fn checked_label<'a>(name: &str, label: &'a str) -> Outcome<Option<&'a str>> {
   let label = label.trim();

   if label.chars().count() > MAX_LABEL_CHARS {
      refuse!("a label is at most {MAX_LABEL_CHARS} letters");
   }

   Ok(Some(label).filter(|label| !label.is_empty() && *label != name))
}

impl BattleProject {
   /// What the engine says about the field effects.
   pub fn check_field_effects(&self) -> Outcome<()> {
      compile_field_effects(self.merged().get(FIELD_EFFECTS_KEY), PLACE).map(drop)
   }

   /// The names of the field effects.
   pub fn field_effect_names(&self) -> Vec<String> {
      EFFECTS.names(self)
   }

   fn field_effect_users(&self, name: &str) -> Outcome<Vec<String>> {
      Ok(per_owner(&self.logic_references(
         &[FIELD_EFFECTS_KEY],
         name,
         None,
         "",
      )?))
   }

   /// The field effects with their defaults and what names them.
   pub fn field_effects(&self) -> Outcome<Vec<FieldEffect>> {
      let row = |effect: &Json| {
         let name = effect.text("name").unwrap_or_default();
         let or = |key: &str, usual: &str| effect.get(key).map_or(usual.to_string(), plain);
         let expiry = effect.text("expiry");
         Ok(FieldEffect {
            name: name.to_string(),
            label: or("label", name),
            unit: or("unit", ""),
            stack: or("stack", STACKS[0]),
            expiry: expiry.unwrap_or_default().to_string(),
            persists: effect.get("persists").is_none_or(Json::is_true),
            variable: effect_variable(name),
            end_script: expiry.map(|_| end_script(name)),
            users: self.field_effect_users(name)?,
         })
      };
      EFFECTS.records(self).iter().map(row).collect()
   }

   /// Adds a field effect; without a unit it counts steps.
   pub fn add_field_effect(&self, name: &str, unit: Option<&str>, index: Option<i64>) -> Outcome<()> {
      let name = EFFECTS.checked_name(self, name, None)?;
      let unit = unit.unwrap_or(UNITS[0]);
      checked_unit(unit)?;

      if self.field_effect_names().len() >= MAX_FIELD_EFFECTS {
         refuse!("at most {MAX_FIELD_EFFECTS} field effects");
      }

      EFFECTS.add(
         self,
         Json::object([("name", name.into()), ("unit", unit.into())]),
         index,
      )
   }

   /// Removes a field effect no effect logic names.
   pub fn remove_field_effect(&self, name: &str) -> Outcome<()> {
      EFFECTS.find(self, name)?;
      let users = self.field_effect_users(name)?;

      if !users.is_empty() {
         refuse!("field effect {} is used by {}", repr_text(name), users.join(", "));
      }

      EFFECTS.remove(self, name)
   }

   /// Renames a field effect; effect logic follows, and the game's scripts with
   /// [`BattleProject::follow_field_effect_in_scripts`]. Gives the places that did.
   pub fn rename_field_effect(&self, old: &str, new: &str) -> Outcome<Vec<String>> {
      let new = EFFECTS.checked_name(self, new, Some(old))?;
      EFFECTS.find(self, old)?;
      EFFECTS.change(self, || {
         EFFECTS.write(self, old, |effect| effect.set("name", new.as_str()));
         self.logic_references(&[FIELD_EFFECTS_KEY], old, Some(&new), RENAME_LABEL)
      })
   }

   /// Renames a field effect in the game's scripts with its variable and its last script; they are saved at once.
   /// Gives the places.
   pub fn follow_field_effect_in_scripts(&self, old: &str, new: &str) -> Vec<String> {
      let implicit = vec![
         (effect_variable(old), effect_variable(new)),
         (end_script(old), end_script(new)),
      ];
      self.follow_statement(STATEMENT, STATEMENT_KINDS, implicit, old, new)
   }

   /// Renames a name of a statement in the game's scripts. Gives the places.
   pub(super) fn follow_statement(
      &self,
      word: &str,
      kinds: &str,
      implicit: Vec<(String, String)>,
      old: &str,
      new: &str,
   ) -> Vec<String> {
      let Ok(language) = Language::current() else {
         return Vec::new();
      };
      let kinds: Vec<&str> = language.words(kinds).iter().map(String::as_str).collect();
      let name = StatementName {
         word,
         kinds: &kinds,
         mark: None,
         implicit,
      };
      let places = follow_rename(self.scripts_manifest().as_deref(), &name, old, new);
      places.iter().map(|place| format!("scripts: {place}")).collect()
   }

   /// Moves a field effect up or down.
   pub fn move_field_effect(&self, name: &str, distance: isize) -> Outcome<()> {
      EFFECTS.step(self, name, distance)
   }

   /// Sets what menus show; without a text its name.
   pub fn set_field_effect_label(&self, name: &str, label: &str) -> Outcome<()> {
      let label = checked_label(name, label)?;
      EFFECTS.amend(self, name, |effect| {
         set_or_remove(effect, "label", label.map(Json::from))
      })
   }

   /// Sets what a field effect counts.
   pub fn set_field_effect_unit(&self, name: &str, unit: &str) -> Outcome<()> {
      checked_unit(unit)?;
      EFFECTS.amend(self, name, |effect| effect.set("unit", unit))
   }

   /// Sets what starting a field effect while it runs does.
   pub fn set_field_effect_stack(&self, name: &str, stack: &str) -> Outcome<()> {
      if !STACKS.contains(&stack) {
         refuse!("stack: one of {} (got {})", STACKS.join(", "), repr_text(stack));
      }

      let stack = Some(stack).filter(|stack| *stack != STACKS[0]);
      EFFECTS.amend(self, name, |effect| {
         set_or_remove(effect, "stack", stack.map(Json::from))
      })
   }

   /// Sets the message shown when a field effect ends, or none.
   pub fn set_field_effect_expiry(&self, name: &str, message: &str) -> Outcome<()> {
      let message = message.trim();

      if message.chars().count() > MAX_EXPIRY_CHARS {
         refuse!("an expiry message is at most {MAX_EXPIRY_CHARS} letters");
      }

      let message = Some(message).filter(|message| !message.is_empty());
      EFFECTS.amend(self, name, |effect| {
         set_or_remove(effect, "expiry", message.map(Json::from))
      })
   }

   /// Sets whether a save keeps a field effect.
   pub fn set_field_effect_persists(&self, name: &str, persists: bool) -> Outcome<()> {
      EFFECTS.amend(self, name, |effect| {
         set_or_remove(effect, "persists", (!persists).then_some(false.into()))
      })
   }

   /// The field effects in lines.
   pub fn field_effect_lines(&self) -> Outcome<Vec<String>> {
      Ok(self.field_effects()?.iter().map(FieldEffect::text).collect())
   }
}
