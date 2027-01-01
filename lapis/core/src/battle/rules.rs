//! The numbers of a battle's rules and record that its content has to keep to.

use crate::compilers::battle::chart::DEFAULT_TYPES_PER;
use crate::compilers::battle::content::MAX_PRESENTERS;
use crate::compilers::battle::content::default_passive_slots;
use crate::compilers::battle::layout::is_retired;
use crate::compilers::battle::layout::{
   DEFAULT_MOVE_SLOTS, DEFAULT_PARTY_SIZE, Layout, LayoutLimits, MAX_ROLE_BITS, compile_layout, engine_role,
   highest,
};
use crate::compilers::battle::limits::{PLATFORMS, platform_limits};
use crate::compilers::battle::progression::{
   DEFAULT_LEVEL_MAX, DEFAULT_RANK_MAX, MAX_LEVEL_MAX, MIN_LEVEL_MAX,
};
use crate::error::Outcome;
use crate::json::{Json, plain, repr};
use crate::refuse;

use super::project::BattleProject;

/// The structure's key of the record's layout.
pub const LAYOUT_KEY: &str = "monster_layout";

/// Most bytes of a record that is only looked at, so that one too large can still be shown.
const UNBOUNDED_RECORD_BYTES: i64 = 0xFFFF;

/// Highest value of an unsigned byte.
const BYTE_MAX: i64 = 0xff;

/// Values a creature has for every stat, with the role of the record that holds them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatInput {
   /// What it was born with.
   Gene,
   /// What training gave it.
   Training,
   /// What awakening gave it.
   Awaken,
}

impl StatInput {
   /// Every one.
   pub const ALL: [Self; 3] = [Self::Gene, Self::Training, Self::Awaken];

   /// The concept whose word pages show for it.
   pub fn concept(self) -> &'static str {
      match self {
         Self::Gene => "genes",
         Self::Training => "training",
         Self::Awaken => "awaken",
      }
   }

   /// Its word in messages and formulas.
   pub fn word(self) -> &'static str {
      match self {
         Self::Gene => "gene",
         Self::Training => "training",
         Self::Awaken => "awaken",
      }
   }

   /// The role that holds it.
   pub fn role(self) -> &'static str {
      match self {
         Self::Gene => "stat_genes",
         Self::Training => "stat_training",
         Self::Awaken => "stat_awaken",
      }
   }
}

/// The name of an entry of a layout: an engine role, a role with settings, or a custom role.
pub fn role_name(entry: &Json) -> Option<&str> {
   entry
      .as_text()
      .or_else(|| entry.get("custom").or_else(|| entry.get("role"))?.as_text())
}

/// Compiles a layout for the platform that allows the most.
pub(super) fn compile_unbounded(layout: Option<&Json>, stats: usize) -> Outcome<Layout> {
   let sizes = PLATFORMS
      .into_iter()
      .filter_map(|platform| platform_limits(Some(platform)).ok());
   let limits = LayoutLimits {
      record_bytes: UNBOUNDED_RECORD_BYTES,
      party_size: sizes
         .map(|limits| limits.party_size)
         .max()
         .unwrap_or(DEFAULT_PARTY_SIZE),
      stat_count: stats as i64,
      ..LayoutLimits::default()
   };
   compile_layout(layout, LAYOUT_KEY, &limits)
}

impl BattleProject {
   /// A number of the rules; the default when it is missing or outside its range.
   fn rule(&self, key: &str, default: i64, lowest: i64, highest: i64) -> i64 {
      let rules = self.value("rules");
      let given = rules.and_then(|rules| rules.integer(key));
      given
         .filter(|value| (lowest..=highest).contains(value))
         .unwrap_or(default)
   }

   /// The highest level.
   pub fn level_max(&self) -> i64 {
      self.rule("level_max", DEFAULT_LEVEL_MAX, MIN_LEVEL_MAX, MAX_LEVEL_MAX)
   }

