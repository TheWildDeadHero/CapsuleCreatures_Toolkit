//! What the effect logic of an item's use does in the ways pages offer: recruit the target, or start a field effect.

use super::effect_owners::{owner_reference, parse_statement};
use super::items::{ITEM_OWNER, NEW_USE_BODY, TARGET_KEY, USE_HOOKS, USE_KEY, hooks_needed};
use super::kinds::Kind;
use super::project::BattleProject;
use crate::compilers::battle::common::U8_MAX;
use crate::compilers::battle::field::{FIELD_EFFECTS_KEY, MAX_AMOUNT};
use crate::compilers::battle::inventory::ITEM_USES;
use crate::compilers::battle::recruit::RECRUIT_KEY;
use crate::compilers::effects::format_expression;
use crate::compilers::effects::primitives::RECRUIT_RATE_RANGE;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// The steps or minutes a new field effect of an item runs.
pub const NEW_FIELD_AMOUNT: i64 = 100;

/// The highest bonus of an item that recruits.
pub const MAX_BONUS: i64 = U8_MAX;

/// The statement that recruits a creature.
const RECRUIT: &str = "recruit";

/// The one an item recruits.
const RECRUIT_WHO: &str = "holder";

/// The word before what a recruit adds to the rate.
const RATE_WORD: &str = " rate ";

/// The words of a recruit statement: the statement, who, and the bonus with the rate.
const RECRUIT_WORDS: usize = 3;

/// The target of an item that recruits.
const BATTLER_TARGET: &str = "battler";

/// The statement about field effects, and the mode of it that starts one.
const FIELD_EFFECT: &str = "field_effect";
const START: &str = "start";

fn is_recruit(statement: &Json) -> bool {
   statement.text("stmt") == Some(RECRUIT)
}

fn is_start(statement: &Json) -> bool {
   statement.text("stmt") == Some(FIELD_EFFECT) && statement.text("mode") == Some(START)
}

/// The words of a line, the last with everything after it.
fn words_of(line: &str) -> Vec<&str> {
   let mut words = Vec::new();
   let mut rest = line.trim_start();

   while words.len() + 1 < RECRUIT_WORDS
      && let Some((word, after)) = rest.split_once(char::is_whitespace)
   {
      words.push(word);
      rest = after.trim_start();
   }

   if !rest.is_empty() {
      words.push(rest);
   }

   words
}

impl BattleProject {
   /// Whether the structure has rules about recruiting.
   pub fn has_recruit_rules(&self) -> bool {
      self
         .value(RECRUIT_KEY)
         .is_some_and(|recruit| recruit.as_object().is_some())
   }

   /// What an item that recruits passes on: the bonus, and what it adds to the rate.
   pub fn recruit_call(&self, item: &str) -> Outcome<Option<(String, Option<String>)>> {
      let logic = self.use_logic(item)?;
      let text = logic.into_iter().find(|(hook, _)| *hook == USE_HOOKS[1]);
      let text = text.and_then(|(_, text)| text).unwrap_or_default();

      for line in text.lines() {
         let words = words_of(line.trim().trim_end_matches(';'));

         if let [RECRUIT, _, call] = words[..] {
            let (bonus, rate) = call.split_once(RATE_WORD).unwrap_or((call, ""));
            let rate = Some(rate.trim()).filter(|rate| !rate.is_empty());
            return Ok(Some((bonus.trim().to_string(), rate.map(str::to_string))));
         }
      }

      Ok(None)
   }

