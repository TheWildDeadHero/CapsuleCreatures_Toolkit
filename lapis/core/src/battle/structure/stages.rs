//! The stages: numbers of a battler that moves raise and lower, each scaling a stat, the accuracy, the evasion or the
//! odds of critical hits.

use super::species_fields::per_owner;
use super::{PLACE, listed, moved_place, place_in, swap};
use crate::battle::formulas::named_formulas;
use crate::battle::game_files::DEFAULT_TARGETS;
use crate::battle::project::BattleProject;
use crate::battle::renames::REFERENCES_SHOWN;
use crate::compilers::battle::common::{PERCENT, is_lower_name, pair, pair_of};
use crate::compilers::battle::limits::platform_limits;
use crate::compilers::battle::stats::{SINGLE_STAGE_KINDS, STAGE_KINDS};
use crate::compilers::ruleset::contract::STAGE_LIMIT;
use crate::compilers::ruleset::stage_value;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr, repr_text};
use crate::refuse;

/// The structure's key of the stages.
pub const STAGES_KEY: &str = "stages";

/// The fields of a stage that can be set.
pub const STAGE_FIELDS: [&str; 5] = [LABEL_KEY, STAT_KEY, RANGE_KEY, TABLE_KEY, FORMULA_KEY];

const NAME_KEY: &str = "name";
const KIND_KEY: &str = "kind";
const LABEL_KEY: &str = "label";
const STAT_KEY: &str = "stat";
const RANGE_KEY: &str = "range";
const TABLE_KEY: &str = "table";
const FORMULA_KEY: &str = "formula";

/// The kind of a stat's stage.
pub const STAT_KIND: &str = STAGE_KINDS[0];

/// The kind of the stage of critical hits: its table holds odds.
pub const CRIT_KIND: &str = STAGE_KINDS[3];

/// The range of a new stage, and that of a new stage of critical hits.
const NEW_RANGE: (i64, i64) = (-6, 6);
const NEW_CRIT_RANGE: (i64, i64) = (0, 4);

/// Numbers of a multiplier, of odds and of a range, and the arguments of a stage's formula.
const PAIR: usize = 2;

/// Odds that never come true.
const NEVER: &str = "0/1";

/// The value a preview scales.
pub const PREVIEW_VALUE: i64 = 100;

/// How a stage scales.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageMode {
   /// By an entry for each of its values.
   Table,
   /// By a formula of the ruleset.
   Formula,
   /// Not at all.
   Nothing,
}

impl StageMode {
   /// Every way.
   pub const ALL: [Self; 3] = [Self::Table, Self::Formula, Self::Nothing];

   /// The words for [`StageMode::ALL`].
   pub const WORDS: [&'static str; 3] = ["table", "formula", "none"];

   /// Its word.
   pub fn word(self) -> &'static str {
      Self::WORDS[self as usize]
   }

   /// The way of a word.
   pub fn of(word: &str) -> Outcome<Self> {
      match Self::ALL.into_iter().find(|mode| mode.word() == word) {
         Some(mode) => Ok(mode),
         None => refuse!(
            "a stage scales by one of {} (got {})",
            Self::WORDS.join(", "),
            repr_text(word)
         ),
      }
   }

   fn of_entry(entry: &Json) -> Self {
      if entry.has(TABLE_KEY) {
         Self::Table
      } else if entry.given(FORMULA_KEY).is_some() {
         Self::Formula
      } else {
         Self::Nothing
      }
   }
}

/// A stage.
#[derive(Clone, Debug, PartialEq)]
pub struct StageRow {
   /// Its name.
   pub name: String,
   /// What it scales.
   pub kind: String,
   /// The stat of a stat's stage.
   pub stat: Option<String>,
   /// What the game calls it.
   pub label: String,
   /// Whether the battle writes the label.
   pub is_labelled: bool,
   /// Its lowest and highest value.
   pub range: Option<(i64, i64)>,
   /// How it scales.
   pub mode: StageMode,
   /// The entries of its table.
   pub table: Option<Json>,
   /// Its formula.
   pub formula: Option<String>,
}