   /// The highest rank of a foe.
   pub fn rank_max(&self) -> i64 {
      self.rule("rank_max", DEFAULT_RANK_MAX, 0, BYTE_MAX)
   }

   /// Checks a level.
   pub fn check_level(&self, level: i64) -> Outcome<()> {
      self.check_level_of(level, "level")
   }

   /// Checks a level; `what` names it in the message.
   pub fn check_level_of(&self, level: i64, what: &str) -> Outcome<()> {
      let most = self.level_max();

      if !(1..=most).contains(&level) {
         refuse!("{what}: 1 to {most} (rules.level_max), got {level}");
      }

      Ok(())
   }

   /// The names of the stats.
   pub fn stat_keys(&self) -> Vec<String> {
      let stats = self.list("stats");
      stats
         .iter()
         .filter_map(|stat| stat.text("name").map(str::to_string))
         .collect()
   }

   /// The record's layout as the structure writes it.
   pub fn layout_value(&self) -> Option<Json> {
      self.value(LAYOUT_KEY).map(|layout| layout.clone())
   }

   /// The entries of the record's layout.
   pub(super) fn role_entries(&self) -> Vec<Json> {
      match self.layout_value() {
         Some(Json::Array(entries)) => entries,
         Some(layout) => layout.entries("roles").to_vec(),
         None => Vec::new(),
      }
   }

   /// The names of the record's roles.
   pub fn role_names(&self) -> Vec<String> {
      let entries = self.role_entries();
      entries
         .iter()
         .filter_map(|entry| role_name(entry).map(str::to_string))
         .collect()
   }

   /// Creatures of a party.
   pub fn party_size(&self) -> i64 {
      let layout = self.value(LAYOUT_KEY);
      layout
         .and_then(|layout| layout.integer("party_size"))
         .unwrap_or(DEFAULT_PARTY_SIZE)
   }

   /// Moves of a creature.
   pub fn move_slots(&self) -> i64 {
      let layout = self.value(LAYOUT_KEY);
      layout
         .and_then(|layout| layout.integer("move_slots"))
         .unwrap_or(DEFAULT_MOVE_SLOTS)
   }

   /// The values a creature's record holds for each stat, with the highest of each.
   pub fn stat_inputs(&self) -> Vec<(StatInput, i64)> {
      let held = self.role_names();
      let inputs = StatInput::ALL
         .into_iter()
         .filter(|input| held.iter().any(|role| role == input.role()));
      inputs.map(|input| (input, self.role_max(input.role()))).collect()
   }

   /// What tables call each stat: its short name, its label or its name.
   pub fn stat_labels(&self) -> Vec<String> {
      let stats = self.list("stats");
      let label = |stat: &Json| {
         let short = stat.get("editor").and_then(|editor| editor.text("short"));
         let label = stat.get("label").or(stat.get("name")).map(plain);
         let name = stat.get("name").map(plain);
         let given = [short.map(str::to_string), label, name];
         let mut given = given.into_iter().flatten();
         given.find(|text| !text.is_empty()).unwrap_or_default()
      };
      stats
         .iter()
         .filter(|stat| stat.as_object().is_some())
         .map(label)
         .collect()
   }

   /// The names of a species' passive slots.
   pub fn passive_slot_names(&self) -> Vec<String> {
      let given = self
         .value("passive_slots")
         .and_then(|slots| slots.as_array().cloned());
      let slots = given.unwrap_or_else(default_passive_slots);
      slots
         .iter()
         .filter_map(|slot| slot.text("name").map(str::to_string))
         .collect()
   }

   /// The highest stage a move's critical hits can have; 0 without such stages.
   pub fn crit_stage_max(&self) -> i64 {
      let stages = self.list("stages");
      let of_crits = stages.iter().find(|stage| stage.text("kind") == Some("crit"));
      match of_crits.map(|stage| stage.entries("range")) {
         Some([_, highest]) => highest.as_integer().unwrap_or_default(),
         _ => 0,
      }
   }

