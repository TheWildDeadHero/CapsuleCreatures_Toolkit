//! The moves used outside of battles: who can, on what, and the script that runs.

mod choices;

use std::collections::HashMap;

use indexmap::IndexMap;

use super::field_effects::checked_label;
use super::record_lists::RecordList;
use super::{PLACE, set_or_remove};
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::compilers::battle::CompiledBattle;
use crate::compilers::battle::common::{NONE8, name_of};
use crate::compilers::battle::field::{
   DEFAULT_PROMPT, FIELD_ACTIONS_KEY, LEAD_TRIGGER, MAX_FIELD_ACTIONS, MAX_PROMPT_CHARS, PASSIVE_INPUT,
   TARGET_KINDS, ask_script, compile_field_action_records, game_references, move_word,
};
use crate::error::Outcome;
use crate::json::{Json, format_ascii, plain, repr_text};
use crate::refuse;

const TARGET_KEY: &str = "target";
const REQUIRES_KEY: &str = "requires";

/// The script statement about field actions, and the engine's list of the words after it.
const STATEMENT: &str = "field_action";
const STATEMENT_KINDS: &str = "FieldActionOp";

/// The target of an action menus offer everywhere.
pub const MENU_TARGET: &str = TARGET_KINDS[0];

/// The target of an action menus offer on maps with a tag.
const TAG_TARGET: &str = TARGET_KINDS[3];

const ACTIONS: RecordList = RecordList {
   key: FIELD_ACTIONS_KEY,
   word: "field action",
   check: BattleProject::check_field_actions,
};

/// A field action with its defaults filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldAction {
   /// Its name.
   pub name: String,
   /// What menus show.
   pub label: String,
   /// Who can use it, as an expression; empty for everyone.
   pub requires: String,
   /// The kind of its target.
   pub target: String,
   /// Its target's name; empty for none.
   pub target_name: String,
   /// Whether it asks first.
   pub asks: bool,
   /// The question.
   pub prompt: String,
   /// The script it runs.
   pub script: String,
   /// The script that asks.
   pub ask_script: Option<String>,
}

impl FieldAction {
   fn of(record: &Json) -> Self {
      let name = name_of(record);
      let text = |key: &str, usual: &str| record.get(key).map_or(usual.to_string(), plain);
      let label = text("label", name);
      let (target, target_name) = target_of(record);
      let asks = record.get("ask").is_none_or(Json::is_true);
      Self {
         name: name.to_string(),
         requires: record.text(REQUIRES_KEY).unwrap_or_default().to_string(),
         target,
         target_name,
         asks,
         prompt: match record.text("prompt") {
            Some(prompt) => prompt.to_string(),
            None => DEFAULT_PROMPT.replace("{label}", &label),
         },
         script: text("script", ""),
         ask_script: asks.then(|| ask_script(name)),
         label,
      }
   }

   fn line(&self, index: usize) -> String {
      let target = if self.target == TAG_TARGET {
         format!("menu on maps tagged {}", self.target_name)
      } else if self.target_name.is_empty() {
         "menu (anywhere)".to_string()
      } else {
         format!("{} {}", self.target, self.target_name)
      };
      let asks = if self.asks {
         format!("asks {}", format_ascii(&self.prompt.as_str().into()).trim_end())
      } else {
         "does not ask".to_string()
      };
      let requires = if self.requires.is_empty() {
         "nothing"
      } else {
         &self.requires
      };
      format!(
         "{index}: {} ({}) requires {requires}; {target}; {asks}; runs {}",
         self.name, self.label, self.script
      )
   }
}

/// What a record is used on: the kind and the name.
fn target_of(record: &Json) -> (String, String) {
   let target = record.get(TARGET_KEY).and_then(Json::as_object);

   match target
      .filter(|target| target.len() == 1)
      .and_then(|target| target.iter().next())
   {
      Some((kind, name)) => (kind.clone(), plain(name)),
      None => (MENU_TARGET.to_string(), String::new()),
   }
}

/// A target as a record states it; nothing for an action of menus.
fn checked_target(kind: &str, name: Option<&str>) -> Outcome<Option<Json>> {
   if !TARGET_KINDS.contains(&kind) {
      refuse!(
         "target: one of {} (got {})",
         TARGET_KINDS.join(", "),
         repr_text(kind)
      );
   }

   if kind == MENU_TARGET {
      return Ok(None);
   }

   let name = name.unwrap_or_default().trim();

   if name.is_empty() {
      refuse!("a {kind} target needs a name");
   }

   Ok(Some(Json::object([(kind, name.into())])))
}

fn checked_script(script: &str) -> Outcome<&str> {
   let script = script.trim();

   if script.is_empty() {
      refuse!("a field action needs the script it runs");
   }

   Ok(script)
}

