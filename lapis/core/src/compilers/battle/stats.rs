//! A battle's stats, stages, move categories and traits.

use super::CompiledBattle;
use super::common::{
   NONE8, Names, PERCENT, Texts, U8_MAX, check_keys, flag_or, integer, is_lower_name, is_true, joined,
   name_of, names_of, number, odds, pair, pair_of, part, plain, plain_names, position,
};
use crate::compilers::ruleset::{Ruleset, StageValues, contract::STAGE_LIMIT};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonObject, repr};
use crate::refuse;

/// The kinds of stages.
pub const STAGE_KINDS: [&str; 4] = ["stat", "accuracy", "evasion", "crit"];

/// The kinds a battle has at most one stage of.
pub const SINGLE_STAGE_KINDS: [&str; 3] = ["accuracy", "evasion", "crit"];

/// The stage kind of a stat.
const STAT_KIND: &str = STAGE_KINDS[0];

/// The stage kind of critical hits.
const CRIT_KIND: &str = STAGE_KINDS[3];

/// What a stage's formula takes: the value and the stage.
const STAGE_FORMULA_INPUTS: usize = 2;

/// Most move categories.
pub const MAX_CATEGORIES: usize = 4;

/// The flag of a category whose moves do damage.
pub const CATEGORY_DAMAGING: i64 = 1;

/// The flag of a stat that traits change.
pub const STAT_HAS_TRAIT: i64 = 1;

/// The structure's key for the category every type decides.
pub const CATEGORY_BY_TYPE_KEY: &str = "category_by_type";

/// The structure's key for the category a hit's type decides.
pub const HIT_CATEGORY_KEY: &str = "hit_category_by_type";

/// The keys of a stat.
const STAT_KEYS: [&str; 8] = [
   "name", "label", "formula", "pool", "order", "odds", "trait", "transfer",
];

/// The keys of a stage.
const STAGE_KEYS: [&str; 7] = ["name", "kind", "stat", "label", "range", "table", "formula"];

/// The keys of a category.
const CATEGORY_KEYS: [&str; 3] = ["name", "offense", "defense"];

/// The keys of a trait.
const TRAIT_KEYS: [&str; 4] = ["name", "up", "down", "pct"];

/// Compiles the stats of a creature.
pub fn compile_stats(
   entries: Option<&Json>,
   ruleset: &Ruleset,
   ruleset_name: &str,
   most: i64,
   at: &str,
   texts: &Texts,
) -> Outcome<Vec<Json>> {
   let Some(entries) = entries.and_then(Json::as_array).filter(|list| !list.is_empty()) else {
      refuse!("{at}: stats must list at least one stat");
   };

   if entries.len() as i64 > most {
      refuse!(
         "{at}: at most {most} stats on this platform, got {}",
         entries.len()
      );
   }

   Names::new("stat", entries, &format!("{at}: stats"), 0)?;
   let mut stats: Vec<Json> = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}: stats[{index}] ({})", name_of(entry));
      let stat = compile_stat(entry, &stats, ruleset, ruleset_name, &place, texts)?;
      stats.push(stat);
   }

   let chosen = |key: &str| -> Vec<&str> {
      let own = stats.iter().filter(|stat| is_true(stat, key));
      own.map(name_of).collect()
   };

   for key in ["pool", "order"] {
      let own = chosen(key);

      if own.len() != 1 {
         let named = if own.is_empty() {
            String::new()
         } else {
            format!(" ({})", own.join(", "))
         };
         refuse!(
            "{at}: exactly one stat is the {key} stat, got {}{named}",
            own.len()
         );
      }
   }

   let own = chosen("odds");

   if own.len() > 1 {
      refuse!(
         "{at}: at most one stat is the odds stat, got {} ({})",
         own.len(),
         own.join(", ")
      );
   }

   Ok(stats)
}

