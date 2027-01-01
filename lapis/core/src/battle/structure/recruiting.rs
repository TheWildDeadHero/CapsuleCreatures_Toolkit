//! How creatures join the party: the rules of an attempt, its odds, and the items that make one.

use indexmap::IndexMap;

use super::set_or_remove;
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::compilers::battle::recruit::{
   KEEPS, MAX_BREAK_FREE, MAX_CHECKS, MAX_STATUS_BONUS, MESSAGE_MOMENTS, NO_STATUS, OWNED, RECRUIT_KEY,
   RECRUIT_PIPELINE, REFUSALS,
};
use crate::compilers::ruleset::{Roll, run_pipeline};
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::python_text::whole_number;
use crate::refuse;

/// How many checks an attempt makes.
pub const CHECKS_KEY: &str = "checks";

/// The species field with the rate of recruiting.
pub const RATE_KEY: &str = "rate";

/// Whether a creature with an owner can be recruited.
pub const OWNED_KEY: &str = "owned";

/// The role that keeps which item recruited a creature.
pub const ITEM_ROLE_KEY: &str = "item_role";

/// The fields with one value.
pub const RECRUIT_FIELDS: [&str; 4] = [CHECKS_KEY, RATE_KEY, OWNED_KEY, ITEM_ROLE_KEY];

const STATUS_BONUS_KEY: &str = "status_bonus";
const KEEP_KEY: &str = "keep";
const REFUSAL_CONSUMES_KEY: &str = "refusal_consumes";
const MESSAGES_KEY: &str = "messages";
const BREAK_FREE_KEY: &str = "break_free";

/// The ruleset's key of its pipelines.
const PIPELINES_KEY: &str = "pipelines";

/// The checks of new rules.
pub const NEW_CHECKS: i64 = 3;

/// The steps of the odds a ruleset starts with: percent for each check, and sure from a bonus of 100.
const NEUTRAL_STEPS: [(&str, &str); 3] = [
   ("chance", "clamp(recruit_rate + bonus + status_bonus, 0, 100)"),
   ("out_of", "100"),
   ("sure", "bonus >= 100"),
];

/// The input with the bonus of the target's status.
pub const STATUS_INPUT: &str = "status_bonus";

/// The input with the species' rate.
pub const RATE_INPUT: &str = "recruit_rate";

/// What the odds are worked out for when nothing else is said: a healthy target of level 10 on the first turn.
pub const PREVIEW_INPUTS: [(&str, i64); 9] = [
   ("target_hp", 1),
   ("target_max_hp", 1),
   (RATE_INPUT, 0),
   ("bonus", 0),
   (STATUS_INPUT, 0),
   ("target_level", 10),
   ("user_level", 10),
   ("turn", 1),
   ("rate_bonus", 0),
];

const PERCENT: f64 = 100.0;

/// The rules of recruiting, with the engine's own where the structure states none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecruitRules {
   /// The checks of an attempt; 0 without rules.
   pub checks: Json,
   /// The species field with the rate.
   pub rate: Option<String>,
   /// The bonus without a status, then of each status.
   pub status_bonus: Vec<(String, Json)>,
   /// Whether a creature with an owner can be recruited.
   pub owned: String,
   /// What a recruited creature keeps of the battle.
   pub keep: Vec<String>,
   /// The role that keeps the item.
   pub item_role: Option<String>,
   /// The message of each moment, where there is one.
   pub messages: Vec<(&'static str, Option<String>)>,
   /// The refusals that use up the item.
   pub refusal_consumes: Vec<String>,
   /// The messages of a creature that breaks free, by the checks it passed.
   pub break_free: Vec<String>,
}

/// The odds of an attempt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecruitOdds {
   /// Whether every check passes without a draw.
   pub is_sure: bool,
   /// The chance of a check.
   pub chance: i64,
   /// What the chance is out of.
   pub out_of: i64,
   /// How many checks there are.
   pub checks: i64,
   /// The chance of a check in percent.
   pub per_check: f64,
   /// The chance of all checks in percent.
   pub all_checks: f64,
}

