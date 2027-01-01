//! What the battle and the world add to a bank: effects, field actions, flight points, eggs and contacts.

use std::array;

use super::{Compiler, names_or};
use crate::compilers::manifests::asset_key;
use crate::compilers::script::bank::{
   Bank, BankCalls, BankFieldAction, BankFieldEffect, BankFlightPoint, BankReference, BankStepEffect,
};
use crate::compilers::script::battle_data::{
   BattleData, CALL_EVENTS, FieldAction, TARGETS, state_references,
};
use crate::compilers::script::declarations::number_of;
use crate::compilers::script::implicit::{self, ESCAPE};
use crate::json::repr_text;

/// The number of a script that is none.
const NO_SCRIPT: i64 = 0xFFFF;

impl Compiler<'_> {
   /// Adds the records of the battle and the world, in the order their problems are reported.
   pub(super) fn add_records(&mut self, bank: &mut Bank) {
      let nothing = BattleData::default();
      let battle = self.inputs.battle.as_ref().unwrap_or(&nothing);

      bank.field_effects = self.field_effects(battle);
      bank.field_actions = battle
         .field_actions
         .iter()
         .map(|action| self.field_action(action))
         .collect();
      bank.references = self.references(battle);
      bank.flight_points = self.flight_points();
      bank.action_member = self.variable_or_nothing(implicit::ACTION_MEMBER);
      bank.escape = ESCAPE.map(|name| self.variable_or_nothing(name));
      bank.darkness = self.variable_or_nothing(implicit::DARKNESS);
      bank.step_effects = self.step_effects(battle);
      bank.step_state = (
         self.variable_or_nothing(implicit::STEP_MEMBER),
         self.variable_or_nothing(implicit::STEP_OUTCOME),
      );

      if battle.eggs.has_eggs {
         let script = battle.eggs.hatch_script.as_ref();
         let script = self.script_or_none(script, |name| {
            format!("eggs: the hatch script {name} is not declared")
         });
         bank.hatch = Some((script, self.variable_or_nothing(implicit::EGG_MEMBER)));
      }

      if !battle.calls.lists.is_empty() {
         let scripts = array::from_fn(|event| {
            self.script_or_none(battle.calls.scripts[event].as_ref(), |name| {
               format!("calls: the {} script {name} is not declared", CALL_EVENTS[event])
            })
         });
         bank.calls = Some(BankCalls {
            scripts,
            method: self.variable_or_nothing(implicit::CALL_METHOD),
            contact: self.variable_or_nothing(implicit::CALL_CONTACT),
         });
      }
   }

   /// A variable's number, or the number for none.
   fn variable_or_nothing(&self, name: &str) -> i64 {
      number_of(&self.declarations.variables, name).unwrap_or(self.constant("kNoVar"))
   }

   fn script_or_none(&mut self, name: Option<&String>, message: impl FnOnce(&str) -> String) -> i64 {
      let Some(name) = name else {
         return NO_SCRIPT;
      };

      number_of(&self.declarations.scripts, name).unwrap_or_else(|| {
         self.manifest_error(message(&repr_text(name)));
         NO_SCRIPT
      })
   }

   fn field_effects(&mut self, battle: &BattleData) -> Vec<BankFieldEffect> {
      let file = self.inputs.battle_file("field_effects");
      let mut found = Vec::new();

      for effect in &battle.field_effects {
         let label = self.label(&effect.label, &format!("{file}: {}", effect.name));
         let end = implicit::effect_end_script(&effect.name);
         let variable = implicit::effect_variable(&effect.name);
         found.push(BankFieldEffect {
            label,
            variable: number_of(&self.declarations.variables, &variable).unwrap_or(0),
            script: number_of(&self.declarations.scripts, &end).unwrap_or(self.constant("kNoVar")),
            unit: effect.unit,
            stack: effect.stack,
            persists: effect.persists,
         });
      }

      found
   }

   fn step_effects(&mut self, battle: &BattleData) -> Vec<BankStepEffect> {
      let file = self.inputs.battle_file("step_effects");
      let mut found = Vec::new();

      for effect in &battle.step_effects {
         let at = format!("{file}: {}", effect.name);
         let label = self.label(&effect.label, &at);
         let script = self.script_or_none(effect.script.as_ref(), |name| {
            format!("{at}: its script {name} is not declared")
         });
         let variable = implicit::step_variable(&effect.name);
         found.push(BankStepEffect {
            label,
            variable: number_of(&self.declarations.variables, &variable).unwrap_or(0),
            every: effect.every,
            script,
            damage: effect.damage,
            messages: effect.messages.to_vec(),
            name: effect.name.clone(),
         });
      }

      found
   }

   fn field_action(&mut self, action: &FieldAction) -> BankFieldAction {
      let at = format!("{}: {}", self.inputs.action_file, action.name);
      let label = self.label(&action.label, &at);
      let target_index = self.action_target(action, &at);

      if !self.declarations.scripts.contains_key(&action.script) {
         let script = repr_text(&action.script);
         self.manifest_error(format!("{at}: its script {script} is not declared"));
      }

      let question = implicit::question_script(&action.name);
      let script = if action.asks { &question } else { &action.script };
      BankFieldAction {
         label,
         script: number_of(&self.declarations.scripts, script).unwrap_or(NO_SCRIPT),
         target: action.target,
         target_index,
         asks: action.asks,
         name: action.name.clone(),
      }
   }

   /// The number of what a field action is used on. Kinds of objects count from 1.
   fn action_target(&mut self, action: &FieldAction, at: &str) -> usize {
      let world = self.around.world.as_ref();
      let kind = TARGETS[action.target];
      let (list, first, names) = match kind {
         "behavior" => ("behaviors", 0, world.map(|world| &world.behaviors)),
         "object" => ("object_kinds", 1, world.map(|world| &world.object_kinds)),
         "tag" => ("map_tags", 0, world.map(|world| &world.map_tags)),
         _ => return 0,
      };
      let target = repr_text(&action.target_name);
      let Some(names) = names else {
         self.manifest_error(format!(
            "{at}: its target {kind} {target} needs the manifest's world"
         ));
         return 0;
      };

      match names.iter().position(|name| *name == action.target_name) {
         Some(index) => index + first,
         None => {
            let known = names_or(names, "none");
            self.manifest_error(format!(
               "{at}: its target {kind} {target} is not one of the world's {list} ({known})"
            ));
            0
         }
      }
   }

   fn references(&mut self, battle: &BattleData) -> Vec<BankReference> {
      let requirements = battle
         .field_actions
         .iter()
         .filter_map(|action| action.requires.as_deref());
      let of_actions = state_references(requirements);
      let mut found = Vec::new();

      for (is_flag, name) in battle.references() {
         let id = if is_flag {
            self.flag_ids.get(&name).copied()
         } else {
            number_of(&self.declarations.variables, &name)
         };

         if id.is_none() {
            let kind = if is_flag { "flag" } else { "var" };
            let file = if of_actions.contains(&(is_flag, name.clone())) {
               self.inputs.action_file.clone()
            } else {
               self.inputs.battle_file("combine_methods")
            };
            self.manifest_error(format!(
               "{file}: a requirement reads {kind}.{name}, which the scripts do not declare"
            ));
         }

         found.push(BankReference {
            id: id.unwrap_or(0),
            is_flag,
            name,
         });
      }

      found
   }

   fn flight_points(&mut self) -> Vec<BankFlightPoint> {
      let around = self.around;
      let mut found = Vec::new();

      for point in around.world.iter().flat_map(|world| &world.flight_points) {
         let at = format!("{}: flight point {}", self.inputs.action_file, point.name);
         let label = self.label(&point.label, &at);
         let flag = self.flag_ids.get(&implicit::flight_flag(&point.name)).copied();
         found.push(BankFlightPoint {
            label,
            map: asset_key("map", &point.map, "flight point").unwrap_or(0),
            cell: (point.x, point.y),
            flag: flag.unwrap_or(0),
            facing: point.facing,
            name: point.name.clone(),
         });
      }

      found
   }
}
