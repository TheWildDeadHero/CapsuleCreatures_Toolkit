//! The stats of a battle. A stat's place is its place in records, so every species' base values move with it; what
//! names a stat follows its new name.

use super::stages::{NewStage, most_stages};
use super::{listed, place_in, set_or_remove, swap};
use crate::battle::formulas::stat_formulas;
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::battle::renames::{REFERENCES_SHOWN, Renaming, records_of, rename_key, shown_name};
use crate::battle::structure::species_fields::per_owner;
use crate::compilers::battle::common::is_lower_name;
use crate::compilers::battle::growth::STAT_PREFIX;
use crate::compilers::battle::layout::per_stat_roles;
use crate::compilers::battle::limits::platform_limits;
use crate::error::Outcome;
use crate::json::{Json, format_ascii, plain, repr_text};
use crate::refuse;
use crate::scripts::battle_names::{behind_record, rename_words};

/// The structure's key of the stats.
pub const STATS_KEY: &str = "stats";

/// The switches of a stat, in the order lists show them.
pub const FLAGS: [&str; 5] = [POOL, ORDER, ODDS, STAGE, TRAIT];

/// What can be set of a stat besides its name.
pub const STAT_FIELDS: [&str; 9] = ["label", FORMULA, POOL, ORDER, ODDS, STAGE, TRAIT, TRANSFER, SHORT];

/// The switch of the stat hit points are.
pub const POOL: &str = "pool";

/// The switch of the stat that decides the order of turns.
pub const ORDER: &str = "order";

/// The switch of the stat the odds of effects are made with.
pub const ODDS: &str = "odds";

/// Whether a stat has a stage.
pub const STAGE: &str = "stage";

/// Whether traits change a stat.
pub const TRAIT: &str = "trait";

/// The key of a stat's formula.
const FORMULA: &str = "formula";

/// The key of the name a stat has in other games.
const TRANSFER: &str = "transfer";

/// The key of a stat's short name, in the data only editors read.
const SHORT: &str = "short";

/// The key of the data only editors read.
const EDITOR_KEY: &str = "editor";

/// The switches one stat has and only one.
const ONE_OF: [&str; 2] = [POOL, ORDER];

/// The structure's key of what training gives.
const TRAINING_KEY: &str = "training";

/// What edits of effect logic are called when they follow a stat's name.
const RENAME_LABEL: &str = "Rename";

/// A stat with its defaults filled in.
#[derive(Clone, Debug, PartialEq)]
pub struct StatRow {
   /// Its name.
   pub name: String,
   /// What the game calls it.
   pub label: Json,
   /// Its formula.
   pub formula: Option<String>,
   /// Whether hit points are this stat.
   pub is_pool: bool,
   /// Whether it decides the order of turns.
   pub is_order: bool,
   /// Whether the odds of effects are made with it.
   pub is_odds: bool,
   /// Whether traits change it.
   pub has_trait: bool,
   /// The place of its stage, if it has one.
   pub stage: Option<usize>,
   /// The name other games find it by.
   pub transfer: String,
   /// Its short name in tables.
   pub short: Option<String>,
}

impl StatRow {
   /// Whether it has one of [`FLAGS`].
   pub fn has(&self, flag: &str) -> bool {
      match flag {
         POOL => self.is_pool,
         ORDER => self.is_order,
         ODDS => self.is_odds,
         STAGE => self.stage.is_some(),
         TRAIT => self.has_trait,
         _ => false,
      }
   }

   /// The stat in a line.
   fn line(&self, index: usize) -> String {
      let flags: Vec<&str> = FLAGS.into_iter().filter(|flag| self.has(flag)).collect();
      let flags = if flags.is_empty() {
         "no flags".to_string()
      } else {
         flags.join(", ")
      };
      let mut more = Vec::new();

      if self.transfer != self.name {
         more.push(format!("transfer {}", self.transfer));
      }

      if let Some(short) = self.short.as_ref().filter(|short| !short.is_empty()) {
         more.push(format!("short {short}"));
      }

      let more = if more.is_empty() {
         String::new()
      } else {
         format!(" ({})", more.join(", "))
      };
      format!(
         "{index} {}: {} formula {} [{flags}]{more}",
         self.name,
         format_ascii(&self.label),
         self.formula.as_deref().unwrap_or("None")
      )
   }
}