/// What a new stage is made with.
#[derive(Clone, Debug, Default)]
pub struct NewStage<'a> {
   /// What it scales.
   pub kind: &'a str,
   /// Its name; else its stat's, or the kind's.
   pub name: Option<&'a str>,
   /// The stat of a stat's stage.
   pub stat: Option<&'a str>,
   /// Its lowest and highest value.
   pub range: Option<[i64; 2]>,
   /// Its place, or the end.
   pub index: Option<i64>,
   /// What the game calls it.
   pub label: Option<&'a str>,
}

/// What a stage does at one of its values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StagePreview {
   /// The value.
   pub value: i64,
   /// The multiplier, the odds or the formula.
   pub how: String,
   /// The scaled number, or the odds in percent.
   pub result: String,
}

/// What a stage scales, as the engine reads it.
fn kind_of(entry: &Json) -> Option<&str> {
   if entry.has(KIND_KEY) {
      entry.text(KIND_KEY)
   } else {
      entry.has(STAT_KEY).then_some(STAT_KIND)
   }
}

/// A stage's name, as the engine reads it.
fn name_of(entry: &Json) -> Option<&str> {
   if entry.has(NAME_KEY) {
      entry.text(NAME_KEY)
   } else {
      entry.text(STAT_KEY).filter(|_| kind_of(entry) == Some(STAT_KIND))
   }
}

/// The range a new stage of a kind starts with.
pub fn new_range(kind: &str) -> (i64, i64) {
   if kind == CRIT_KIND {
      NEW_CRIT_RANGE
   } else {
      NEW_RANGE
   }
}

/// The most stages on every one of some platforms: one of each single kind and one per stat but the pool's.
pub fn most_stages(targets: &[String]) -> Outcome<i64> {
   let mut stats = i64::MAX;

   for target in targets {
      stats = stats.min(platform_limits(Some(target))?.stats);
   }

   Ok(SINGLE_STAGE_KINDS.len() as i64 + stats - 1)
}

/// The numbers of "3/2".
fn fraction(text: &str) -> Option<(i64, i64)> {
   let (above, below) = text.split_once('/')?;
   let number = |text: &str| {
      let digits = text.trim();
      let is_number = !digits.is_empty() && digits.chars().all(|letter| letter.is_ascii_digit());
      is_number.then(|| digits.parse().ok()).flatten()
   };
   Some((number(above)?, number(below)?))
}

/// The two whole numbers of a list.
fn whole_pair(value: &Json) -> Option<(i64, i64)> {
   let numbers = value.as_array().filter(|numbers| numbers.len() == PAIR)?;
   Some((numbers[0].as_integer()?, numbers[1].as_integer()?))
}

/// An entry of a table as the structure keeps it.
fn table_entry(value: &Json, kind: Option<&str>) -> Outcome<Json> {
   let numbers = match value.as_text() {
      Some(text) => fraction(text),
      None => whole_pair(value),
   };

   if kind == Some(CRIT_KIND) {
      return match numbers.filter(|(chance, out_of)| *out_of >= 1 && chance <= out_of) {
         Some((chance, out_of)) => Ok(format!("{chance}/{out_of}").into()),
         None => refuse!(
            "crit odds are n/m with 0 <= n <= m and m >= 1 (got {})",
            repr(value)
         ),
      };
   }

   match numbers.filter(|(above, below)| *above >= 1 && *below >= 1) {
      Some(numbers) => Ok(pair(numbers)),
      None => refuse!(
         "a stage multiplier is num/den with both at least 1 (got {})",
         repr(value)
      ),
   }
}

/// An entry of a table as text.
pub fn entry_text(value: &Json) -> String {
   match value.as_array().map(Vec::as_slice) {
      Some([above, below]) => format!("{}/{}", plain(above), plain(below)),
      _ => plain(value),
   }
}

/// A new entry of a table: it changes nothing, or never comes true.
fn new_table_entry(kind: Option<&str>) -> Json {
   if kind == Some(CRIT_KIND) {
      NEVER.into()
   } else {
      pair((1, 1))
   }
}

fn new_table(kind: Option<&str>, (lowest, highest): (i64, i64)) -> Json {
   Json::array((lowest..=highest).map(|_| new_table_entry(kind)))
}

/// A range as the engine takes it.
fn checked_range(value: &Json) -> Outcome<(i64, i64)> {
   let fits = |(lowest, highest): &(i64, i64)| {
      (-STAGE_LIMIT..=0).contains(lowest) && (0..=STAGE_LIMIT).contains(highest)
   };

   match whole_pair(value).filter(fits) {
      Some(range) => Ok(range),
      None => refuse!(
         "a stage range is [lo, hi] with -{STAGE_LIMIT} <= lo <= 0 <= hi <= {STAGE_LIMIT} (got {})",
         repr(value)
      ),
   }
}