fn compile_stat(
   entry: &Json,
   before: &[Json],
   ruleset: &Ruleset,
   ruleset_name: &str,
   at: &str,
   texts: &Texts,
) -> Outcome<Json> {
   let name = name_of(entry);

   if entry.has("stage") {
      refuse!(
         "{at}.stage is gone: a stat has a stage when \"stages\" lists one for it ({{\"stat\": \"{name}\", \"range\": \
          [lo, hi], \"table\": [...]}})"
      );
   }

   check_keys(entry, &STAT_KEYS, at)?;

   if !is_lower_name(name) {
      refuse!("{at}: a stat name is a lower-case identifier");
   }

   let given = part(entry, "formula");
   let Some(formula) = given
      .as_text()
      .filter(|name| ruleset.stat_formulas.contains_key(*name))
   else {
      refuse!(
         "{at}.formula: names a stat formula of {ruleset_name} ({}), got {}",
         joined(ruleset.stat_formulas.keys(), "it has none"),
         repr(given)
      );
   };
   let is_pool = flag_or(entry, "pool", false, at)?;
   let transfer = match entry.get("transfer") {
      Some(key) => key.as_text().unwrap_or_default(),
      None => name,
   };

   if transfer.is_empty() || before.iter().any(|stat| stat.text("transfer") == Some(transfer)) {
      refuse!("{at}.transfer: a key no other stat uses");
   }

   let label = texts.text(
      entry.get("label").unwrap_or(part(entry, "name")),
      &format!("{at}.label"),
   )?;
   let is_order = flag_or(entry, "order", false, at)?;
   let has_odds = flag_or(entry, "odds", false, at)?;
   let has_trait = flag_or(entry, "trait", !is_pool, at)?;
   Ok(Json::object([
      ("name", name.into()),
      ("label", label),
      ("formula", formula.into()),
      ("pool", is_pool.into()),
      ("order", is_order.into()),
      ("odds", has_odds.into()),
      ("trait", has_trait.into()),
      ("stage", NONE8.into()),
      ("transfer", transfer.into()),
      ("flags", if has_trait { STAT_HAS_TRAIT } else { 0 }.into()),
   ]))
}

/// The multipliers or odds of every value of a stage, lowest first: `(table, odds)`.
fn stage_table(source: &Json, kind: &str, count: i64, at: &str) -> Outcome<(Json, Json)> {
   let is_crit = kind == CRIT_KIND;
   let what = if is_crit { "odds" } else { "[num, den] pairs" };
   let wrong = || {
      StudioError::new(format!(
         "{at}: {count} {what}, one per stage of the range (lowest first)"
      ))
   };
   let rows = source
      .as_array()
      .filter(|rows| rows.len() as i64 == count)
      .ok_or_else(wrong)?;

   if is_crit {
      let rows = rows
         .iter()
         .map(|row| odds(row, at).map(pair))
         .collect::<Outcome<Vec<_>>>()?;
      return Ok((Json::Null, Json::Array(rows)));
   }

   if rows
      .iter()
      .any(|row| row.as_array().is_none_or(|row| row.len() != 2))
   {
      return Err(wrong());
   }

   let rows = rows.iter().map(|row| {
      let numbers = row.as_array().into_iter().flatten();
      let numbers = numbers.map(|value| integer(value, 1, U8_MAX, at));
      numbers.collect::<Outcome<Vec<i64>>>().map(Json::array)
   });
   Ok((Json::Array(rows.collect::<Outcome<Vec<_>>>()?), Json::Null))
}

fn stage_range(source: &Json, at: &str) -> Outcome<(i64, i64)> {
   let Some([low, high]) = source.as_array().map(Vec::as_slice) else {
      refuse!("{at}: [lo, hi] with lo <= 0 <= hi");
   };
   Ok((
      integer(low, -STAGE_LIMIT, 0, at)?,
      integer(high, 0, STAGE_LIMIT, at)?,
   ))
}

