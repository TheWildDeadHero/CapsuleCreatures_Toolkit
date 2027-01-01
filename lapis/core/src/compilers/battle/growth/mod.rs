//! How creatures change outside of battles: transformations into other species, forms and training.

mod records;
mod rules;
mod scope;
mod species;
mod training;
mod transformation;

pub use records::{Change, as_whole, context_value};
pub use rules::{Rule, compile_rule};
pub use scope::{InputSource, RolePart, ScopeSource, WhenScope};
pub use species::{MAX_FORMS, MAX_TRANSFORMS, TAKES_ITEM, form_names, takes_item};
pub use training::{GAIN_ARGUMENTS, MAX_TRAINING, compile_training};
pub use transformation::{
   CONTEXT_SOURCES, MAX_CONTEXT_VALUES, TIME_OF_DAY, UNCANCELLABLE, compile_contexts, compile_transformation,
};

use super::common::{Lookups, NONE16, name_of, names_from, part};
use super::layout::Layout;
use super::progression::{Generation, SPECIES_PREFIX, battle_constants};
use crate::compilers::ruleset::Ruleset;
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;
use species::SpeciesGrowth;

/// What makes the rules run.
pub const TRIGGERS: [&str; 5] = ["level_up", "item_use", "trade", "after_battle", "script"];

/// The triggers that come with an item.
pub const ITEM_TRIGGERS: [&str; 2] = ["item_use", "trade"];

/// The input that is the trigger.
pub const TRIGGER_INPUT: &str = "trigger";

/// The input that is the item.
pub const ITEM_INPUT: &str = "item";

/// Before the word of an item.
pub const ITEM_PREFIX: &str = "item.";

/// Before the name of a stat.
pub const STAT_PREFIX: &str = "stat.";

/// A species' own form.
pub const BASE_FORM: &str = "base";

/// Most form names.
pub const MAX_FORM_NAMES: usize = 0xFE;

/// Most growth rules.
pub const MAX_RULES: usize = NONE16 as usize - 1;

/// What growth is compiled with.
pub struct GrowthSource<'a> {
   /// The battle's manifest.
   pub battle: &'a Json,
   /// The record's layout.
   pub layout: &'a Layout,
   /// The compiled stats.
   pub stats: &'a [Json],
   /// The compiled species.
   pub species: &'a [Json],
   /// The species fields.
   pub species_fields: &'a [Json],
   /// The battle's names.
   pub lookups: &'a Lookups,
   /// The names of the items.
   pub items: &'a [String],
   /// The ruleset.
   pub ruleset: &'a Ruleset,
   /// Its file's name.
   pub ruleset_name: &'a str,
   /// The compiled rules.
   pub rules: &'a Json,
   /// The passive slots.
   pub passive_slots: &'a [Json],
   /// Most types of a species.
   pub types_per_species: i64,
   /// How new records are made.
   pub generation: &'a Generation,
}

/// The compiled growth of a battle's creatures.
#[derive(Clone, Debug, Default)]
pub struct Growth {
   /// How creatures transform in general.
   pub transformation: Json,
   /// What they gain from foes, or `null`.
   pub training: Json,
   /// Every rule: those of species and forms, then those of the lead, field actions and combinations.
   pub rules: Vec<Rule>,
   /// What each species can become.
   pub species: Vec<Json>,
   /// The names of all forms.
   pub form_names: Vec<String>,
   /// The rule that keeps every creature as it is.
   pub blocked: Option<usize>,
   /// The derived roles that change with the species or form.
   pub rederived: Vec<String>,
   /// What rules can name.
   pub scope: WhenScope,
}

/// The derived roles that read the species or the form.
fn species_roles(source: &GrowthSource<'_>, form_role: Option<&str>) -> Vec<String> {
   let reads_species = |name: &String| name.starts_with(SPECIES_PREFIX) || Some(name.as_str()) == form_role;
   let entries = source.generation.entries.iter();
   entries
      .filter(|entry| {
         let formula = source.generation.formula(entry);
         formula.is_some_and(|formula| formula.used.iter().any(reads_species))
      })
      .filter_map(|entry| entry.text("role"))
      .filter(|role| source.layout.role(role).is_some())
      .map(str::to_string)
      .collect()
}

/// Compiles how creatures grow.
pub fn compile_growth_rules(source: &GrowthSource<'_>, structure_at: &str, at: &str) -> Outcome<Growth> {
   let battle = source.battle;
   let transformation = compile_transformation(battle.get("transformation"), source.layout, structure_at)?;
   let scope_source = ScopeSource {
      layout: source.layout,
      stats: source.stats,
      species_fields: source.species_fields,
      contexts: transformation.entries("contexts"),
      items: source.items,
   };
   let constants = battle_constants(source.ruleset, source.rules);
   let scope_at = format!("{structure_at}: transformation");
   let scope = WhenScope::new(&scope_source, constants, &scope_at)?;
   let mut growth = SpeciesGrowth {
      source,
      transformation: &transformation,
      scope: &scope,
      stat_names: source
         .stats
         .iter()
         .map(|stat| name_of(stat).to_string())
         .collect(),
      rules: Vec::new(),
   };
   let mut species = growth.compile(battle.entries("species"), at)?;
   let mut rules = growth.rules;
   let mut blocked = None;
   let text = part(&transformation, "blocked_text");

   if !text.is_null() {
      blocked = Some(rules.len());
      rules.push(compile_rule(
         text,
         None,
         "blocked",
         &scope,
         &format!("{scope_at}.blocked"),
      )?);
   }

   if rules.len() > MAX_RULES {
      refuse!("{at}: more than {MAX_RULES} growth rules");
   }

   let form_names = form_names(battle.entries("species"));

   if form_names.len() > MAX_FORM_NAMES {
      refuse!("{at}: more than {MAX_FORM_NAMES} distinct form names");
   }

   for form in species.iter_mut().flat_map(|own| own.list_or_new("forms")) {
      let id = form_names.iter().position(|name| name == name_of(form));
      form.set("name_id", id.unwrap_or_default());
   }

   let training = compile_training(battle.get("training"), source, structure_at)?;
   let rederived = species_roles(source, transformation.text("form_role_name"));
   Ok(Growth {
      training,
      rules,
      species,
      form_names,
      blocked,
      rederived,
      scope,
      transformation,
   })
}

impl Growth {
   /// The growth as a value.
   pub fn to_json(&self) -> Json {
      Json::object([
         ("transformation", self.transformation.clone()),
         ("training", self.training.clone()),
         ("rules", Json::array(self.rules.iter().map(Rule::to_json))),
         ("species", Json::array(self.species.iter().cloned())),
         ("form_names", names_from(&self.form_names)),
         ("blocked", self.blocked.map_or(Json::Null, Json::from)),
         ("rederive", names_from(&self.rederived)),
      ])
   }
}