fn range_of(entry: &Json) -> Outcome<(i64, i64)> {
   checked_range(entry.get(RANGE_KEY).unwrap_or(&Json::Null))
}

/// Writes a stage's name before its other keys; a stat's stage named as its stat needs none.
fn put_name(entry: &mut Json, name: &str) {
   if kind_of(entry) == Some(STAT_KIND) && entry.text(STAT_KEY) == Some(name) {
      entry.remove(NAME_KEY);
      return;
   }

   entry.remove(NAME_KEY);
   let mut named = Json::object([(NAME_KEY, name.into())]);

   for (key, value) in entry.as_object().into_iter().flatten() {
      named.set(key, value.clone());
   }

   *entry = named;
}

/// Fits a table to a new range: what is in both stays.
fn fit_table(entry: &mut Json, (lowest, highest): (i64, i64)) {
   let kind = Some(kind_of(entry).unwrap_or(STAT_KIND).to_string());
   let kind = kind.as_deref();
   let given = entry.get(RANGE_KEY).and_then(Json::as_array);
   let first = given.map_or(lowest, |range| {
      range.first().and_then(Json::as_integer).unwrap_or(lowest)
   });
   let old = entry.entries(TABLE_KEY);
   let at = |value: i64| {
      let own = usize::try_from(value - first)
         .ok()
         .and_then(|place| old.get(place));
      own.cloned().unwrap_or_else(|| new_table_entry(kind))
   };
   let table = Json::array((lowest..=highest).map(at));
   entry.set(TABLE_KEY, table);
}

fn set_mode_of(entry: &mut Json, mode: StageMode, formula: &str) -> Outcome<()> {
   match mode {
      StageMode::Table => {
         if !entry.has(TABLE_KEY) {
            let table = new_table(kind_of(entry), range_of(entry)?);
            entry.set(TABLE_KEY, table);
         }

         entry.remove(FORMULA_KEY);
      }
      StageMode::Formula => {
         entry.remove(TABLE_KEY);
         entry.set(FORMULA_KEY, formula);
      }
      StageMode::Nothing => {
         entry.remove(TABLE_KEY);
         entry.remove(FORMULA_KEY);
      }
   }

   Ok(())
}

impl StageRow {
   fn line(&self, index: usize) -> String {
      let range = self.range.map_or("no range".to_string(), |(lowest, highest)| {
         format!("[{lowest}, {highest}]")
      });
      let stat = self
         .stat
         .as_ref()
         .map_or(String::new(), |stat| format!(" of {stat}"));
      let how = match self.mode {
         StageMode::Table => {
            let entries = self.table.as_ref().and_then(Json::as_array).into_iter().flatten();
            let entries: Vec<String> = entries.map(entry_text).collect();
            format!("table {}", entries.join(" "))
         }
         StageMode::Formula => format!("formula {}", self.formula.as_deref().unwrap_or("None")),
         StageMode::Nothing => "x1".to_string(),
      };
      format!(
         "{index} {}: {}{stat}, label {}, range {range}, {how}",
         self.name,
         self.kind,
         repr_text(&self.label)
      )
   }
}

impl BattleProject {
   /// The names of the stages.
   pub fn stage_names(&self) -> Vec<String> {
      let stages = self.list(STAGES_KEY);
      stages.iter().filter_map(name_of).map(str::to_string).collect()
   }

   fn stat_label(&self, stat: &str) -> Option<String> {
      let stats = self.list("stats");
      let own = stats.iter().find(|own| own.text(NAME_KEY) == Some(stat))?;
      Some(own.text(LABEL_KEY).unwrap_or(stat).to_string())
   }

