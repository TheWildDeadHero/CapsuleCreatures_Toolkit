//! The code of the statements that act on the battle.

use super::compiler::{Compiler, PROGRAM_ASKS, PROGRAM_YIELDS};
use super::formatter::has_flag;
use super::hooks::{COMBINE_HOOK, ENCOUNTER_HOOKS};
use super::opcodes::Op;
use super::primitives::{
   ASK_KINDS, Argument, ENCOUNTER_ARGUMENTS, ENCOUNTER_KINDS, FIELD_EFFECT_MAX_AMOUNT, INHERIT_KINDS,
   MAX_ACTION_ARGS, MAX_ID8, MAX_INHERIT_PICK, MODIFY_MODES, NO_TEXT, RECRUIT_RATE_RANGE, SWITCH_MODES,
   primitive,
};
use super::statements::word_index;
use super::values::{BYTE_MASK, SUBJECT_NONE, part};
use crate::compilers::ruleset::Range;
use crate::json::{Json, repr_text};

/// The battler that switches in is picked by the host.
const HOST_PICKS: i64 = -1;

/// The flags of statements, by statement and word. A statement of `*` stands for all others.
const FLAG_BITS: [(&str, &str, i64); 10] = [
   ("stage", "quiet", 0x80),
   ("stage", "silent", STAGE_SILENT),
   ("inflict", "quiet", 1),
   ("cure", "quiet", 1),
   ("*", "typed", 1),
   ("*", "quiet", 2),
   ("*", "no_faint_check", 4),
   ("*", "add_layer", 1),
   ("*", "free", 1),
   ("*", "every_slot", 1),
];

/// The bit of a stage change without a message.
const STAGE_SILENT: i64 = 0x40;

/// Highest number of a stage a change can name.
const MAX_STAGE_ID: i64 = STAGE_SILENT - 1;

/// The flag of a resource filled to its most.
const RESOURCE_FULL: i64 = 2;

/// Operands an encounter instruction takes from the stack.
const ENCOUNTER_OPERANDS: usize = 3;

/// Operands an inherit instruction takes from the stack.
const INHERIT_OPERANDS: usize = 2;

/// The side bit of a subject.
const SIDE: i64 = super::assembler::SUBJECT_SIDE;

/// The flags of a statement's words.
fn flags_of(word: &str, node: &Json) -> i64 {
   let words = primitive(word)
      .unwrap_or_default()
      .iter()
      .filter_map(|(_, argument)| match argument {
         Argument::Flags(words) => Some(*words),
         _ => None,
      })
      .flatten();
   words.filter(|flag| has_flag(node, flag)).fold(0, |flags, flag| {
      let find = |statement: &str| {
         FLAG_BITS
            .iter()
            .find(|(own, name, _)| *own == statement && name == flag)
      };
      flags | find(word).or_else(|| find("*")).map_or(0, |(.., bit)| *bit)
   })
}

impl<'a> Compiler<'a> {
   /// Adds the code of a statement that acts on the battle. True when nothing behind it runs.
   pub(super) fn primitive(&mut self, node: &'a Json) -> bool {
      let word = node.text("stmt").unwrap_or_default();
      let hook = self.context.hook;
      let is_battle_item = self.context.owner_kind == "item" && hook == "use_battle";

      if self.context.is_pure && !matches!(word, "modify" | "block") {
         self.pure_hook_error(node, word);
         return false;
      }

      match word {
         "absorb" if hook != "before_damage" => {
            let message = "absorb only in a before_damage handler (a decoy taking the hit)";
            self.error("absorb-context", node, message);
         }
         "recruit" if !is_battle_item => {
            let message = "recruit only in an item's use_battle handler (the battle's Item action)";
            self.error("recruit-context", node, message);
         }
         "keep_item" if !is_battle_item => {
            let message = "keep_item only in an item's use_battle handler (the battle's Item action)";
            self.error("keep-context", node, message);
         }
         "set_target" if self.context.owner_kind != "move" || hook != "target" => {
            self.error("target-context", node, "set_target only in a move's target phase");
         }
         _ => {}
      }

      if let Some(kind) = word_index(&ENCOUNTER_KINDS, word) {
         self.encounter(node, word, kind);
         return false;
      }

      if let Some(kind) = word_index(&INHERIT_KINDS, word) {
         self.inherit(node, word, kind);
         return false;
      }

      match word {
         "damage" => {
            self.damage(node);
            false
         }
         "modify" => {
            self.modify(node);
            false
         }
         "immune" | "block" => {
            self.verdict(node, word);
            true
         }
         "switch" => {
            self.switch(node);
            false
         }
         _ => {
            self.plain(node, word);
            false
         }
      }
   }

