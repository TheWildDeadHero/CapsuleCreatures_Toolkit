//! Turns the stages and the type chart of older battle data into what the engine reads today.

use super::chart::{CHART_KEY, KNOCKOUT, ZERO};
use super::project::BattleProject;
use crate::compilers::ruleset::contract::Q8_ONE;
use crate::json::Json;

/// The structure's key of the stages.
const STAGES_KEY: &str = "stages";

/// Where older data keeps the labels of the stages.
const OLD_NAMES_KEY: &str = "stage_names";

/// A stat's mark that it had a stage.
const OLD_STAT_FLAG: &str = "stage";

/// The rules that held the stages' tables, with the kind of stage of each.
const OLD_RULES: [(&str, &str); 3] = [
   ("stat_stages", "stat"),
   ("accuracy_stages", "accuracy"),
   ("crit_odds", "crit"),
];

/// The stages every battle had: their names and kinds.
const OLD_FIXED: [(&str, &str); 3] = [
   ("accuracy", "accuracy"),
   ("evasion", "evasion"),
   ("critical", "crit"),
];

/// The range the stages of stats, accuracy and evasion had.
const OLD_STAGE_RANGE: [i64; 2] = [-6, 6];

/// The range the stages of critical hits had.
const OLD_CRIT_RANGE: [i64; 2] = [0, 4];

/// The types a species had.
const OLD_TYPES_PER_SPECIES: i64 = 2;

/// What a tier of an older chart did.
enum OldTier {
   Factor(i64),
   Decisive(&'static str, Option<&'static str>),
}

/// The message of hits that do more, and of those that do less.
const ABOVE_MESSAGE: &str = "super_effective";
const BELOW_MESSAGE: &str = "not_very_effective";