   /// The stages, in the order of their numbers.
   pub fn stages(&self) -> Vec<StageRow> {
      let row = |entry: &Json| {
         let kind = kind_of(entry);
         let name = name_of(entry).unwrap_or("None").to_string();
         let stat = entry.get(STAT_KEY).filter(|_| kind == Some(STAT_KIND)).map(plain);
         let given = entry.given(LABEL_KEY).map(plain);
         let label = given.or_else(|| self.stat_label(stat.as_deref()?));
         StageRow {
            kind: kind.unwrap_or("None").to_string(),
            label: label.unwrap_or_else(|| name.clone()),
            is_labelled: entry.has(LABEL_KEY),
            range: entry.get(RANGE_KEY).and_then(whole_pair),
            mode: StageMode::of_entry(entry),
            table: entry.get(TABLE_KEY).cloned(),
            formula: entry.given(FORMULA_KEY).map(plain),
            name,
            stat,
         }
      };
      let stages = self.list(STAGES_KEY);
      let entries = stages.iter().filter(|entry| entry.as_object().is_some());
      entries.map(row).collect()
   }

   fn stage_place(&self, name: &str) -> Outcome<usize> {
      let place = {
         let stages = self.list(STAGES_KEY);
         stages.iter().position(|entry| name_of(entry) == Some(name))
      };

      match place {
         Some(place) => Ok(place),
         None => refuse!(
            "no stage {} (stages: {})",
            repr_text(name),
            listed(&self.stage_names())
         ),
      }
   }

   /// The place and a copy of a stage.
   fn stage(&self, name: &str) -> Outcome<(usize, Json)> {
      let place = self.stage_place(name)?;
      Ok((place, self.list(STAGES_KEY)[place].clone()))
   }

   fn write_stage(&self, place: usize, entry: Json) {
      self.amend(STAGES_KEY, |data| data.list_or_new(STAGES_KEY)[place] = entry);
   }

   /// The place of a stat's stage in the list.
   fn stat_stage(&self, stat: &str) -> Option<usize> {
      let is_own = |entry: &Json| kind_of(entry) == Some(STAT_KIND) && entry.text(STAT_KEY) == Some(stat);
      self.list(STAGES_KEY).iter().position(is_own)
   }

   /// The formulas a stage can scale by: those of a value and a stage value.
   pub fn stage_formulas(&self) -> Vec<String> {
      let ruleset = self.ruleset().data();
      let has_two = |name: &String| {
         let formula = ruleset.get("formulas").and_then(|formulas| formulas.get(name));
         formula.is_some_and(|formula| formula.entries("args").len() == PAIR)
      };
      named_formulas(&ruleset).into_iter().filter(has_two).collect()
   }

   fn checked_stage_name(&self, name: &str, current: Option<&str>) -> Outcome<String> {
      let own = name.trim();

      if !is_lower_name(own) {
         refuse!(
            "a stage name is a lower-case identifier (got {})",
            repr_text(name)
         );
      }

      if Some(own) != current && self.stage_names().iter().any(|known| known == own) {
         refuse!("there is already a stage {}", repr_text(own));
      }

      Ok(own.to_string())
   }

   /// Checks that a stat can have the stage at a place, or a new one.
   fn check_stage_stat(&self, stat: Option<&Json>, current: Option<usize>) -> Outcome<String> {
      let stats = self.list("stats");
      let usable = stats
         .iter()
         .filter(|own| own.as_object().is_some() && own.get("pool") != Some(&Json::Bool(true)));
      let names: Vec<String> = usable
         .map(|own| own.get(NAME_KEY).map_or("None".to_string(), plain))
         .collect();
      let own = stat
         .and_then(Json::as_text)
         .filter(|stat| names.iter().any(|name| name == stat));
      let Some(own) = own else {
         refuse!(
            "a stat's stage names a stat other than the pool stat ({}; got {})",
            names.join(", "),
            stat.map_or("None".to_string(), repr)
         );
      };

      match self.stat_stage(own).filter(|held| Some(*held) != current) {
         Some(held) => {
            let stages = self.list(STAGES_KEY);
            let name = name_of(&stages[held]).unwrap_or("None");
            refuse!("{own} already has a stage ({name})")
         }
         None => Ok(own.to_string()),
      }
   }