/// Compiles the stages, and notes in each stat which stage is its own.
pub fn compile_stages(
   entries: Option<&Json>,
   stats: &mut [Json],
   ruleset: &Ruleset,
   ruleset_name: &str,
   most_stats: i64,
   at: &str,
   texts: &Texts,
) -> Outcome<Vec<Json>> {
   let entries: &[Json] = match entries {
      None | Some(Json::Null) => &[],
      Some(Json::Array(entries)) => entries,
      Some(_) => refuse!("{at}: stages must be a list"),
   };
   let most = SINGLE_STAGE_KINDS.len() as i64 + most_stats - 1;

   if entries.len() as i64 > most {
      refuse!("{at}: at most {most} stages on this platform");
   }

   let mut formulas: Vec<String> = Vec::new();
   let mut stages: Vec<Json> = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}: stages[{index}]");
      check_keys(entry, &STAGE_KEYS, &place)?;
      let kind = match entry.get("kind") {
         Some(kind) => kind.as_text(),
         None => entry.has("stat").then_some(STAT_KIND),
      };
      let Some(kind) = kind.and_then(|kind| STAGE_KINDS.into_iter().find(|own| *own == kind)) else {
         refuse!(
            "{place}.kind: one of {} (\"stat\" with \"stat\": a stat name)",
            STAGE_KINDS.join(", ")
         );
      };
      let stat = stage_stat(entry, kind, stats, &stages, &place)?;
      let stage = compile_stage(
         entry,
         kind,
         stat.map(|stat| (stat, &stats[stat])),
         &stages,
         (ruleset, ruleset_name),
         &mut formulas,
         &place,
         texts,
      )?;

      if let Some(stat) = stat {
         stats[stat].set("stage", index);
      }

      stages.push(stage);
   }

   Ok(stages)
}

/// The stat a stage belongs to, checked.
fn stage_stat(entry: &Json, kind: &str, stats: &[Json], stages: &[Json], at: &str) -> Outcome<Option<usize>> {
   if kind == STAT_KIND {
      let stat = stat_index(stats, entry.get("stat")).filter(|&stat| !is_true(&stats[stat], "pool"));
      let Some(stat) = stat else {
         refuse!(
            "{at}.stat: one of {} (a stat other than the pool stat)",
            usable_stats(stats).join(", ")
         );
      };

      if number(&stats[stat], "stage") != NONE8 {
         refuse!("{at}.stat: {} already has a stage", name_of(&stats[stat]));
      }

      return Ok(Some(stat));
   }

   if entry.has("stat") {
      refuse!("{at}.stat: only a stage of kind stat names a stat");
   }

   if stages.iter().any(|stage| stage.text("kind") == Some(kind)) {
      refuse!("{at}: a second {kind} stage (at most one)");
   }

   Ok(None)
}