/// What a new stat is made with.
#[derive(Clone, Debug, Default)]
pub struct NewStat<'a> {
   /// Its name.
   pub name: &'a str,
   /// What the game calls it; else its name.
   pub label: Option<&'a str>,
   /// Its formula; else the one of the first stat that is not hit points.
   pub formula: Option<&'a str>,
   /// Its place, or the end.
   pub index: Option<i64>,
   /// The base value every species gets.
   pub base: i64,
   /// Its switches, by the names of [`FLAGS`].
   pub flags: Vec<(&'a str, bool)>,
}

fn is_on(stat: &Json, flag: &str) -> bool {
   stat.get(flag).and_then(Json::as_bool) == Some(true)
}

/// The name other games find a stat by.
fn transfer_of(stat: &Json) -> String {
   stat.get(TRANSFER).map_or_else(|| shown_name(stat), plain)
}

/// Takes a switch off every stat but the one at a place.
fn take_flag(stats: &mut [Json], flag: &str, keep: usize) {
   for (index, stat) in stats.iter_mut().enumerate() {
      if index != keep {
         stat.remove(flag);
      }
   }
}

/// Runs a change on the base values of every species, and of every form with its own.
fn each_base(battle: &mut Json, mut change: impl FnMut(&mut Vec<Json>)) {
   for species in records_of(battle, Kind::Species.key()) {
      change(species.list_or_new("base"));

      for form in records_of(species, "forms") {
         form.list_mut("base").map(&mut change);
      }
   }
}

/// A stat in the expressions of the structure.
fn follow_words(structure: &mut Json, renaming: &mut Renaming<'_>) {
   let words = |name: &str| {
      let roles = per_stat_roles().map(|role| format!("{role}.{name}"));
      let mut words: Vec<String> = roles.collect();
      words.push(format!("{STAT_PREFIX}{name}"));
      words
   };
   let old = words(renaming.old);
   let new = words(renaming.new.unwrap_or(renaming.old));
   let rename = |own: &str| {
      let at = old.iter().position(|word| word == own)?;
      Some(new[at].clone())
   };
   renaming.found.extend(rename_words(structure, |word, place| {
      behind_record(word, place.records, rename)
   }));
}

/// A stat in the move categories, the traits and the resources, then in expressions.
fn follow_stat(battle: &mut Json, structure: &mut Json, renaming: &mut Renaming<'_>) {
   for category in records_of(structure, Kind::Categories.key()) {
      let place = format!("category {}", shown_name(category));

      for key in ["offense", "defense"] {
         renaming.key(category, key, || place.clone());
      }
   }

   for own_trait in records_of(battle, Kind::Traits.key()) {
      let place = format!("trait {}", shown_name(own_trait));

      for key in ["up", "down"] {
         renaming.key(own_trait, key, || place.clone());
      }
   }

   for resource in records_of(structure, "resources") {
      let place = format!("resource {}", shown_name(resource));
      renaming.key(resource, "stat", || place);
   }

   follow_words(structure, renaming);
}

impl BattleProject {
   /// The stats with their defaults, in record order.
   pub fn stat_rows(&self) -> Vec<StatRow> {
      let stages = self.stages();
      let stats = self.list(STATS_KEY);
      let row = |stat: &Json| {
         let name = shown_name(stat);
         let is_pool = is_on(stat, POOL);
         let short = stat.get(EDITOR_KEY).and_then(|editor| editor.text(SHORT));
         StatRow {
            label: stat
               .get("label")
               .or(stat.get("name"))
               .cloned()
               .unwrap_or_default(),
            formula: stat.given(FORMULA).map(plain),
            is_pool,
            is_order: is_on(stat, ORDER),
            is_odds: is_on(stat, ODDS),
            has_trait: stat
               .get(TRAIT)
               .map_or(!is_pool, |own| own.as_bool() == Some(true)),
            stage: stages
               .iter()
               .rposition(|stage| stage.stat.as_ref() == Some(&name)),
            transfer: transfer_of(stat),
            short: short.map(str::to_string),
            name,
         }
      };
      let stats = stats.iter().filter(|stat| stat.as_object().is_some());
      stats.map(row).collect()
   }

   fn stat_place(&self, name: &str) -> Outcome<usize> {
      let stats = self.list(STATS_KEY);

      match stats.iter().position(|stat| stat.text("name") == Some(name)) {
         Some(index) => Ok(index),
         None => refuse!(
            "no stat {} (stats: {})",
            repr_text(name),
            listed(&self.stat_keys())
         ),
      }
   }

   /// The stat other games find by a name, besides one.
   fn stat_with_transfer(&self, transfer: &str, besides: Option<&str>) -> Option<String> {
      let stats = self.list(STATS_KEY);
      let mut others = stats
         .iter()
         .filter(|stat| stat.as_object().is_some() && stat.text("name") != besides);
      others.find(|stat| transfer_of(stat) == transfer).map(shown_name)
   }

