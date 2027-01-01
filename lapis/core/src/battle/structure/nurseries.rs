//! The eggs and the nurseries as the structure states them.

use crate::battle::project::BattleProject;
use crate::battle::structure::species_fields::SpeciesFieldValue;
use crate::compilers::battle::combine::{COMBINE_KEY, DEFAULT_COUNT, EGG};
use crate::compilers::battle::nursery::{
   DEFAULT_CYCLE_STEPS, DEFAULT_NURSERY_NAME, EGGS_KEY, NURSERIES_KEY, NURSERY_KEY,
};
use crate::error::Outcome;
use crate::json::{Json, plain};

/// The most and fewest records a combination method takes.
pub fn input_counts(method: &Json) -> (i64, i64) {
   let count = method.get("inputs").and_then(|inputs| inputs.get("count"));
   let several = || {
      let counts = count?.as_array()?;
      let numbers: Option<Vec<i64>> = counts.iter().map(Json::as_integer).collect();

      match numbers?.as_slice() {
         [fewest, most] => Some((*fewest, *most)),
         _ => None,
      }
   };
   let one = count.and_then(Json::as_integer).map(|count| (count, count));
   one.or_else(several).unwrap_or((DEFAULT_COUNT, DEFAULT_COUNT))
}

/// How a species' eggs hatch and look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeciesEggs {
   /// The species field with the hatch cycles.
   pub cycles_field: String,
   /// The cycles.
   pub cycles: i64,
   /// The most cycles.
   pub most_cycles: i64,
   /// The steps an egg takes with each method that gives eggs.
   pub steps: Vec<(String, i64)>,
   /// The species field with the egg's look, its value and the highest one.
   pub look: Option<(String, i64, i64)>,
   /// The picture every egg has.
   pub sprite: Option<String>,
}

impl BattleProject {
   /// The methods that give eggs, with the steps of a cycle.
   pub fn egg_methods(&self) -> Vec<(String, i64)> {
      let methods = self.list(COMBINE_KEY);
      let gives_eggs = |method: &&Json| method.has("name") && method.text("delivery") == Some(EGG);
      let named = |method: &Json| {
         let steps = method.integer("cycle_steps").unwrap_or(DEFAULT_CYCLE_STEPS);
         Some((method.text("name")?.to_string(), steps))
      };
      methods.iter().filter(gives_eggs).filter_map(named).collect()
   }

   /// How a species' eggs hatch and look; nothing while the battle has no eggs.
   pub fn species_eggs(&self, species: &str) -> Outcome<Option<SpeciesEggs>> {
      let Some(eggs) = self.eggs() else {
         return Ok(None);
      };
      let values = self.species_field_values(species)?;
      let of = |key: &str| {
         let field = eggs.text(key)?;
         values.iter().find(|own| own.field.name == field)
      };
      let number = |own: &SpeciesFieldValue| own.value.as_integer().unwrap_or_default();
      let Some(own) = of("cycles_field") else {
         return Ok(None);
      };
      let cycles = number(own);
      let steps = self
         .egg_methods()
         .into_iter()
         .map(|(name, steps)| (name, steps * cycles));
      Ok(Some(SpeciesEggs {
         cycles_field: own.field.name.clone(),
         cycles,
         most_cycles: own.field.highest,
         steps: steps.collect(),
         look: of("sprite_field").map(|own| (own.field.name.clone(), number(own), own.field.highest)),
         sprite: eggs
            .text("sprite")
            .filter(|name| !name.is_empty())
            .map(str::to_string),
      }))
   }

   /// The section about eggs.
   pub fn eggs(&self) -> Option<Json> {
      self
         .value(EGGS_KEY)
         .filter(|eggs| eggs.as_object().is_some())
         .map(|eggs| eggs.clone())
   }

   /// The nurseries.
   pub fn nurseries(&self) -> Vec<Json> {
      let structure = self.merged();

      if let Some(several) = structure.list(NURSERIES_KEY) {
         return several
            .iter()
            .filter(|own| own.as_object().is_some())
            .cloned()
            .collect();
      }

      structure
         .get(NURSERY_KEY)
         .filter(|own| own.as_object().is_some())
         .cloned()
         .into_iter()
         .collect()
   }

   /// Whether the structure lists its nurseries by name.
   pub fn has_named_nurseries(&self) -> bool {
      self
         .value(NURSERIES_KEY)
         .is_some_and(|own| own.as_array().is_some())
   }

   /// The names of the nurseries.
   pub fn nursery_names(&self) -> Vec<String> {
      let name = |own: &Json| own.get("name").map_or(DEFAULT_NURSERY_NAME.to_string(), plain);
      self.nurseries().iter().map(name).collect()
   }

   /// A nursery; the first without a name.
   pub fn nursery(&self, name: Option<&str>) -> Option<Json> {
      let index = match name {
         None => 0,
         Some(name) => self.nursery_names().iter().position(|own| own == name)?,
      };
      self.nurseries().into_iter().nth(index)
   }

   /// The slots of a nursery: as many as its method takes when it does not say; 0 without a nursery.
   pub fn nursery_slots(&self, name: Option<&str>) -> i64 {
      let Some(nursery) = self.nursery(name) else {
         return 0;
      };

      if let Some(slots) = nursery.get("slots") {
         return slots.as_integer().unwrap_or_default();
      }

      let methods = self.list(COMBINE_KEY);
      let method = methods
         .iter()
         .find(|method| method.has("name") && method.get("name") == nursery.get("method"));
      method.map_or(0, |method| input_counts(method).1)
   }

   /// The highest hatch counter; 0 without eggs or while their counter is no role of its own.
   pub fn highest_hatch_counter(&self) -> i64 {
      let eggs = self.eggs();
      let counter = eggs.as_ref().and_then(|eggs| eggs.text("counter"));
      counter
         .filter(|counter| self.is_single_custom_role(counter))
         .map_or(0, |counter| self.role_max(counter))
   }
}