   /// Adds a stage, inside a step of the battle. It scales by nothing, or never lets a critical hit happen; a stat's
   /// stage scales like the other stats' stages when they are all the same. `targets` limit how many there can be.
   /// Gives its place.
   pub fn add_stage(&self, new: &NewStage<'_>, targets: &[String]) -> Outcome<usize> {
      let kind = new.kind;

      if !STAGE_KINDS.contains(&kind) {
         refuse!(
            "a stage kind is one of {} (got {})",
            STAGE_KINDS.join(", "),
            repr_text(kind)
         );
      }

      let rows = self.stages();
      let most = most_stages(targets)?;

      if rows.len() as i64 >= most {
         refuse!("at most {most} stages on {}", targets.join(", "));
      }

      let mut entry = Json::object([]);
      let mut template = None;
      let usual_name = if kind == STAT_KIND {
         let stat = self.check_stage_stat(new.stat.map(Json::from).as_ref(), None)?;
         entry.set(STAT_KEY, stat.as_str());
         let mut own = rows.iter().filter(|row| row.kind == STAT_KIND);
         let scaling = |row: &StageRow| (row.range, row.table.clone(), row.formula.clone());
         template = own
            .next()
            .filter(|first| own.all(|row| scaling(row) == scaling(first)));
         stat
      } else {
         if new.stat.is_some() {
            refuse!("only a stage of kind stat names a stat");
         }

         if rows.iter().any(|row| row.kind == kind) {
            refuse!("there is already a stage of kind {kind} (at most one)");
         }

         entry.set(KIND_KEY, kind);
         kind.to_string()
      };
      let name = self.checked_stage_name(new.name.unwrap_or(&usual_name), None)?;
      put_name(&mut entry, &name);

      if let Some(label) = new.label {
         if label.trim().is_empty() {
            refuse!("a stage label can't be empty");
         }

         entry.set(LABEL_KEY, label.trim());
      }

      let range = match (new.range, template.and_then(|row| row.range)) {
         (Some(range), _) => checked_range(&Json::array(range))?,
         (None, Some(range)) => range,
         (None, None) => new_range(kind),
      };
      entry.set(RANGE_KEY, pair(range));
      let table = template
         .and_then(|row| row.table.as_ref())
         .filter(|table| !table.is_null());
      let formula = template.and_then(|row| row.formula.as_deref());

      if let (Some(table), None) = (table, new.range) {
         entry.set(TABLE_KEY, table.clone());
      } else if let Some(formula) = formula {
         entry.set(FORMULA_KEY, formula);
      } else if kind == CRIT_KIND {
         entry.set(TABLE_KEY, new_table(Some(kind), range));
      }

      Ok(self.amend(STAGES_KEY, |data| {
         let stages = data.list_or_new(STAGES_KEY);
         let at = place_in(stages.len(), new.index);
         stages.insert(at, entry);
         at
      }))
   }

   /// The effect logic that names a stage.
   fn stage_users(&self, name: &str) -> Outcome<Vec<String>> {
      Ok(per_owner(&self.logic_references(
         &[STAGES_KEY],
         name,
         None,
         "",
      )?))
   }

   /// Removes a stage neither effect logic nor the ruleset needs, inside a step of the battle.
   pub fn remove_stage(&self, name: &str) -> Outcome<()> {
      let place = self.stage_place(name)?;
      let mut users = self.stage_users(name)?;

      if !users.is_empty() {
         users.sort();
         users.dedup();
         users.truncate(REFERENCES_SHOWN);
         refuse!("stage {} is still used by: {}", repr_text(name), users.join(", "));
      }

      let before = self.ruleset_problem();
      self.amend(STAGES_KEY, |data| data.list_or_new(STAGES_KEY).remove(place));
      self.check_ruleset_kept(&format!("stage {}", repr_text(name)), before.as_deref())
   }

   /// Moves a stage up or down, inside a step of the battle. Tells whether there was room.
   pub fn move_stage(&self, name: &str, distance: isize) -> Outcome<bool> {
      let from = self.stage_place(name)?;
      let Some(to) = moved_place(from, distance, self.list(STAGES_KEY).len()) else {
         return Ok(false);
      };
      self.amend(STAGES_KEY, |data| swap(data.list_or_new(STAGES_KEY), from, to));
      Ok(true)
   }

   /// Renames a stage and the effect logic that names it, inside a step of the battle. Gives how much logic did.
   pub fn rename_stage(&self, old: &str, new: &str) -> Outcome<usize> {
      let place = self.stage_place(old)?;
      let new = self.checked_stage_name(new, Some(old))?;

      if new == old {
         return Ok(0);
      }

      let followed = self.logic_references(&[STAGES_KEY], old, Some(&new), "Rename stage")?;
      self.amend(STAGES_KEY, |data| {
         put_name(&mut data.list_or_new(STAGES_KEY)[place], &new)
      });
      Ok(per_owner(&followed).len())
   }

