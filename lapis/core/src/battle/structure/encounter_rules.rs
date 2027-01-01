//! Who leads when the walker meets a creature, and the logic that runs then.

use crate::battle::effect_owners::owner_reference;
use crate::battle::kinds::Kind;
use crate::battle::pipelines::{is_engine_default, pipeline_names};
use crate::battle::project::BattleProject;
use crate::compilers::battle::field::{HOOK_WHEN_KEY, LEAD_KEY, LEAD_TRIGGER, NO_RULE};
use crate::compilers::battle::logic::GLOBAL_KIND;
use crate::compilers::effects::hooks::ENCOUNTER_HOOKS;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// The lead's key of who leads.
const WHEN_KEY: &str = "when";

/// The pipelines of an encounter.
const PIPELINES: [&str; 2] = ["encounter_rate", "encounter_level"];

/// Who leads when no rule says so.
const USUAL_LEAD: &str = "the first party member that can battle (hit points above 0)";

/// Whose passive and item run the hooks when no rule says so.
const USUAL_HOOK_LEAD: &str = "the lead";

/// Which of the two rules about the party.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeadRule {
   /// Who leads.
   Lead,
   /// Whose passive and held item run the encounter hooks.
   Hooks,
}

impl LeadRule {
   fn key(self) -> &'static str {
      match self {
         Self::Lead => WHEN_KEY,
         Self::Hooks => HOOK_WHEN_KEY,
      }
   }
}

/// Logic that runs when the walker meets a creature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncounterHandler {
   /// The kind of its owner.
   pub kind: String,
   /// The owner.
   pub name: String,
   /// The source it is in.
   pub file: String,
   /// When it runs.
   pub hook: &'static str,
}

impl BattleProject {
   /// A rule about the party, if the structure states it.
   pub fn lead_rule(&self, rule: LeadRule) -> Option<String> {
      let lead = self.value(LEAD_KEY)?;
      lead.text(rule.key()).map(str::to_string)
   }

   /// Whom a rule about the party chooses, in words.
   pub fn lead_text(&self, rule: LeadRule) -> String {
      match (self.lead_rule(rule), rule) {
         (Some(when), _) => format!("the first party member for which `{when}` holds"),
         (None, LeadRule::Lead) => USUAL_LEAD.to_string(),
         (None, LeadRule::Hooks) => USUAL_HOOK_LEAD.to_string(),
      }
   }

   /// Makes a change of the lead; refused when the battle compiled before, or when the lead is what does not.
   fn change_lead(&self, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      let was_fine = self.error_now().is_none();
      self.amend(LEAD_KEY, change);
      let is_own = |problem: &String| was_fine || problem.contains(&format!(": {LEAD_KEY}"));

      match self.error_now().filter(is_own) {
         Some(problem) => refuse!("{problem}"),
         None => Ok(()),
      }
   }

   /// States a rule about the party; without an expression it is dropped.
   pub fn set_lead_rule(&self, rule: LeadRule, when: &str) -> Outcome<()> {
      let when = when.trim();

      if when.is_empty() {
         return self.clear_lead_rule(rule);
      }

      self.change_lead(|data| data.object_or_new(LEAD_KEY).set(rule.key(), when))
   }

   /// Drops a rule about the party.
   pub fn clear_lead_rule(&self, rule: LeadRule) -> Outcome<()> {
      self.change_lead(|data| {
         let lead = data.get_mut(LEAD_KEY).and_then(Json::as_object_mut);
         let is_empty = lead.is_none_or(|lead| {
            lead.shift_remove(rule.key());
            lead.is_empty()
         });

         if is_empty {
            data.remove(LEAD_KEY);
         }
      })
   }