   /// The types a species can have.
   pub fn types_per_species(&self) -> i64 {
      let chart = self.value("chart");
      chart
         .and_then(|chart| chart.integer("types_per_species"))
         .unwrap_or(DEFAULT_TYPES_PER)
   }

   /// The names of the battle's ways to play a foe; the engine's own when the battle has no list.
   pub fn ai_profile_names(&self) -> Vec<String> {
      let name = |profile: &Json| profile.text("name").map(str::to_string);
      self.ai_profiles().iter().filter_map(name).collect()
   }

   /// The way a foe plays when its party names none: the marked one, or the first.
   pub fn default_ai_profile(&self) -> Option<String> {
      let profiles = self.ai_profiles();
      let marked = profiles
         .iter()
         .find(|profile| profile.get("default") == Some(&Json::Bool(true)));
      let default = marked.or(profiles.first())?;
      default.text("name").map(str::to_string)
   }

   /// Presenters a party shows at most.
   pub fn presenters_max(&self) -> usize {
      MAX_PRESENTERS
   }

   /// The record's layout, compiled for the platform that allows the most.
   pub fn compile_record(&self) -> Outcome<Layout> {
      compile_unbounded(self.layout_value().as_ref(), self.stat_keys().len())
   }

   /// Whether a role is one of the game's own that the record stores with a single element.
   pub fn is_single_custom_role(&self, name: &str) -> bool {
      let entries = self.role_entries();
      let is_single = |entry: &Json| {
         let is_stored = entry.get("stored") != Some(&Json::Bool(false));
         entry.has("custom") && is_stored && entry.get("count").is_none_or(|count| *count == Json::Integer(1))
      };
      entries
         .iter()
         .any(|entry| role_name(entry) == Some(name) && (is_single(entry) || is_retired(name)))
   }

   /// The highest value an element of a role holds, also while the layout does not compile.
   pub fn role_max(&self, name: &str) -> i64 {
      if let Ok(layout) = self.compile_record() {
         return layout.highest_value(name);
      }

      let entries = self.role_entries();
      let entry = entries.iter().find(|entry| role_name(entry) == Some(name));
      let usual = engine_role(name).map(|role| role.width);
      let own = match entry {
         Some(entry) if entry.has("custom") => entry.integer("width"),
         Some(entry) => entry.integer("width").or(usual),
         None => None,
      };
      highest(own.or(usual).unwrap_or(MAX_ROLE_BITS).clamp(0, MAX_ROLE_BITS))
   }

   /// Checks the values of a creature's stats: its record has to hold them.
   pub fn check_stat_inputs(&self, inputs: &[(StatInput, &[i64])]) -> Outcome<()> {
      for (input, values) in inputs {
         let most = self.role_max(input.role());

         if let Some(wrong) = values.iter().find(|value| !(0..=most).contains(*value)) {
            refuse!(
               "{}: 0 to {most} (the record layout's {} width), got {wrong}",
               input.word(),
               input.role()
            );
         }
      }

      Ok(())
   }

   /// A creature's stats at a level, as the engine computes them. Each list has one value per stat.
   pub fn stats(
      &self,
      species: &str,
      level: i64,
      inputs: [&[i64]; 3],
      own_trait: Option<&str>,
   ) -> Outcome<Vec<i64>> {
      let compiled = self.compile(None)?;
      let is_named = |record: &&Json, name: &str| record.text("name") == Some(name);

      if !compiled.species.iter().any(|record| is_named(&record, species)) {
         refuse!("no species {}", repr(&species.into()));
      }

      let traits = compiled.names.entries("traits");

      if let Some(name) = own_trait
         && !traits.iter().any(|own| own.as_text() == Some(name))
      {
         refuse!("no trait {}", repr(&name.into()));
      }

      self.check_level(level)?;
      let [genes, training, awaken] = inputs;
      self.check_stat_inputs(&[
         (StatInput::Gene, genes),
         (StatInput::Training, training),
         (StatInput::Awaken, awaken),
      ])?;
      compiled.preview_stats(species, level, inputs, own_trait)
   }
}