   /// Sets one of [`STAGE_FIELDS`], inside a step of the battle; null puts the usual value back.
   pub fn set_stage_field(&self, name: &str, field: &str, value: &Json) -> Outcome<()> {
      let (place, mut entry) = self.stage(name)?;
      let kind = kind_of(&entry).map(str::to_string);

      if !STAGE_FIELDS.contains(&field) {
         refuse!(
            "unknown stage property {} (properties: {}; the name: rename; the kind: remove the stage and add one)",
            repr_text(field),
            STAGE_FIELDS.join(", ")
         );
      }

      match field {
         LABEL_KEY if value.is_null() => {
            entry.remove(LABEL_KEY);
         }
         LABEL_KEY => match value.as_text().map(str::trim).filter(|label| !label.is_empty()) {
            Some(label) => entry.set(LABEL_KEY, label),
            None => refuse!("a stage label can't be empty (None puts the default back)"),
         },
         STAT_KEY => {
            if kind.as_deref() != Some(STAT_KIND) {
               refuse!("only a stage of kind stat names a stat");
            }

            let stat = self.check_stage_stat(Some(value), Some(place))?;
            entry.set(STAT_KEY, stat);

            if !entry.has(NAME_KEY) {
               put_name(&mut entry, name);
            }
         }
         RANGE_KEY => {
            let range = checked_range(value)?;

            if entry.has(TABLE_KEY) {
               fit_table(&mut entry, range);
            }

            entry.set(RANGE_KEY, pair(range));
         }
         TABLE_KEY if value.is_null() => {
            entry.remove(TABLE_KEY);
         }
         TABLE_KEY => {
            let (lowest, highest) = range_of(&entry)?;
            let count = highest - lowest + 1;
            let Some(given) = value.as_array().filter(|given| given.len() as i64 == count) else {
               refuse!("{name}'s table has {count} entries, one per stage from {lowest} to {highest}");
            };
            let table: Outcome<Vec<Json>> = given
               .iter()
               .map(|value| table_entry(value, kind.as_deref()))
               .collect();
            entry.set(TABLE_KEY, table?);
            entry.remove(FORMULA_KEY);
         }
         _ if value.is_null() => return self.set_stage_mode(name, StageMode::Nothing, None, None),
         _ => return self.set_stage_mode(name, StageMode::Formula, value.as_text(), None),
      }

      self.write_stage(place, entry);
      Ok(())
   }

   /// Chooses how a stage scales, inside a step of the battle; with `known` formulas, only one of them can be named.
   pub fn set_stage_mode(
      &self,
      name: &str,
      mode: StageMode,
      formula: Option<&str>,
      known: Option<&[String]>,
   ) -> Outcome<()> {
      let (place, mut entry) = self.stage(name)?;
      let own = formula.unwrap_or_default().trim();

      if mode == StageMode::Formula {
         if kind_of(&entry) == Some(CRIT_KIND) {
            refuse!("the crit stage takes odds (a table), not a formula");
         }

         if own.is_empty() {
            refuse!("name the formula (a named ruleset formula of two arguments)");
         }

         if let Some(known) = known.filter(|known| !known.iter().any(|name| name == own)) {
            refuse!(
               "{} is not a named formula of two arguments ({})",
               repr_text(formula.unwrap_or_default()),
               listed(known)
            );
         }
      }

      set_mode_of(&mut entry, mode, own)?;
      self.write_stage(place, entry);
      Ok(())
   }

   /// Sets the entry of a stage's table at one of its values, inside a step of the battle; a stage without a table
   /// gets one.
   pub fn set_stage_entry(&self, name: &str, at: i64, value: &Json) -> Outcome<()> {
      let (place, mut entry) = self.stage(name)?;
      let (lowest, highest) = range_of(&entry)?;

      if !(lowest..=highest).contains(&at) {
         refuse!("{name}'s stages run from {lowest} to {highest} (got {at})");
      }

      let value = table_entry(value, kind_of(&entry))?;
      set_mode_of(&mut entry, StageMode::Table, "")?;
      let own = entry
         .list_mut(TABLE_KEY)
         .and_then(|table| table.get_mut((at - lowest) as usize));

      match own {
         Some(own) => *own = value,
         None => refuse!("{PLACE}: {name}'s table has no entry for {at}"),
      }

      self.write_stage(place, entry);
      Ok(())
   }