#[allow(clippy::too_many_arguments)]
fn compile_stage(
   entry: &Json,
   kind: &str,
   stat: Option<(usize, &Json)>,
   stages: &[Json],
   (ruleset, ruleset_name): (&Ruleset, &str),
   formulas: &mut Vec<String>,
   at: &str,
   texts: &Texts,
) -> Outcome<Json> {
   let given = match entry.get("name") {
      Some(name) => name.as_text(),
      None => stat.map(|(_, stat)| name_of(stat)),
   };
   let is_free = |name: &&str| is_lower_name(name) && stages.iter().all(|stage| name_of(stage) != *name);
   let Some(name) = given.filter(is_free) else {
      refuse!(
         "{at}.name: a lower-case identifier no other stage uses (a stat's stage defaults to the stat's name)"
      );
   };
   let range = stage_range(part(entry, "range"), &format!("{at}.range ({name})"))?;
   let (mut table, mut crit_odds) = (Json::Null, Json::Null);
   let formula = entry.given("formula");

   if let Some(rows) = entry.get("table") {
      if formula.is_some() {
         refuse!("{at} ({name}): a table or a formula, not both");
      }

      let count = range.1 - range.0 + 1;
      (table, crit_odds) = stage_table(rows, kind, count, &format!("{at}.table ({name})"))?;
   }

   let mut formula_id = NONE8;

   if let Some(formula) = formula {
      let named = ruleset.named_formulas();
      let own = formula.as_text().and_then(|name| named.get(name));

      if kind == CRIT_KIND || own.is_none_or(|own| own.inputs.len() != STAGE_FORMULA_INPUTS) {
         refuse!(
            "{at}.formula ({name}): a named formula of {ruleset_name} with two args (the value and the stage value); \
             the crit stage takes odds instead"
         );
      }

      let formula = formula.as_text().unwrap_or_default();
      let known = formulas.iter().position(|own| own == formula);
      formula_id = known.unwrap_or(formulas.len()) as i64;

      if known.is_none() {
         formulas.push(formula.to_string());
      }
   }

   let label = match (entry.get("label"), stat) {
      (Some(label), _) => texts.text(label, &format!("{at}.label"))?,
      (None, Some((_, stat))) => part(stat, "label").clone(),
      (None, None) => texts.text(&name.into(), &format!("{at}.name"))?,
   };
   Ok(Json::object([
      ("name", name.into()),
      ("label", label),
      ("kind", kind.into()),
      (
         "kind_id",
         STAGE_KINDS
            .iter()
            .position(|own| *own == kind)
            .unwrap_or_default()
            .into(),
      ),
      ("stat", stat.map_or(NONE8, |(stat, _)| stat as i64).into()),
      ("range", pair(range)),
      ("table", table),
      ("odds", crit_odds),
      ("formula", formula.cloned().unwrap_or_default()),
      ("formula_id", formula_id.into()),
   ]))
}

/// The stage of a kind.
pub fn stage_of_kind(stages: &[Json], kind: &str) -> Option<usize> {
   stages.iter().position(|stage| stage.text("kind") == Some(kind))
}

/// The first stat stage, when every stat stage has its range and table.
fn shared_stat_stage(stages: &[Json]) -> Option<usize> {
   let first = stage_of_kind(stages, STAT_KIND)?;
   let own = |stage: &Json| ["range", "table", "formula"].map(|key| part(stage, key).clone());
   let wanted = own(&stages[first]);
   let mut staged = stages
      .iter()
      .filter(|stage| stage.text("kind") == Some(STAT_KIND));
   staged.all(|stage| own(stage) == wanted).then_some(first)
}

/// The stages as the ruleset's pipelines read them.
pub struct BattleStages {
   /// Every stage.
   pub stages: Vec<StageValues>,
   /// The stage every stat stage equals.
   pub stat: Option<usize>,
   /// The accuracy stage.
   pub accuracy: Option<usize>,
   /// The evasion stage.
   pub evasion: Option<usize>,
   /// The stage of critical hits, when it has odds.
   pub crit: Option<usize>,
}

/// The stages as the ruleset's pipelines read them.
pub fn battle_stages(stages: &[Json]) -> BattleStages {
   let rows = |rows: &Json| {
      rows
         .as_array()
         .map(|rows| rows.iter().map(pair_of).collect::<Vec<_>>())
   };
   BattleStages {
      stages: stages
         .iter()
         .map(|stage| StageValues {
            kind: stage.text("kind").unwrap_or_default().to_string(),
            range: pair_of(part(stage, "range")),
            table: rows(part(stage, "table")),
            odds: rows(part(stage, "odds")),
            formula: stage.text("formula").map(str::to_string),
         })
         .collect(),
      stat: shared_stat_stage(stages),
      accuracy: stage_of_kind(stages, "accuracy"),
      evasion: stage_of_kind(stages, "evasion"),
      crit: stage_of_kind(stages, CRIT_KIND).filter(|&stage| stages[stage].given("odds").is_some()),
   }
}

/// The number of a stat.
pub fn stat_index(stats: &[Json], name: Option<&Json>) -> Option<usize> {
   position(&names_of(stats), name)
}