   fn checked_stat_name(&self, name: &str, current: Option<&str>) -> Outcome<String> {
      let own = name.trim();

      if !is_lower_name(own) {
         refuse!("a stat name is a lower-case identifier (got {})", repr_text(name));
      }

      if Some(own) != current && self.stat_keys().iter().any(|known| known == own) {
         refuse!("there is already a stat {}", repr_text(own));
      }

      let holder = match current {
         None => self.stat_with_transfer(own, None),
         Some(_) => None,
      };

      if let Some(holder) = holder.map(|holder| repr_text(&holder)) {
         refuse!(
            "{} is the transfer key of the stat {holder} (transfers find that stat by it): pick another name, or \
             change {holder}'s transfer key first",
            repr_text(own)
         );
      }

      Ok(own.to_string())
   }

   /// How many stats each platform takes at most.
   pub fn stat_budget(&self, targets: &[String]) -> Outcome<Vec<(String, i64)>> {
      let most = |target: &String| Ok((target.clone(), platform_limits(Some(target))?.stats));
      targets.iter().map(most).collect()
   }

   /// What the platforms do not take of the stats and their stages.
   pub fn stat_limit_problems(&self, targets: &[String]) -> Outcome<Vec<String>> {
      let count = self.stat_rows().len() as i64;
      let stages = self.stages().len() as i64;
      let mut found = Vec::new();

      for (target, most) in self.stat_budget(targets)? {
         if count > most {
            found.push(format!(
               "{target}: {count} stats, the engine takes at most {most}"
            ));
         }

         let most = most_stages(std::slice::from_ref(&target))?;

         if stages > most {
            found.push(format!(
               "{target}: {stages} stages, the engine takes at most {most}"
            ));
         }
      }

      Ok(found)
   }