   // -- the stats' side ----------------------------------------------------------------------------------------------

   /// A stat got another name: its stage names it, inside a step of the battle. Tells whether the stage's own name
   /// follows, so that logic naming the stage has to follow too.
   pub fn follow_stat_in_stages(&self, old: &str, new: &str) -> bool {
      let Some(place) = self.stat_stage(old) else {
         return false;
      };
      self.amend(STAGES_KEY, |data| {
         let entry = &mut data.list_or_new(STAGES_KEY)[place];
         let follows = name_of(entry) == Some(old);
         entry.set(STAT_KEY, new);

         if follows {
            entry.remove(NAME_KEY);
         }

         follows
      })
   }

   /// A stat was removed: its stage goes too, inside a step of the battle.
   pub fn drop_stat_stage(&self, stat: &str) {
      if let Some(place) = self.stat_stage(stat) {
         self.amend(STAGES_KEY, |data| data.list_or_new(STAGES_KEY).remove(place));
      }
   }

   /// The name of a stat's stage.
   pub fn stat_stage_name(&self, stat: &str) -> Option<String> {
      let place = self.stat_stage(stat)?;
      name_of(&self.list(STAGES_KEY)[place]).map(str::to_string)
   }

   /// The effect logic that names a stat's stage.
   pub fn stat_stage_users(&self, stat: &str) -> Outcome<Vec<String>> {
      self
         .stat_stage_name(stat)
         .map_or(Ok(Vec::new()), |name| self.stage_users(&name))
   }

   /// Where a stat's new stage goes: after the last stage of a stat, else at the end.
   pub fn stat_stage_index(&self) -> usize {
      let rows = self.stages();
      let last = rows.iter().rposition(|row| row.kind == STAT_KIND);
      last.map_or(rows.len(), |last| last + 1)
   }

   // -- what a stage does --------------------------------------------------------------------------------------------

   /// What a stage does to a number at each of its values, as the engine computes it.
   pub fn stage_preview(&self, name: &str, number: i64) -> Outcome<Vec<StagePreview>> {
      let compiled = self.compile(None)?;
      let Some(index) = compiled
         .stages
         .iter()
         .position(|stage| stage.text(NAME_KEY) == Some(name))
      else {
         refuse!("no stage {}", repr_text(name));
      };
      let stage = &compiled.stages[index];
      let environment = compiled.pipelines.environment(None);
      let (lowest, highest) = stage.get(RANGE_KEY).map(pair_of).unwrap_or_default();
      let row = |value: i64| {
         let place = (value - lowest) as usize;

         if let Some((chance, out_of)) = stage.entries("odds").get(place).map(pair_of) {
            let percent = (chance * PERCENT) as f64 / out_of as f64;
            return Ok(StagePreview {
               value,
               how: format!("{chance}/{out_of}"),
               result: format!("{percent:.2} %"),
            });
         }

         let how = if let Some((above, below)) = stage.entries(TABLE_KEY).get(place).map(pair_of) {
            format!("x{:.2} ({above}/{below})", above as f64 / below as f64)
         } else if let Some(formula) = stage.given(FORMULA_KEY) {
            format!("formula {}", plain(formula))
         } else {
            "x1".to_string()
         };
         let scaled = stage_value(environment, index as i64, number, value)?;
         Ok(StagePreview {
            value,
            how,
            result: scaled.to_string(),
         })
      };
      (lowest..=highest).map(row).collect::<Outcome<_>>()
   }

   /// The stages as text, with how many of the most there are.
   pub fn stage_lines(&self) -> Outcome<Vec<String>> {
      let most = most_stages(&self.targets()?)?;
      let rows = self.stages();
      let mut lines: Vec<String> = rows
         .iter()
         .enumerate()
         .map(|(index, row)| row.line(index))
         .collect();
      lines.push(format!("{}/{most} stages", rows.len()));
      Ok(lines)
   }

   /// The platforms the game is built for; the usual ones when its project cannot be read.
   pub fn targets_or_usual(&self) -> Vec<String> {
      self
         .targets()
         .unwrap_or_else(|_: StudioError| DEFAULT_TARGETS.map(str::to_string).to_vec())
   }
}