/// A record's passive as requirements read it: 0 for none, otherwise its number counted from 1.
fn passive_of(battle: &CompiledBattle, record: &Json) -> Outcome<i64> {
   let species = battle.form_view(battle.species_of(record)?, battle.form_of(record)?);
   let passives: Vec<i64> = species
      .entries("passives")
      .iter()
      .filter_map(Json::as_integer)
      .collect();
   let slots = &battle.passive_slots;
   let mask = (slots.len().max(1)).next_power_of_two() as i64 - 1;
   let slot = (record.integer("passive_selector").unwrap_or_default() & mask) as usize;
   let own = passives.get(slot).filter(|_| slot < slots.len());
   let passive = own.filter(|passive| **passive != NONE8).or_else(|| {
      let filled = passives.iter().zip(slots);
      let mut rolled =
         filled.filter(|(passive, slot)| **passive != NONE8 && slot.get("rolled").is_some_and(Json::is_true));
      rolled.next().map(|(passive, _)| passive)
   });
   Ok(passive.map_or(0, |passive| passive + 1))
}

/// Everything a requirement reads, for a record and the game's state ("flag.NAME" and "var.NAME").
fn action_values(
   battle: &CompiledBattle,
   record: &Json,
   state: &HashMap<String, i64>,
) -> Outcome<IndexMap<String, i64>> {
   let mut values = battle.when_values(record, LEAD_TRIGGER, None, &Json::Null)?;
   let known = record.entries("moves");

   for name in battle.names.entries("moves").iter().filter_map(Json::as_text) {
      let knows = known.iter().any(|own| own.as_text() == Some(name));
      values.insert(move_word(name), knows.into());
   }

   values.insert(PASSIVE_INPUT.to_string(), passive_of(battle, record)?);

   for reference in &battle.field.actions.references {
      let input = reference.input();
      let value = state.get(&input).copied().unwrap_or_default();
      values.insert(input, value);
   }

   Ok(values)
}

impl BattleProject {
   /// What the engine says about the field actions, but for who can use them.
   pub fn check_field_actions(&self) -> Outcome<()> {
      compile_field_action_records(self.merged().get(FIELD_ACTIONS_KEY), PLACE).map(drop)
   }

   /// The names of the field actions.
   pub fn field_action_names(&self) -> Vec<String> {
      ACTIONS.names(self)
   }

   /// The field actions with their defaults.
   pub fn field_actions(&self) -> Vec<FieldAction> {
      ACTIONS.records(self).iter().map(FieldAction::of).collect()
   }

   /// Why the engine refuses an expression as what a field action requires; nothing when it takes it.
   pub fn requirement_problem(&self, name: &str, text: &str) -> Option<String> {
      let mut structure = self.structure().data().clone();
      let requires = Some(text).filter(|text| !text.trim().is_empty());

      if let Some(actions) = structure.list_mut(FIELD_ACTIONS_KEY) {
         for action in actions
            .iter_mut()
            .filter(|action| action.text("name") == Some(name))
         {
            set_or_remove(action, REQUIRES_KEY, requires.map(Json::from));
         }
      }

      let replaced = HashMap::from([(self.structure().path().to_path_buf(), structure)]);

      if let Err(problem) = self.compile_with(None, &replaced, &mut Vec::new()) {
         return Some(problem.message().to_string());
      }

      let names = self.game_script_names();
      let (flags, variables) = names.state.as_ref()?;
      let references = game_references(&[], [text]);
      let missing = references.iter().find(|reference| {
         let declared = if reference.kind == "flag" {
            flags
         } else {
            variables
         };
         !declared.contains(&reference.name)
      })?;
      Some(format!(
         "a requirement reads {}, which the scripts do not declare",
         missing.input()
      ))
   }

   /// Who of a party would use each action, by its slot. `state` are the game's flags and variables.
   pub fn field_action_members(
      &self,
      party: &[Json],
      state: &HashMap<String, i64>,
   ) -> Outcome<Vec<(String, Option<usize>)>> {
      let battle = match self.compile(None) {
         Ok(battle) => battle,
         Err(problem) => refuse!("{problem}"),
      };
      let mut found = Vec::new();

      for action in &battle.field.actions.actions {
         let rule = action.integer("rule").and_then(|rule| usize::try_from(rule).ok());
         let rule = rule.and_then(|rule| battle.transform.rules.get(rule));
         let mut user = None;

         for (slot, record) in party.iter().enumerate() {
            let values = action_values(&battle, record, state)?;

            if let Some(rule) = rule
               && battle.rule_holds(rule, &values)?
            {
               user = Some(slot);
               break;
            }
         }

         found.push((name_of(action).to_string(), user));
      }

      Ok(found)
   }