   /// Puts a statement into the handler of an item's use, in the place of those like it and of a new handler's body.
   /// The item's use grows to have the hook.
   fn put_use_statement(
      &self,
      item: &str,
      hook: &str,
      target: Option<&str>,
      statement: Json,
      is_alike: impl Fn(&Json) -> bool,
      label: &str,
   ) -> Outcome<()> {
      let usage = self.item_field(item, USE_KEY)?;
      let needed = hooks_needed(usage.as_text().unwrap_or_default());
      let grown = ITEM_USES.into_iter().find(|usage| {
         let hooks = hooks_needed(usage);
         hooks.contains(&hook) && hooks.len() == needed.len() + 1
      });
      self.amend_entry(Kind::Items, item, |entry| {
         if let Some(grown) = grown.filter(|_| !needed.contains(&hook)) {
            entry.set(USE_KEY, grown);
         }

         if let Some(target) = target {
            entry.set(TARGET_KEY, target);
         }
      })?;

      if !self.has_logic(ITEM_OWNER, item)? {
         self.add_owner(ITEM_OWNER, item, None, label)?;
      }

      let reference = owner_reference(ITEM_OWNER, item);
      let mut owner = self.owner_tree(&reference)?;
      let stub = parse_statement(NEW_USE_BODY)?;
      let handlers = owner.list_or_new("handlers");

      match handlers
         .iter_mut()
         .find(|handler| handler.text("on") == Some(hook))
      {
         Some(handler) => {
            let body = handler.list_or_new("body");
            body.retain(|own| *own != stub && !is_alike(own));
            body.push(statement);
         }
         None => {
            let body = Json::Array(vec![statement]);
            handlers.push(Json::object([("on", hook.into()), ("body", body)]));
         }
      }

      self.set_owner_tree(&reference, &owner, label)
   }

   /// Makes an item recruit the battler it is used on, inside a step of the battle.
   pub fn set_recruit_logic(&self, item: &str, bonus: i64, rate: Option<i64>, label: &str) -> Outcome<()> {
      if !(0..=MAX_BONUS).contains(&bonus) {
         refuse!("a recruit bonus is 0-{MAX_BONUS} (got {bonus})");
      }

      let (lowest, highest) = RECRUIT_RATE_RANGE;

      if let Some(rate) = rate
         && !(lowest..=highest).contains(&rate)
      {
         refuse!("a recruit rate addend is {lowest} to {highest} (got {rate})");
      }

      let rate = rate.map_or(String::new(), |rate| format!("{RATE_WORD}{rate}"));
      let statement = parse_statement(&format!("{RECRUIT} {RECRUIT_WHO} {bonus}{rate};"))?;
      self.guarded(|| {
         self.put_use_statement(
            item,
            USE_HOOKS[1],
            Some(BATTLER_TARGET),
            statement,
            is_recruit,
            label,
         )
      })
   }

   /// The names of the structure's field effects, with what they are counted in.
   pub fn field_effect_units(&self) -> Vec<(String, String)> {
      let effects = self.list(FIELD_EFFECTS_KEY);
      effects
         .iter()
         .filter_map(|effect| {
            let unit = effect.get("unit").map(crate::json::plain).unwrap_or_default();
            Some((effect.text("name")?.to_string(), unit))
         })
         .collect()
   }

   /// The field effect an item's use starts, and for how long.
   pub fn item_field_effect(&self, item: &str) -> Outcome<Option<(String, String)>> {
      if !self.has_logic(ITEM_OWNER, item)? {
         return Ok(None);
      }

      let owner = self.owner_tree(&owner_reference(ITEM_OWNER, item))?;
      let started = owner
         .entries("handlers")
         .iter()
         .filter(|handler| handler.text("on") == Some(USE_HOOKS[0]))
         .flat_map(|handler| handler.entries("body"))
         .find(|statement| is_start(statement));
      let Some(started) = started else {
         return Ok(None);
      };
      let effect = started.get("effect").map(crate::json::plain).unwrap_or_default();
      let amount = format_expression(started.get("amount").unwrap_or(&Json::Null))
         .map_err(|problem| problem.into_refusal())?;
      Ok(Some((effect, amount)))
   }

   /// Makes an item's use outside of battles start a field effect, inside a step of the battle.
   pub fn set_item_field_effect(&self, item: &str, effect: &str, amount: i64, label: &str) -> Outcome<()> {
      let effects = self.field_effect_units();

      if !effects.iter().any(|(name, _)| name == effect) {
         let names: Vec<&String> = effects.iter().map(|(name, _)| name).collect();
         refuse!(
            "no field effect {} (field effects: {})",
            repr_text(effect),
            super::structure::listed(&names)
         );
      }

      if !(1..=MAX_AMOUNT).contains(&amount) {
         refuse!("a field effect runs 1 to {MAX_AMOUNT} steps or minutes (got {amount})");
      }

      let mut statement = parse_statement(&format!("{FIELD_EFFECT} {START} effect {amount};"))?;
      statement.set("effect", effect);
      self.guarded(|| self.put_use_statement(item, USE_HOOKS[0], None, statement, is_start, label))
   }
}