   /// The logic that runs when the walker meets a creature, in the order it does: the game's rules, then the others.
   pub fn encounter_handlers(&self) -> Outcome<Vec<EncounterHandler>> {
      let mut found = Vec::new();

      for row in self.logic_owners(None)? {
         let tree = self.owner_tree(&owner_reference(&row.kind, &row.name))?;

         for handler in tree.entries("handlers") {
            let hook = ENCOUNTER_HOOKS
               .into_iter()
               .find(|hook| handler.text("on") == Some(hook));

            if let Some(hook) = hook {
               found.push(EncounterHandler {
                  kind: row.kind.clone(),
                  name: row.name.clone(),
                  file: row.file.clone(),
                  hook,
               });
            }
         }
      }

      found.sort_by_key(|handler| handler.kind != GLOBAL_KIND);
      Ok(found)
   }

   /// The pipelines of an encounter, and whether the ruleset states them.
   pub fn encounter_pipelines(&self) -> Vec<(&'static str, bool)> {
      let known: Vec<&str> = pipeline_names().collect();
      let ruleset = self.ruleset().data();
      let names = PIPELINES.into_iter().filter(|name| known.contains(name));
      names
         .map(|name| (name, !is_engine_default(&ruleset, name)))
         .collect()
   }

   /// Adds a rule of the game with an empty handler of an encounter. Gives the source it is in.
   pub fn add_global_rule(&self, name: &str, label: &str) -> Outcome<String> {
      let name = name.trim();

      if name.is_empty() {
         refuse!("a global rule needs a name");
      }

      if self.has_logic(GLOBAL_KIND, name)? {
         refuse!("there is already a global rule {}", repr_text(name));
      }

      let file = self.add_owner(GLOBAL_KIND, name, None, label)?;
      let reference = owner_reference(GLOBAL_KIND, name);
      let mut tree = self.owner_tree(&reference)?;
      tree.list_or_new("handlers").push(Json::object([
         ("on", ENCOUNTER_HOOKS[0].into()),
         ("body", Json::Array(Vec::new())),
      ]));
      self.set_owner_tree(&reference, &tree, label)?;
      Ok(file)
   }

   /// The rules of encounters in lines.
   pub fn encounter_lines(&self) -> Outcome<Vec<String>> {
      let mut lines = vec![
         format!("lead: {}", self.lead_text(LeadRule::Lead)),
         format!("hooks' member: {}", self.lead_text(LeadRule::Hooks)),
      ];
      let pipelines = self.encounter_pipelines().into_iter();
      lines.extend(pipelines.map(|(name, is_stated)| {
         let source = if is_stated {
            "the ruleset"
         } else {
            "the engine default"
         };
         format!("pipeline {name}: {source}")
      }));
      let handlers = self.encounter_handlers()?.into_iter();
      lines.extend(handlers.map(|own| format!("on {}: {} {} ({})", own.hook, own.kind, own.name, own.file)));
      Ok(lines)
   }

   /// The names of the parties.
   pub fn party_names(&self) -> Vec<String> {
      self.names(Kind::Parties)
   }

   /// Which member of a party a rule chooses; its members are at full hit points.
   pub fn lead_of_party(&self, party: &str, rule: LeadRule) -> Outcome<Option<usize>> {
      let battle = match self.compile(None) {
         Ok(battle) => battle,
         Err(problem) => refuse!("{problem}"),
      };
      let party = self.party_records(party)?;
      let field = &battle.field;
      let number = if rule == LeadRule::Hooks && field.hook_lead_rule != NO_RULE {
         field.hook_lead_rule
      } else {
         field.lead_rule
      };
      let stated = usize::try_from(number).ok().filter(|_| number != NO_RULE);
      let Some(stated) = stated.and_then(|number| battle.transform.rules.get(number)) else {
         return Ok((!party.is_empty()).then_some(0));
      };

      for (slot, record) in party.iter().enumerate() {
         let values = battle.when_values(record, LEAD_TRIGGER, None, &Json::Null)?;

         if battle.rule_holds(stated, &values)? {
            return Ok(Some(slot));
         }
      }

      Ok(None)
   }
}