   /// The members of a party as records: those without moves know what their species learns up to their level.
   pub fn party_records(&self, party: &str) -> Outcome<Vec<Json>> {
      let parties = self.list(Kind::Parties.key());
      let Some(party) = parties.iter().find(|own| own.text("name") == Some(party)) else {
         refuse!("no party {}", repr_text(party));
      };
      let species = self.list(Kind::Species.key());
      let record = |member: &Json| {
         let level = member.integer("level").unwrap_or(1);
         let moves: Vec<Json> = match member.list("moves") {
            Some(moves) => moves
               .iter()
               .filter(|own| own.as_text().is_some())
               .cloned()
               .collect(),
            None => {
               let own = species
                  .iter()
                  .find(|own| own.text("name").is_some() && own.text("name") == member.text("species"));
               let learnset = own.map_or(&[][..], |own| own.entries("learnset"));
               let known = learnset
                  .iter()
                  .filter_map(|entry| match entry.as_array()?.as_slice() {
                     [at, name] if at.as_integer()? <= level => Some(name.clone()),
                     _ => None,
                  });
               known.collect()
            }
         };
         Json::object([
            ("species", member.get("species").cloned().unwrap_or_default()),
            ("level", level.into()),
            ("moves", Json::Array(moves)),
         ])
      };
      Ok(party.entries("members").iter().map(record).collect())
   }

   /// Adds a field action that asks first and everyone can use.
   pub fn add_field_action(
      &self,
      name: &str,
      script: &str,
      target: (&str, Option<&str>),
      index: Option<i64>,
   ) -> Outcome<()> {
      let name = ACTIONS.checked_name(self, name, None)?;

      if self.field_action_names().len() >= MAX_FIELD_ACTIONS {
         refuse!("at most {MAX_FIELD_ACTIONS} field actions");
      }

      let mut record = Json::object([("name", name.into())]);

      if let Some(target) = checked_target(target.0, target.1)? {
         record.set(TARGET_KEY, target);
      }

      record.set("script", checked_script(script)?);
      ACTIONS.add(self, record, index)
   }

   /// Removes a field action.
   pub fn remove_field_action(&self, name: &str) -> Outcome<()> {
      ACTIONS.find(self, name)?;
      ACTIONS.remove(self, name)
   }

   /// Renames a field action; the game's scripts follow with
   /// [`BattleProject::follow_field_action_in_scripts`].
   pub fn rename_field_action(&self, old: &str, new: &str) -> Outcome<()> {
      let new = ACTIONS.checked_name(self, new, Some(old))?;
      ACTIONS.amend(self, old, |action| action.set("name", new))
   }

   /// Renames a field action in the game's scripts, which are saved at once. Gives the places.
   pub fn follow_field_action_in_scripts(&self, old: &str, new: &str) -> Vec<String> {
      self.follow_statement(STATEMENT, STATEMENT_KINDS, Vec::new(), old, new)
   }

   /// Moves a field action up or down.
   pub fn move_field_action(&self, name: &str, distance: isize) -> Outcome<()> {
      ACTIONS.step(self, name, distance)
   }

   /// Sets what menus show; without a text its name.
   pub fn set_field_action_label(&self, name: &str, label: &str) -> Outcome<()> {
      let label = checked_label(name, label)?;
      ACTIONS.amend(self, name, |action| {
         set_or_remove(action, "label", label.map(Json::from))
      })
   }

   /// Sets who can use a field action, or everyone.
   pub fn set_field_action_requirement(&self, name: &str, text: &str) -> Outcome<()> {
      let text = text.trim();

      if let Some(problem) = self.requirement_problem(name, text) {
         refuse!("{problem}");
      }

      let text = Some(text).filter(|text| !text.is_empty());
      ACTIONS.amend(self, name, |action| {
         set_or_remove(action, REQUIRES_KEY, text.map(Json::from))
      })
   }

   /// Sets what a field action is used on.
   pub fn set_field_action_target(&self, name: &str, kind: &str, target: Option<&str>) -> Outcome<()> {
      ACTIONS.find(self, name)?;
      let target = checked_target(kind, target)?;
      ACTIONS.amend(self, name, |action| {
         action.remove(TARGET_KEY);
         set_or_remove(action, TARGET_KEY, target);
      })
   }

   /// Sets whether a field action asks first.
   pub fn set_field_action_asks(&self, name: &str, asks: bool) -> Outcome<()> {
      ACTIONS.amend(self, name, |action| {
         set_or_remove(action, "ask", (!asks).then_some(false.into()))
      })
   }

   /// Sets the question of a field action, or the engine's.
   pub fn set_field_action_prompt(&self, name: &str, prompt: &str) -> Outcome<()> {
      let prompt = prompt.trim();

      if prompt.chars().count() > MAX_PROMPT_CHARS {
         refuse!("a prompt is at most {MAX_PROMPT_CHARS} letters");
      }

      let prompt = Some(prompt).filter(|prompt| !prompt.is_empty());
      ACTIONS.amend(self, name, |action| {
         set_or_remove(action, "prompt", prompt.map(Json::from))
      })
   }

   /// Sets the script a field action runs.
   pub fn set_field_action_script(&self, name: &str, script: &str) -> Outcome<()> {
      let script = checked_script(script)?;
      ACTIONS.amend(self, name, |action| action.set("script", script))
   }

   /// The field actions in lines.
   pub fn field_action_lines(&self) -> Vec<String> {
      let actions = self.field_actions();
      actions
         .iter()
         .enumerate()
         .map(|(index, action)| action.line(index))
         .collect()
   }
}