impl RecruitOdds {
   /// The odds in words.
   pub fn text(&self) -> String {
      if self.is_sure {
         return format!("sure ({} checks pass without a draw)", self.checks);
      }

      format!(
         "{}/{} a check ({:.1} %), {} checks: {:.1} %",
         self.chance, self.out_of, self.per_check, self.checks, self.all_checks
      )
   }
}

fn words(value: Option<&Json>) -> Option<Vec<String>> {
   Some(value?.as_array()?.iter().map(plain).collect())
}

/// A name among some, or nothing for none.
fn name_or_none<'a>(name: Option<&'a str>, choices: &[String], field: &str) -> Outcome<Option<&'a str>> {
   let Some(name) = name.filter(|name| !name.is_empty()) else {
      return Ok(None);
   };

   if !choices.iter().any(|own| own == name) {
      let known = if choices.is_empty() {
         "none".to_string()
      } else {
         choices.join(", ")
      };
      refuse!("{field}: one of {known}, or none (got {})", repr_text(name));
   }

   Ok(Some(name))
}

/// Some of the engine's words, each once, in the engine's order.
fn ordered(given: &[String], all: &[&str], field: &str) -> Outcome<Vec<String>> {
   let is_twice = |(at, word): (usize, &String)| given[..at].contains(word);

   if given.iter().any(|word| !all.contains(&word.as_str())) || given.iter().enumerate().any(is_twice) {
      let list: Vec<String> = given.iter().map(|word| repr_text(word)).collect();
      refuse!(
         "{field}: a list of {} (each once; got [{}])",
         all.join(", "),
         list.join(", ")
      );
   }

   let kept = all.iter().filter(|word| given.iter().any(|own| own == *word));
   Ok(kept.map(|word| word.to_string()).collect())
}

/// Removes an entry of an object of a record, or sets it; an empty object goes.
fn set_inside(record: &mut Json, table: &str, key: &str, value: Option<Json>) {
   if record.get(table).is_none_or(|own| own.as_object().is_none()) {
      if value.is_none() {
         record.remove(table);
         return;
      }

      record.set(table, Json::object([]));
   }

   if let Some(own) = record.get_mut(table) {
      set_or_remove(own, key, value);
   }

   if record
      .get(table)
      .and_then(Json::as_object)
      .is_some_and(|own| own.is_empty())
   {
      record.remove(table);
   }
}

impl BattleProject {
   /// The names of the structure's statuses.
   pub fn status_names(&self) -> Vec<String> {
      let statuses = self.list("statuses");
      let names = statuses.iter().filter_map(|status| status.text("name"));
      names.map(str::to_string).collect()
   }