/// The stats besides the one that is a pool.
fn usable_stats(stats: &[Json]) -> Vec<&str> {
   let usable = stats.iter().filter(|stat| !is_true(stat, "pool"));
   usable.map(name_of).collect()
}

/// Compiles the move categories.
pub fn compile_categories(entries: &[Json], stats: &[Json], at: &str) -> Outcome<Vec<Json>> {
   let usable = usable_stats(stats);
   let mut categories = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}: categories[{index}] ({})", name_of(entry));
      check_keys(entry, &CATEGORY_KEYS, &place)?;

      if entry.has("offense") != entry.has("defense") {
         refuse!("{place}: a damaging category names both offense and defense (neither: non-damaging)");
      }

      let mut category = JsonObject::new();

      for key in ["offense", "defense"] {
         let stat = match entry.get(key) {
            None => NONE8,
            given if position(&usable, given).is_some() => {
               stat_index(stats, given).map_or(NONE8, |stat| stat as i64)
            }
            Some(_) => refuse!(
               "{place}.{key}: one of {} (a stat other than the pool stat)",
               usable.join(", ")
            ),
         };
         category.insert(key.to_string(), stat.into());
      }

      let flags = if entry.has("offense") {
         CATEGORY_DAMAGING
      } else {
         0
      };
      category.insert("flags".to_string(), flags.into());
      categories.push(Json::Object(category));
   }

   Ok(categories)
}

/// Whether a category's moves do damage.
pub fn is_damaging(categories: &[Json], index: i64) -> bool {
   let category = usize::try_from(index)
      .ok()
      .and_then(|index| categories.get(index));
   category.is_some_and(|category| number(category, "flags") & CATEGORY_DAMAGING != 0)
}

/// The category every type decides, by type.
pub fn compile_category_by_type(
   source: Option<&Json>,
   types: &[Json],
   category_entries: &[Json],
   categories: &[Json],
   at: &str,
   key: &str,
) -> Outcome<Option<Vec<i64>>> {
   let source = match source {
      None | Some(Json::Null) => return Ok(None),
      Some(source) => source,
   };
   let at = format!("{at}: {key}");
   let Some(given) = source.as_object() else {
      refuse!("{at}: an object of type name -> damaging category name");
   };
   let type_names = names_of(types);
   let category_names = names_of(category_entries);
   let unknown = given.keys().filter(|name| !type_names.contains(&name.as_str()));
   let unknown = joined(unknown, "");

   if !unknown.is_empty() {
      refuse!("{at}: unknown type(s) {unknown} (types: {})", plain_names(types));
   }

   let missing: Vec<&str> = type_names
      .iter()
      .copied()
      .filter(|name| !given.contains_key(*name))
      .collect();

   if !missing.is_empty() {
      refuse!(
         "{at}: every type names its category; missing {}",
         missing.join(", ")
      );
   }

   let mut found = Vec::new();

   for name in type_names {
      let wanted = given.get(name);
      let Some(category) = position(&category_names, wanted) else {
         refuse!("{at}.{name}: one of {}", category_names.join(", "));
      };

      if !is_damaging(categories, category as i64) {
         refuse!(
            "{at}.{name}: {} is not a damaging category (one with offense and defense)",
            plain(wanted)
         );
      }

      found.push(category as i64);
   }

   Ok(Some(found))
}

/// The category a hit's type decides, by type: the structure's own table, or the one every type has.
pub fn compile_hit_category_by_type(
   source: Option<&Json>,
   types: &[Json],
   category_entries: &[Json],
   categories: &[Json],
   by_type: Option<&Vec<i64>>,
   at: &str,
) -> Outcome<Option<Vec<i64>>> {
   if source.is_none_or(Json::is_null) {
      return Ok(by_type.cloned());
   }

   if by_type.is_some() {
      refuse!(
         "{at}: {HIT_CATEGORY_KEY}: the structure's {CATEGORY_BY_TYPE_KEY} already decides the category of every type \
          (hit types too); leave one out"
      );
   }

   compile_category_by_type(source, types, category_entries, categories, at, HIT_CATEGORY_KEY)
}