   /// The lists of effect logic a stat's name is from: with the one of the stages while its stage has its name.
   fn stat_lists(&self, name: &str) -> Vec<&'static str> {
      let is_shared = self.stat_stage_name(name).as_deref() == Some(name);
      let stages = is_shared.then_some("stages");
      [STATS_KEY].into_iter().chain(stages).collect()
   }

   /// What names a stat. With a new name it is changed too, inside a step of the battle.
   pub fn stat_references(&self, name: &str, new: Option<&str>) -> Outcome<Vec<String>> {
      let lists = self.stat_lists(name);
      let mut found = self.with_both(new.is_some(), |battle, structure| {
         let mut renaming = Renaming {
            old: name,
            new,
            found: Vec::new(),
         };
         follow_stat(battle, structure, &mut renaming);
         renaming.found
      });
      let logic = self.logic_references(&lists, name, new, RENAME_LABEL)?;
      found.extend(per_owner(&logic));
      Ok(found)
   }

   fn check_stat_formula(&self, formula: &str) -> Outcome<()> {
      let known = stat_formulas(&self.ruleset().data());

      if !known.is_empty() && !known.iter().any(|own| own == formula) {
         refuse!(
            "no stat formula {} in the ruleset (stat formulas: {})",
            repr_text(formula),
            known.join(", ")
         );
      }

      Ok(())
   }

   fn add_stage_of(&self, stat: &str, targets: &[String]) -> Outcome<()> {
      let stage = NewStage {
         kind: "stat",
         stat: Some(stat),
         index: Some(self.stat_stage_index() as i64),
         ..NewStage::default()
      };
      self.add_stage(&stage, targets).map(drop)
   }

   /// Adds a stat, inside a step of the battle; every species gets a base value for it. It gets a stage unless its
   /// switches say otherwise or it is hit points. `targets` limit how many stats there can be. Gives its place.
   pub fn add_stat(&self, new: &NewStat<'_>, targets: &[String]) -> Outcome<usize> {
      let name = self.checked_stat_name(new.name, None)?;
      let limits = self.stat_budget(targets)?;
      let most = limits.iter().map(|(_, most)| *most).min().unwrap_or_default();
      let count = self.list(STATS_KEY).len();

      if count as i64 >= most {
         refuse!("at most {most} stats on {}", targets.join(", "));
      }

      let formula = match new.formula {
         Some(formula) => {
            self.check_stat_formula(formula)?;
            formula.to_string()
         }
         None => {
            let rows = self.stat_rows();
            let usual = rows.iter().find(|row| !row.is_pool).or(rows.first());

            match usual.and_then(|row| row.formula.clone()) {
               Some(formula) => formula,
               None => refuse!("name the stat's formula (a stat formula of the ruleset)"),
            }
         }
      };
      let label = new.label.map(str::trim).filter(|label| !label.is_empty());
      let mut stat = Json::object([
         ("name", name.as_str().into()),
         ("label", label.unwrap_or(&name).into()),
         (FORMULA, formula.into()),
      ]);
      let flag = |flag: &str| new.flags.iter().find(|(own, _)| *own == flag).map(|(_, on)| *on);

      for (flag, on) in new.flags.iter().filter(|(flag, _)| *flag != STAGE) {
         if *on || *flag != ODDS {
            stat.set(flag, *on);
         }
      }

      let is_pool = flag(POOL) == Some(true);
      let has_stage = flag(STAGE).unwrap_or(!is_pool);

      if has_stage && is_pool {
         refuse!("the pool stat has no stage");
      }

      let at = place_in(count, new.index);
      self.amend(STATS_KEY, |data| {
         let stats = data.list_or_new(STATS_KEY);
         stats.insert(at, stat);

         for own in [POOL, ORDER, ODDS] {
            if flag(own) == Some(true) {
               take_flag(stats, own, at);
            }
         }
      });
      self.amend(Kind::Species.key(), |battle| {
         each_base(battle, |base| base.insert(at.min(base.len()), new.base.into()));
      });

      if has_stage {
         self.add_stage_of(&name, targets)?;
      }

      Ok(at)
   }

   /// Removes a stat with its base values and its stage, inside a step of the battle. Traits no longer change it;
   /// nothing else may name it.
   pub fn remove_stat(&self, name: &str) -> Outcome<()> {
      let place = self.stat_place(name)?;
      let stat = self.list(STATS_KEY)[place].clone();

      if let Some(flag) = ONE_OF.into_iter().find(|flag| is_on(&stat, flag)) {
         refuse!("{name} is the {flag} stat: make another stat the {flag} stat first");
      }

      let mut users = self.stat_references(name, None)?;
      users.retain(|user| !user.starts_with("trait "));

      if !users.is_empty() {
         users.sort();
         users.dedup();
         users.truncate(REFERENCES_SHOWN);
         refuse!("stat {} is still used by: {}", repr_text(name), users.join(", "));
      }

      let before = self.ruleset_problem();
      self.amend(Kind::Traits.key(), |battle| {
         for own_trait in records_of(battle, Kind::Traits.key()) {
            for key in ["up", "down"] {
               if own_trait.text(key) == Some(name) {
                  own_trait.remove(key);
               }
            }
         }
      });
      self.amend(Kind::Species.key(), |battle| {
         each_base(battle, |base| {
            if place < base.len() {
               base.remove(place);
            }
         });
      });
      self.amend(TRAINING_KEY, |structure| {
         let yields = structure
            .get_mut(TRAINING_KEY)
            .and_then(|training| training.get_mut("yields"));

         if let Some(yields) = yields {
            yields.remove(name);
         }
      });
      self.drop_stat_stage(name);
      self.drop_stat_from_transfer(name);
      self.amend(STATS_KEY, |data| data.list_or_new(STATS_KEY).remove(place));
      self.check_ruleset_kept(&format!("stat {}", repr_text(name)), before.as_deref())
   }

   /// Moves a stat up or down with its base values, inside a step of the battle. Tells whether there was room.
   pub fn move_stat(&self, name: &str, distance: isize) -> Outcome<bool> {
      let from = self.stat_place(name)?;
      let count = self.list(STATS_KEY).len();
      let Some(to) = super::moved_place(from, distance, count) else {
         return Ok(false);
      };
      self.amend(STATS_KEY, |data| swap(data.list_or_new(STATS_KEY), from, to));
      self.amend(Kind::Species.key(), |battle| {
         each_base(battle, |base| swap(base, from, to));
      });
      Ok(true)
   }

   /// Renames a stat and what names it, inside a step of the battle. Other games still find it by its old name. Gives
   /// how many places followed.
   pub fn rename_stat(&self, old: &str, new: &str) -> Outcome<usize> {
      let place = self.stat_place(old)?;
      let new = self.checked_stat_name(new, Some(old))?;

      if new == old {
         return Ok(0);
      }

      let mut count = self.stat_references(old, Some(&new))?.len();
      let has_yield = self.amend(TRAINING_KEY, |structure| {
         let yields = structure
            .get_mut(TRAINING_KEY)
            .and_then(|training| training.get_mut("yields"));
         rename_key(yields, old, Some(&new))
      });
      count += usize::from(has_yield);
      self.follow_stat_in_stages(old, &new);
      self.rename_stat_in_transfer(old, &new);
      self.amend(STATS_KEY, |data| {
         let stat = &mut data.list_or_new(STATS_KEY)[place];
         stat.set("name", new.as_str());

         if !stat.has(TRANSFER) {
            stat.set(TRANSFER, old);
         }

         if stat.text(TRANSFER) == Some(&new) {
            stat.remove(TRANSFER);
         }
      });
      Ok(count)
   }

   /// Sets one of [`STAT_FIELDS`], inside a step of the battle; null puts the usual value back. A switch only one stat
   /// has is taken off the others.
   pub fn set_stat(&self, name: &str, field: &str, value: &Json) -> Outcome<()> {
      let place = self.stat_place(name)?;

      if !STAT_FIELDS.contains(&field) {
         refuse!(
            "unknown stat property {} (properties: {}; the name: rename)",
            repr_text(field),
            STAT_FIELDS.join(", ")
         );
      }

      if FLAGS.contains(&field) {
         let on = value.as_bool();

         if on.is_none() && !value.is_null() {
            refuse!("{field}: true or false");
         }

         return match field {
            STAGE => self.set_stat_stage(name, place, on),
            _ => self.set_stat_flag(name, place, field, on),
         };
      }

      let text = value.as_text().map(str::trim).filter(|text| !text.is_empty());

      if text.is_none() && !value.is_null() {
         refuse!("{field}: a non-empty text");
      }

      match (field, text) {
         (FORMULA, None) => refuse!("a stat always names its formula"),
         (FORMULA, Some(formula)) => self.check_stat_formula(formula)?,
         (TRANSFER, _) => {
            let wanted = text.unwrap_or(name);

            if let Some(holder) = self.stat_with_transfer(wanted, Some(name)) {
               refuse!(
                  "the transfer key {} is the stat {}'s already (each stat needs its own key)",
                  repr_text(wanted),
                  repr_text(&holder)
               );
            }
         }
         _ => {}
      }

      self.amend(STATS_KEY, |data| {
         let stat = &mut data.list_or_new(STATS_KEY)[place];
         let text = text.map(Json::from);

         if field != SHORT {
            set_or_remove(stat, field, text);
            return;
         }

         let given = stat.get(EDITOR_KEY).filter(|editor| editor.as_object().is_some());
         let mut editor = given.cloned().unwrap_or_else(|| Json::object([]));
         set_or_remove(&mut editor, SHORT, text);
         let is_empty = editor.as_object().is_none_or(|editor| editor.is_empty());
         set_or_remove(stat, EDITOR_KEY, (!is_empty).then_some(editor));
      });
      Ok(())
   }

   fn set_stat_flag(&self, name: &str, place: usize, flag: &str, on: Option<bool>) -> Outcome<()> {
      let is_one = ONE_OF.contains(&flag);

      if flag == POOL && on == Some(true) && self.stat_stage_name(name).is_some() {
         refuse!("{name} has a stage, and the pool stat has none: take its stage off first");
      }

      if is_one && on != Some(true) && is_on(&self.list(STATS_KEY)[place], flag) {
         refuse!("{name} is the {flag} stat: set {flag} on another stat instead");
      }

      self.amend(STATS_KEY, |data| {
         let stats = data.list_or_new(STATS_KEY);
         let on = on.filter(|on| *on || flag != ODDS);
         set_or_remove(&mut stats[place], flag, on.map(Json::from));

         if on == Some(true) && flag != TRAIT {
            take_flag(stats, flag, place);
         }
      });
      Ok(())
   }

   /// Gives a stat a stage or takes it off; every stat but hit points usually has one.
   fn set_stat_stage(&self, name: &str, place: usize, on: Option<bool>) -> Outcome<()> {
      let is_pool = is_on(&self.list(STATS_KEY)[place], POOL);

      match (on.unwrap_or(!is_pool), self.stat_stage_name(name)) {
         (true, None) if is_pool => refuse!("{name} is the pool stat, which has no stage"),
         (true, None) => self.add_stage_of(name, &self.targets()?),
         (false, Some(stage)) => self.remove_stage(&stage),
         _ => Ok(()),
      }
   }

   /// The stats in lines, then how many each platform takes.
   pub fn stat_lines(&self, targets: &[String]) -> Outcome<Vec<String>> {
      let rows = self.stat_rows();
      let mut lines: Vec<String> = rows
         .iter()
         .enumerate()
         .map(|(index, row)| row.line(index))
         .collect();
      let used = self.list(STATS_KEY).len();
      let budget = self.stat_budget(targets)?.into_iter();
      lines.extend(budget.map(|(target, most)| format!("{used}/{most} {target}")));
      Ok(lines)
   }
}