   /// The rules of recruiting.
   pub fn recruit_rules(&self) -> RecruitRules {
      let given = self
         .value(RECRUIT_KEY)
         .filter(|own| own.as_object().is_some())
         .map(|own| own.clone())
         .unwrap_or_default();
      let bonus = given.get(STATUS_BONUS_KEY);
      let bonus_of = |name: &str| bonus.and_then(|own| own.get(name)).cloned();
      let none = bonus_of(NO_STATUS).unwrap_or(0.into());
      let each = self.status_names().into_iter().map(|name| {
         let own = bonus_of(&name).unwrap_or(none.clone());
         (name, own)
      });
      let name_at = |key: &str| given.given(key).map(plain);
      let message = |moment: &'static str| {
         let own = given.get(MESSAGES_KEY).and_then(|own| own.given(moment));
         (moment, own.map(plain))
      };
      RecruitRules {
         checks: given.get(CHECKS_KEY).cloned().unwrap_or(0.into()),
         rate: name_at(RATE_KEY),
         status_bonus: std::iter::once((NO_STATUS.to_string(), none.clone()))
            .chain(each)
            .collect(),
         owned: given.get(OWNED_KEY).map_or(OWNED[0].to_string(), plain),
         keep: words(given.get(KEEP_KEY)).unwrap_or(KEEPS.map(str::to_string).to_vec()),
         item_role: name_at(ITEM_ROLE_KEY),
         messages: MESSAGE_MOMENTS.map(message).to_vec(),
         refusal_consumes: words(given.get(REFUSAL_CONSUMES_KEY)).unwrap_or_default(),
         break_free: match given.get(BREAK_FREE_KEY) {
            Some(Json::Text(one)) => vec![one.clone()],
            several => words(several).unwrap_or_default(),
         },
      }
   }

   /// Whether the ruleset has odds of its own, which the rules need.
   pub fn has_recruit_pipeline(&self) -> bool {
      let ruleset = self.ruleset().data();
      ruleset
         .get(PIPELINES_KEY)
         .is_some_and(|own| own.has(RECRUIT_PIPELINE))
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn check_recruit_rules(&self) -> Outcome<()> {
      if !self.has_recruit_rules() {
         refuse!("the structure states no recruitment: enable it first");
      }

      Ok(())
   }

   /// Changes the rules inside a step.
   fn amend_recruit(&self, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      self.check_recruit_rules()?;
      self.guarded(|| {
         self.amend(RECRUIT_KEY, |data| {
            if let Some(own) = data.get_mut(RECRUIT_KEY) {
               change(own);
            }
         });
         Ok(())
      })
   }

   /// Gives the structure rules of recruiting: a number of checks, the rest as the engine has it.
   pub fn enable_recruiting(&self, checks: i64) -> Outcome<()> {
      if self.has_recruit_rules() {
         refuse!("the structure states recruitment already");
      }

      if !self.has_recruit_pipeline() {
         refuse!(
            "the checks draw against the ruleset's {RECRUIT_PIPELINE} pipeline: add it first (Logic > Pipelines, or \
             the page's Add pipeline)"
         );
      }

      self.guarded(|| {
         let rules = Json::object([(CHECKS_KEY, checks.into())]);
         self.amend(RECRUIT_KEY, |data| data.set(RECRUIT_KEY, rules));
         Ok(())
      })
   }

   /// Takes the rules out: nothing recruits any more.
   pub fn disable_recruiting(&self) -> Outcome<()> {
      self.check_recruit_rules()?;
      self.guarded(|| {
         self.amend(RECRUIT_KEY, |data| data.remove(RECRUIT_KEY));
         Ok(())
      })
   }

   /// Sets one of [`RECRUIT_FIELDS`]; none takes the rate or the item's role out.
   pub fn set_recruit_field(&self, field: &str, value: Option<&str>) -> Outcome<()> {
      let shown = || value.map_or("None".to_string(), repr_text);
      let value = match field {
         CHECKS_KEY => {
            let Some(checks) = value.and_then(|value| whole_number(value, 10)) else {
               refuse!("checks: a whole number 1-{MAX_CHECKS} (got {})", shown());
            };

            if !(1..=MAX_CHECKS.into()).contains(&checks) {
               refuse!("checks: 1-{MAX_CHECKS} (got {checks})");
            }

            Some(Json::from(checks as i64))
         }
         RATE_KEY => name_or_none(value, &self.species_field_names(), field)?.map(Json::from),
         ITEM_ROLE_KEY => name_or_none(value, &self.role_names(), field)?.map(Json::from),
         OWNED_KEY => match value.filter(|value| OWNED.contains(value)) {
            Some(value) => Some(value).filter(|value| *value != OWNED[0]).map(Json::from),
            None => refuse!("owned: one of {} (got {})", OWNED.join(", "), shown()),
         },
         _ => refuse!(
            "a recruit field is one of {} (got {})",
            RECRUIT_FIELDS.join(", "),
            repr_text(field)
         ),
      };
      self.amend_recruit(|own| set_or_remove(own, field, value))
   }

   /// Sets the bonus of a status, or of having none; nothing puts the default back.
   pub fn set_recruit_status_bonus(&self, status: &str, value: Option<i64>) -> Outcome<()> {
      let statuses = self.status_names();

      if status != NO_STATUS && !statuses.iter().any(|own| own == status) {
         refuse!(
            "no status {} (statuses: {})",
            repr_text(status),
            super::listed(&statuses)
         );
      }

      if let Some(value) = value.filter(|value| !(0..=MAX_STATUS_BONUS).contains(value)) {
         refuse!("a status bonus is 0-{MAX_STATUS_BONUS} (got {value})");
      }

      self.amend_recruit(|own| set_inside(own, STATUS_BONUS_KEY, status, value.map(Json::from)))
   }

   /// Sets what a recruited creature keeps of the battle.
   pub fn set_recruit_keep(&self, kept: &[String]) -> Outcome<()> {
      let kept = ordered(kept, &KEEPS, KEEP_KEY)?;
      let kept = Some(kept).filter(|kept| kept.len() < KEEPS.len());
      self.amend_recruit(|own| set_or_remove(own, KEEP_KEY, kept.map(Json::array)))
   }

   /// Sets the refusals that use up the item.
   pub fn set_recruit_refusal_consumes(&self, refused: &[String]) -> Outcome<()> {
      let refused = ordered(refused, &REFUSALS.map(|(name, _)| name), REFUSAL_CONSUMES_KEY)?;
      let refused = Some(refused).filter(|refused| !refused.is_empty());
      self.amend_recruit(|own| set_or_remove(own, REFUSAL_CONSUMES_KEY, refused.map(Json::array)))
   }

   /// Sets the message of a moment, or takes it out.
   pub fn set_recruit_message(&self, moment: &str, key: Option<&str>) -> Outcome<()> {
      if !MESSAGE_MOMENTS.contains(&moment) {
         refuse!(
            "a recruit moment is one of {} (got {})",
            MESSAGE_MOMENTS.join(", "),
            repr_text(moment)
         );
      }

      let key = name_or_none(
         key,
         &self.given_message_names(),
         &format!("{MESSAGES_KEY}.{moment}"),
      )?;
      self.amend_recruit(|own| set_inside(own, MESSAGES_KEY, moment, key.map(Json::from)))
   }

   /// Sets the messages of a creature that breaks free, by the checks it passed.
   pub fn set_recruit_break_free(&self, keys: &[String]) -> Outcome<()> {
      if keys.len() > MAX_BREAK_FREE {
         refuse!("at most {MAX_BREAK_FREE} \"broke free\" messages");
      }

      let known = self.given_message_names();

      for key in keys {
         name_or_none(Some(key), &known, BREAK_FREE_KEY)?;
      }

      let keys = Some(keys).filter(|keys| !keys.is_empty());
      self.amend_recruit(|own| {
         set_or_remove(own, BREAK_FREE_KEY, keys.map(|keys| Json::array(keys.to_vec())));
      })
   }

   /// Writes the odds a ruleset starts with, inside a step of the ruleset.
   pub fn add_recruit_pipeline(&self) -> Outcome<()> {
      if self.has_recruit_pipeline() {
         refuse!("the ruleset lists {RECRUIT_PIPELINE} already");
      }

      let step =
         |(name, expression): (&str, &str)| Json::object([("let", name.into()), ("expr", expression.into())]);
      let steps = Json::Array(NEUTRAL_STEPS.map(step).to_vec());
      self
         .ruleset()
         .amend(|data| data.object_or_new(PIPELINES_KEY).set(RECRUIT_PIPELINE, steps));
      Ok(())
   }

   // -- odds ---------------------------------------------------------------------------------------------------------

   /// The odds of an attempt as the engine works them out. Inputs that are not given are [`PREVIEW_INPUTS`], and the
   /// status bonus the one of having none.
   pub fn recruit_odds(&self, inputs: &[(String, i64)]) -> Outcome<RecruitOdds> {
      let battle = self.compiled_for_preview()?;

      if battle.recruit.is_null() {
         refuse!("the structure states no recruitment");
      }

      let mut values: IndexMap<String, i64> = PREVIEW_INPUTS
         .into_iter()
         .map(|(name, value)| (name.to_string(), value))
         .collect();
      let none = battle.recruit.entries("status_bonus").first();
      values.insert(
         STATUS_INPUT.to_string(),
         none.and_then(Json::as_integer).unwrap_or_default(),
      );
      values.extend(inputs.iter().cloned());
      let pipelines = &battle.pipelines.ruleset.pipelines;
      let known = pipelines
         .get(RECRUIT_PIPELINE)
         .map(|own| own.inputs.clone())
         .unwrap_or_default();
      let mut unknown: Vec<&str> = values
         .keys()
         .filter(|name| !known.contains(name))
         .map(String::as_str)
         .collect();
      unknown.sort_unstable();

      if !unknown.is_empty() {
         refuse!(
            "no {RECRUIT_PIPELINE} input {} (inputs: {})",
            unknown.join(", "),
            known.join(", ")
         );
      }

      let run = run_pipeline(
         &battle.pipelines,
         RECRUIT_PIPELINE,
         &values,
         None,
         Roll::Fixed(0),
         None,
      )?;
      let output = |name: &str| run.outputs.get(name).copied().unwrap_or_default();
      let is_sure = output("sure") != 0;
      let (chance, out_of) = (output("chance"), output("out_of").max(1));
      let one = if is_sure {
         1.0
      } else {
         chance.clamp(0, out_of) as f64 / out_of as f64
      };
      let checks = battle.recruit.integer(CHECKS_KEY).unwrap_or_default();
      Ok(RecruitOdds {
         is_sure,
         chance,
         out_of,
         checks,
         per_check: one * PERCENT,
         all_checks: one.powi(checks as i32) * PERCENT,
      })
   }

   /// The rate of recruiting a species; 0 when the rules read none.
   pub fn recruit_rate_of(&self, species: &str) -> Outcome<i64> {
      let battle = self.compiled_for_preview()?;
      let own = battle
         .species
         .iter()
         .find(|own| own.text("name") == Some(species));
      let Some(own) = own else {
         refuse!("no species {}", repr_text(species));
      };
      let rate = battle.recruit.text("rate_name");
      let value = rate.and_then(|rate| own.get("fields")?.integer(rate));
      Ok(value.unwrap_or_default())
   }

   /// The items whose use recruits, with the bonus and what they add to the rate.
   pub fn recruit_items(&self) -> Outcome<Vec<(String, String, Option<String>)>> {
      let mut items = Vec::new();

      for name in self.names(Kind::Items) {
         if let Some((bonus, rate)) = self.recruit_call(&name)? {
            items.push((name, bonus, rate));
         }
      }

      Ok(items)
   }

   /// The rules as text.
   pub fn recruit_lines(&self) -> Vec<String> {
      if !self.has_recruit_rules() {
         return vec!["(no recruitment: the structure states no recruit section)".to_string()];
      }

      let rules = self.recruit_rules();
      let or = |words: String, none: &str| {
         if words.is_empty() { none.to_string() } else { words }
      };
      let bonus = rules
         .status_bonus
         .iter()
         .map(|(name, bonus)| format!("{name} {}", plain(bonus)));
      let messages = rules
         .messages
         .iter()
         .filter_map(|(moment, key)| Some(format!("{moment} {}", key.as_ref()?)));
      vec![
         format!("checks: {}", plain(&rules.checks)),
         format!("rate: {}", or(rules.rate.unwrap_or_default(), "none (0)")),
         format!("status bonus: {}", bonus.collect::<Vec<_>>().join(", ")),
         format!("owned: {}", rules.owned),
         format!("keep: {}", or(rules.keep.join(", "), "nothing")),
         format!(
            "refusals using the item up: {}",
            or(rules.refusal_consumes.join(", "), "none")
         ),
         format!("item role: {}", or(rules.item_role.unwrap_or_default(), "none")),
         format!(
            "messages: {}",
            or(messages.collect::<Vec<_>>().join(", "), "none")
         ),
         format!("break free: {}", or(rules.break_free.join(", "), "none")),
      ]
   }
}