/// Compiles the traits: a percentage per stat each.
pub fn compile_traits(
   entries: &[Json],
   stats: &[Json],
   ruleset: &Ruleset,
   ruleset_name: &str,
   at: &str,
   texts: &Texts,
) -> Outcome<Vec<Json>> {
   let changed: Vec<&str> = stats
      .iter()
      .filter(|stat| is_true(stat, "trait"))
      .map(name_of)
      .collect();
   let mut traits = Vec::new();
   let mut given: Vec<i64> = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}: traits[{index}]");
      check_keys(entry, &TRAIT_KEYS, &place)?;
      let (up, down) = (entry.given("up"), entry.given("down"));
      let mut percents = vec![PERCENT; stats.len()];

      if up.is_some() || down.is_some() {
         let Some([raised, lowered]) = part(entry, "pct").as_array().map(Vec::as_slice) else {
            refuse!(
               "{place}.pct: [raised %, lowered %] (a trait with \"up\" or \"down\" states its percentages)"
            );
         };

         for (key, name, percent) in [("up", up, raised), ("down", down, lowered)] {
            if name.is_none() {
               continue;
            }

            if position(&changed, name).is_none() {
               refuse!(
                  "{place}.{key}: one of {} (a stat with the trait flag)",
                  changed.join(", ")
               );
            }

            let stat = stat_index(stats, name).unwrap_or_default();
            percents[stat] = integer(percent, 1, U8_MAX, &format!("{place}.pct"))?;
         }

         if let Some(stat) = stat_index(stats, up).filter(|_| up == down) {
            percents[stat] = PERCENT;
         }
      }

      let name = texts.text(part(entry, "name"), &format!("{place}.name"))?;
      given.extend(&percents);
      given.push(PERCENT);
      traits.push(Json::object([("name", name), ("pct", Json::array(percents))]));
   }

   let (low, high) = ruleset
      .inputs
      .get("trait_pct")
      .copied()
      .unwrap_or((PERCENT, PERCENT));

   if let Some(percent) = given.iter().find(|percent| !(low..=high).contains(percent)) {
      refuse!("{ruleset_name}: input trait_pct range [{low}, {high}] must include {percent}");
   }

   Ok(traits)
}

impl CompiledBattle {
   /// A creature's stats as the engine computes them, one per stat. The inputs are its genes, its training and its
   /// awakening, with a value for every stat each.
   pub fn preview_stats(
      &self,
      species: &str,
      level: i64,
      inputs: [&[i64]; 3],
      own_trait: Option<&str>,
   ) -> Outcome<Vec<i64>> {
      let Some(species) = self.species.iter().find(|own| name_of(own) == species) else {
         refuse!("no species {}", repr(&species.into()));
      };
      let names = self.names.entries("traits");
      let of_trait = own_trait.and_then(|own| names.iter().position(|name| name.as_text() == Some(own)));
      let percents = of_trait.map_or(&[][..], |index| self.traits[index].entries("pct"));
      let value = |values: &[i64], stat: usize| values.get(stat).copied().unwrap_or(0);
      let [genes, training, awaken] = inputs;
      let stat_value = |(index, stat): (usize, &Json)| {
         let name = plain(stat.get("formula"));
         let Some(formula) = self.ruleset.formula(&name) else {
            refuse!("unknown formula {}", repr(&name.into()));
         };
         let base = species.entries("base").get(index).and_then(Json::as_integer);
         let percent = percents.get(index).and_then(Json::as_integer);
         let values = [
            ("base", base.unwrap_or(0)),
            ("gene", value(genes, index)),
            ("training", value(training, index)),
            ("awaken", value(awaken, index)),
            ("level", level),
            ("trait_pct", percent.unwrap_or(PERCENT)),
         ];
         formula.run(&values.map(|(name, value)| (name.to_string(), value)).into())
      };
      self.stats.iter().enumerate().map(stat_value).collect()
   }
}