/// The tiers older charts had: their multipliers, their names now and what they do.
fn old_tiers() -> [(Json, &'static str, OldTier); 7] {
   let factor = |multiplier: f64, name| {
      let q8 = (Q8_ONE as f64 * multiplier) as i64;
      (Json::Decimal(multiplier), name, OldTier::Factor(q8))
   };
   [
      (0.into(), "none", OldTier::Decisive(ZERO, Some("no_effect"))),
      factor(0.25, "quarter"),
      factor(0.5, "half"),
      factor(1.0, "normal"),
      factor(2.0, "twice"),
      factor(4.0, "quad"),
      ("ko".into(), "ko", OldTier::Decisive(KNOCKOUT, None)),
   ]
}

/// The number a multiplier is, as Python compares it.
fn number_of(value: &Json) -> Option<f64> {
   match value {
      Json::Integer(number) => Some(*number as f64),
      Json::Decimal(number) => Some(*number),
      Json::Bool(is_one) => Some(f64::from(u8::from(*is_one))),
      _ => None,
   }
}

/// Whether two multipliers are the same.
fn is_same(one: &Json, other: &Json) -> bool {
   match (number_of(one), number_of(other)) {
      (Some(one), Some(other)) => one == other,
      _ => one == other,
   }
}

fn stage_kind(entry: &Json) -> Option<&str> {
   if entry.has("kind") {
      entry.text("kind")
   } else {
      entry.has("stat").then_some("stat")
   }
}

impl BattleProject {
   fn has_old_stages(&self) -> bool {
      let rules = self.value("rules");
      let has_rules = rules.is_some_and(|rules| OLD_RULES.iter().any(|(key, _)| rules.has(key)));
      let has_flags = self.list("stats").iter().any(|stat| stat.has(OLD_STAT_FLAG));
      has_rules || has_flags || self.value(OLD_NAMES_KEY).is_some()
   }

   fn has_old_chart(&self) -> bool {
      self
         .value(CHART_KEY)
         .is_some_and(|chart| chart.as_object().is_some() && !chart.has("tiers"))
   }

   /// Whether the battle holds stages or a chart of an older version.
   pub fn needs_migration(&self) -> bool {
      self.has_old_stages() || self.has_old_chart()
   }

   /// Turns the stages and the chart of an older version into today's, inside a step of the battle. Gives what
   /// changed.
   pub fn migrate(&self) -> Vec<&'static str> {
      let mut changed = Vec::new();

      if self.has_old_stages() {
         self.migrate_stages();
         changed.push("stages");
      }

      if self.has_old_chart() {
         self.migrate_chart();
         changed.push("chart");
      }

      changed
   }

   fn migrate_stages(&self) {
      let labels = self
         .amend(OLD_NAMES_KEY, |data| data.remove(OLD_NAMES_KEY))
         .unwrap_or_default();
      let tables = self.amend("rules", |data| {
         let mut rules = data.get_mut("rules").filter(|rules| rules.as_object().is_some());
         OLD_RULES.map(|(key, kind)| {
            let table = rules.as_mut().and_then(|rules| rules.remove(key));
            (kind, table.filter(|table| table.as_array().is_some()))
         })
      });
      let table_of = |wanted: &str| {
         let own = tables.iter().find(|(kind, _)| *kind == wanted);
         own.and_then(|(_, table)| table.clone())
      };
      let mut stages = self.list(STAGES_KEY).to_vec();
      let present: Vec<String> = stages
         .iter()
         .filter_map(|stage| stage_kind(stage).map(str::to_string))
         .collect();

      for (name, kind) in OLD_FIXED {
         if present.iter().any(|own| own == kind) {
            continue;
         }

         let mut entry = Json::object([("name", name.into()), ("kind", kind.into())]);

         if let Some(label) = labels.text(name) {
            entry.set("label", label);
         }

         let range = if kind == "crit" {
            OLD_CRIT_RANGE
         } else {
            OLD_STAGE_RANGE
         };
         entry.set("range", Json::array(range));

         if let Some(table) = table_of(kind) {
            entry.set("table", table);
         }

         stages.push(entry);
      }

      self.amend("stats", |data| {
         for stat in data.list_mut("stats").into_iter().flatten() {
            if stat.as_object().is_none() {
               continue;
            }

            let is_pool = stat.get("pool") == Some(&Json::Bool(true));
            let flag = stat.remove(OLD_STAT_FLAG);
            let is_staged = flag.map_or(!is_pool, |flag| flag == Json::Bool(true));
            let name = stat.get("name").cloned().unwrap_or_default();
            let has_stage = stages
               .iter()
               .any(|stage| stage.as_object().is_some() && stage.get("stat").unwrap_or(&Json::Null) == &name);

            if !is_staged || has_stage {
               continue;
            }

            let mut entry = Json::object([("stat", name), ("range", Json::array(OLD_STAGE_RANGE))]);

            if let Some(table) = table_of("stat") {
               entry.set("table", table);
            }

            stages.push(entry);
         }
      });
      self.amend(STAGES_KEY, |data| data.set(STAGES_KEY, stages));
   }

   fn migrate_chart(&self) {
      let old = self
         .value(CHART_KEY)
         .map(|chart| chart.clone())
         .unwrap_or_default();
      let known = old_tiers();
      let tier = |(_, name, tier): &(Json, &str, OldTier)| match tier {
         OldTier::Factor(q8) => Json::object([("name", (*name).into()), ("q8", (*q8).into())]),
         OldTier::Decisive(kind, message) => {
            let mut row = Json::object([("name", (*name).into()), ("decisive", (*kind).into())]);

            if let Some(message) = message {
               row.set("message", *message);
            }

            row
         }
      };
      let normal = Json::Integer(1);
      let mut rows = Json::object([]);

      for (attacker, row) in old.as_object().into_iter().flatten() {
         let mut tiers = Json::object([]);

         for (defender, value) in row.as_object().into_iter().flatten() {
            if !is_same(value, &normal) {
               let named = known.iter().find(|(multiplier, ..)| is_same(multiplier, value));
               tiers.set(
                  defender,
                  named.map_or(value.clone(), |(_, name, _)| (*name).into()),
               );
            }
         }

         if tiers.as_object().is_some_and(|tiers| !tiers.is_empty()) {
            rows.set(attacker, tiers);
         }
      }

      let messages = Json::object([("above", ABOVE_MESSAGE.into()), ("below", BELOW_MESSAGE.into())]);
      let chart = Json::object([
         ("tiers", Json::array(known.iter().map(tier))),
         ("combine", "exponent".into()),
         ("messages", messages),
         ("types_per_species", OLD_TYPES_PER_SPECIES.into()),
         ("matchups", rows),
      ]);
      self.amend(CHART_KEY, |data| data.set(CHART_KEY, chart));
   }
}