   /// A move's hit.
   fn damage(&mut self, node: &Json) {
      let is_hit = self.context.owner_kind == "move" && matches!(self.context.hook, "hit" | "land");

      if !is_hit || !self.is_handler() {
         self.error(
            "damage-context",
            node,
            "damage only in a move's hit or land phase",
         );
      }

      self.assembler.emit(Op::Damage, &[]);
      self.assembler.emit(Op::Drop, &[]);

      if self.context.repeats > 0 {
         self.assembler.emit(Op::Yield, &[]);
         self.flags |= PROGRAM_YIELDS;
      }
   }

   /// The hook's name in a message about its value or verdicts.
   fn hook_shown(&self) -> &'a str {
      if self.context.hook.is_empty() {
         "a sub"
      } else {
         self.context.hook
      }
   }

   /// A change of the hook's value.
   fn modify(&mut self, node: &Json) {
      let has_value = self.context.spec.is_some_and(|spec| spec.value.is_some());

      if self.is_handler() && !has_value {
         let message = format!(
            "modify needs a hook with a value ({} has none)",
            self.hook_shown()
         );
         self.error("no-value", node, message);
      }

      let mode = node.text("mode").unwrap_or_default();
      let Some(number) = word_index(&MODIFY_MODES, mode) else {
         let message = format!("unknown modify mode {}", repr_text(mode));
         self.error("unknown-id", node, message);
         return;
      };

      if mode == "by" {
         self.factor(part(node, "value"));
      } else {
         self.value(part(node, "value"), None);
      }

      self.assembler.emit(Op::Modify, &[number]);
   }

   /// A verdict: the move does not affect, or something is refused.
   fn verdict(&mut self, node: &Json, word: &str) {
      let is_known = self.context.spec.is_some_and(|spec| spec.results.contains(&word));

      if self.is_handler() && !is_known {
         let message = format!("{word} is not a verdict of {}", self.hook_shown());
         self.error("no-result", node, message);
      }

      if word == "immune" {
         match node.get("heal") {
            Some(heal) => self.factor(heal),
            None => self.assembler.push(0),
         }

         self.assembler.emit(Op::Immune, &[]);
         return;
      }

      let text = match node.text("text") {
         Some(name) => self.text_id(name, node),
         None => NO_TEXT,
      };
      self.assembler.emit(Op::Block, &[text]);
   }

   /// A battler switches out for another one.
   fn switch(&mut self, node: &Json) {
      let subject = self.subject(node.text("who").unwrap_or_default(), node);
      let mode = node.text("mode").unwrap_or_default();
      let Some(number) = word_index(&SWITCH_MODES, mode) else {
         let message = format!("unknown switch mode {}", repr_text(mode));
         self.error("unknown-id", node, message);
         return;
      };

      if mode == "random" {
         self.assembler.push(HOST_PICKS);
      } else {
         if !self.context.may_yield {
            self.yield_error(node, &format!("switch ... {mode} (it asks)"));
         }

         let request = word_index(&ASK_KINDS, "switch_target").unwrap_or_default();
         self.assembler.emit(Op::Ask, &[request, subject]);
         self.flags |= PROGRAM_ASKS | PROGRAM_YIELDS;
      }

      self.assembler.emit(Op::Switch, &[subject, number]);
   }

   /// The single value of an expression that has only one and is outside a range.
   fn fixed_outside(&mut self, node: &Json, allowed: Range) -> Option<i64> {
      self
         .range_of(node)
         .filter(|range| range.0 == range.1 && !(allowed.0..=allowed.1).contains(&range.0))
         .map(|range| range.0)
   }

   /// Adds the values a plain statement takes from the stack.
   fn plain_values(&mut self, node: &Json, word: &str) {
      match word {
         "damage_hp" | "heal" | "train" | "credit" | "reward" => {
            self.value(part(node, "amount"), None);
         }
         "self_hit" => {
            self.value(part(node, "power"), None);
         }
         "stage" => {
            self.value(part(node, "delta"), None);
         }
         "vol_on" | "side_on" | "field_on" | "weather" => {
            if let Some(turns) = node.get("turns") {
               self.value(turns, None);
               return;
            }

            let (list, key) = match word {
               "vol_on" => ("volatiles", "volatile"),
               "side_on" => ("side_conditions", "condition"),
               "field_on" => ("field_conditions", "condition"),
               _ => ("weathers", "weather"),
            };
            let turns = self
               .catalog
               .default_turns(list, node.text(key).unwrap_or_default());
            self.assembler.push(turns);
         }
         "use_move" | "teach" => {
            self.value(part(node, "move"), Some("move"));
         }
         "set_item" => {
            self.value(part(node, "item"), Some("item"));
         }
         "set_passive" => {
            self.value(part(node, "passive"), Some("passive"));
         }
         "set_types" => {
            let types = node.entries("types");

            if types.is_empty() || types.len() > MAX_ACTION_ARGS as usize {
               let message = format!("set_types takes 1-{MAX_ACTION_ARGS} types");
               self.error("too-many-types", node, message);
            }

            for kind in types.iter().take(MAX_ACTION_ARGS as usize) {
               self.value(kind, Some("type"));
            }
         }
         "set_target" => {
            self.value(part(node, "who"), Some("battler"));
         }
         "restore" | "raise" => match node.get("amount") {
            Some(amount) => {
               self.value(amount, None);
            }
            None => self.assembler.push(0),
         },
         "recruit" => {
            self.value(part(node, "bonus"), None);

            if let Some(rate) = node.get("rate") {
               if let Some(value) = self.fixed_outside(rate, RECRUIT_RATE_RANGE) {
                  let (low, high) = RECRUIT_RATE_RANGE;
                  let message = format!(
                     "recruit's rate is {low} to {high} (recruit_odds' rate_bonus input), got {value}"
                  );
                  self.error("rate-range", placed(rate, node), message);
               }

               self.value(rate, None);
            }
         }
         "field_effect" => {
            let amount = part(node, "amount");

            if let Some(value) = self.fixed_outside(amount, (1, FIELD_EFFECT_MAX_AMOUNT)) {
               let message =
                  format!("field_effect start: the amount is {value}; it is 1 to {FIELD_EFFECT_MAX_AMOUNT}");
               self.error("field-effect-amount", placed(amount, node), message);
            }

            self.value(amount, None);
         }
         "delay" => {
            self.value(part(node, "amount"), None);
            self.value(part(node, "turns"), None);
         }
         "delay_hit" => {
            self.value(part(node, "turns"), None);
         }
         _ => {}
      }
   }

   /// A message with a place, a subject or a value.
   fn say_at(&mut self, node: &Json) {
      match node.get("value") {
         Some(value) => {
            self.value(value, None);
         }
         None => self.assembler.push(0),
      }

      let about = match node.text("about") {
         Some(name) => self.subject(name, node),
         None => SUBJECT_NONE,
      };
      let message = self.name_of(node, "msg", "messages", "message");
      let at = match node.text("at") {
         Some(name) => self.subject(name, node),
         None => 0,
      };
      self.assembler.emit(Op::SayAt, &[message, at, about]);
   }

   /// The number of the name a statement has under a key.
   fn name_of(&mut self, node: &Json, key: &str, list: &str, what: &str) -> i64 {
      let name = node.text(key).unwrap_or_default();
      self.lookup(list, name, node, what, MAX_ID8)
   }

   /// A statement that puts values on the stack and has one instruction.
   fn plain(&mut self, node: &Json, word: &str) {
      if word == "say" && ["at", "about", "value"].iter().any(|key| node.has(key)) {
         self.say_at(node);
         return;
      }

      self.plain_values(node, word);
      let flags = flags_of(word, node);
      let subject = match (node.text("who"), node.text("side")) {
         (Some(who), _) if word != "set_target" => self.subject(who, node),
         (_, Some(side)) => self.subject(side, node) | SIDE,
         _ => 0,
      };
      let (op, operands) = match word {
         "damage_hp" => (Op::DamageHp, vec![subject, flags]),
         "self_hit" => (Op::SelfHit, vec![0]),
         "heal" => (Op::Heal, vec![subject]),
         "inflict" => {
            let status = self.name_of(node, "status", "statuses", "status");
            (Op::Inflict, vec![subject, status, flags])
         }
         "cure" => (Op::Cure, vec![subject, flags]),
         "stage" => {
            let name = node.text("stage").unwrap_or_default();
            let stage = self.lookup("stages", name, node, "stage", MAX_STAGE_ID);
            (Op::Stage, vec![subject, stage | flags])
         }
         "vol_on" | "vol_off" => {
            let op = if word == "vol_on" { Op::VolOn } else { Op::VolOff };
            let volatile = self.name_of(node, "volatile", "volatiles", "volatile");
            (op, vec![subject, volatile])
         }
         "side_on" | "side_off" => {
            let condition = self.name_of(node, "condition", "side_conditions", "side condition");

            if word == "side_on" {
               (Op::SideOn, vec![subject, condition, flags])
            } else {
               (Op::SideOff, vec![subject, condition])
            }
         }
         "field_on" | "field_off" => {
            let op = if word == "field_on" {
               Op::FieldOn
            } else {
               Op::FieldOff
            };
            let condition = self.name_of(node, "condition", "field_conditions", "field condition");
            (op, vec![condition])
         }
         "weather" => (
            Op::Weather,
            vec![self.name_of(node, "weather", "weathers", "weather")],
         ),
         "lock" => (Op::Lock, vec![subject, flags]),
         "unlock" => (Op::Unlock, vec![subject]),
         "use_move" if node.has("unless") => {
            let flag = self.name_of(node, "unless", "move_flags", "move flag");
            (Op::CallMove, vec![subject, flag])
         }
         "use_move" => (Op::UseMove, vec![subject]),
         "set_target" => (Op::SetTarget, vec![]),
         "credit" => (Op::Credit, vec![]),
         "consume_item" => (Op::ConsumeItem, vec![subject]),
         "set_item" => (Op::SetItem, vec![subject]),
         "set_passive" => (Op::SetPassive, vec![subject]),
         "set_types" => {
            let count = (node.entries("types").len() as i64).min(MAX_ACTION_ARGS);
            (Op::SetTypes, vec![subject, count])
         }
         "text" => {
            let text = self.text_id(node.text("text").unwrap_or_default(), node);
            (Op::Text, vec![text])
         }
         "say" => (Op::Say, vec![self.name_of(node, "msg", "messages", "message")]),
         "announce" => (Op::Announce, vec![]),
         "cue" => (Op::Cue, vec![self.name_of(node, "cue", "cues", "cue")]),
         "restore" | "raise" => {
            let op = if word == "restore" { Op::Restore } else { Op::Raise };
            let resource = self.name_of(node, "resource", "resources", "resource");
            let full = if node.has("amount") { 0 } else { RESOURCE_FULL };
            (op, vec![subject, resource, flags | full])
         }
         "reset_stages" => (Op::ResetStages, vec![subject]),
         "delay" => (Op::Delay, vec![subject]),
         "reward" => (Op::Reward, vec![]),
         "end_battle" => (Op::EndBattle, vec![]),
         "teach" => (Op::Teach, vec![subject]),
         "delay_hit" => {
            let hit = self.name_of(node, "hit", "delayed_hits", "delayed hit");
            (Op::DelayHit, vec![subject, hit])
         }
         "absorb" => (Op::Absorb, vec![]),
         "recruit" if node.has("rate") => (Op::RecruitRate, vec![subject]),
         "recruit" => (Op::Recruit, vec![subject]),
         "keep_item" => (Op::KeepItem, vec![]),
         "form" => (
            Op::Form,
            vec![subject, self.name_of(node, "form", "forms", "form")],
         ),
         "transform" => (Op::Transform, vec![subject]),
         "train" => (
            Op::Train,
            vec![subject, self.name_of(node, "stat", "stats", "stat")],
         ),
         _ => (
            Op::FieldEffect,
            vec![self.name_of(node, "effect", "field_effects", "field effect")],
         ),
      };
      self.assembler.emit(op, &operands);

      if op.info().pushes > 0 {
         self.assembler.emit(Op::Drop, &[]);
      }
   }

   /// Notes a value that can leave the range an instruction takes.
   fn check_operand(&mut self, node: &Json, word: &str, key: &str, allowed: Range) {
      let value = part(node, key);
      let Some((low, high)) = self.range_of(value) else {
         return;
      };

      if low < allowed.0 || high > allowed.1 {
         let message = format!(
            "{word}'s {key} can reach {low}..{high}; it takes {}..{}",
            allowed.0, allowed.1
         );
         self.error("encounter-arg", placed(value, node), message);
      }
   }

   /// A combination's result gets a role from an input.
   fn inherit(&mut self, node: &Json, word: &str, kind: i64) {
      if self.context.hook != COMBINE_HOOK {
         self.combine_error(node, word);
      }

      let role = node.text("role").unwrap_or_default();
      let shown = repr_text(role);
      let mut number = 0;

      match self.catalog.roles.get(role) {
         None => self.error("unknown-id", node, format!("unknown role {shown}")),
         Some(_) if self.catalog.unstored_roles.contains(role) => {
            let message =
               format!("{word}: role {shown} cannot be inherited (it is not stored: computed on read)");
            self.error("inherit-role", node, message);
         }
         Some(id) => number = id & BYTE_MASK,
      }

      let mut subject = SUBJECT_NONE;

      if matches!(word, "inherit" | "inherit_odds") {
         match node.text("from") {
            Some(from) => subject = self.subject(from, node),
            None => self.argument_error(node, word, "needs `from input.N` (or input.ROLE)"),
         }
      }

      let operands: &[&str] = match word {
         "inherit_pick" => &["count"],
         "inherit_odds" => &["n", "d"],
         "inherit_add" => &["amount"],
         _ => &[],
      };

      if word == "inherit_pick" {
         self.check_operand(node, word, "count", (0, MAX_INHERIT_PICK));
      }

      for key in operands {
         self.value(part(node, key), None);
      }

      for _ in operands.len()..INHERIT_OPERANDS {
         self.assembler.push(0);
      }

      self.assembler.emit(Op::Inherit, &[subject, number, kind]);
      self.assembler.emit(Op::Drop, &[]);
   }

   /// A change of an encounter roll.
   fn encounter(&mut self, node: &Json, word: &str, kind: i64) {
      let hook = self.context.hook;

      if !ENCOUNTER_HOOKS.contains(&hook) {
         let message = format!(
            "{word} only in an encounter or encounter_made handler (an encounter roll out of battle)"
         );
         self.error("encounter-context", node, message);
      } else if word == "encounter_reroll" && hook != "encounter_made" {
         let message = "encounter_reroll only in an encounter_made handler (after the pick)";
         self.error("reroll-context", node, message);
      }

      let operands = ENCOUNTER_ARGUMENTS
         .iter()
         .find(|(own, _)| *own == word)
         .map_or(&[][..], |(_, operands)| *operands);

      for (key, allowed) in operands {
         self.check_operand(node, word, key, *allowed);
         self.value(part(node, key), None);
      }

      for _ in operands.len()..ENCOUNTER_OPERANDS {
         self.assembler.push(0);
      }

      let extra = match word {
         "encounter_type" => self.name_of(node, "type", "types", "type"),
         "encounter_field" => self.name_of(node, "field", "species_fields", "species field"),
         _ => 0,
      };
      self.assembler.emit(Op::Encounter, &[kind, extra]);
   }
}

/// The node a message about a value points at: a plain number has no place of its own.
fn placed<'n>(value: &'n Json, statement: &'n Json) -> &'n Json {
   if value.as_object().is_some() {
      value
   } else {
      statement
   }
}
