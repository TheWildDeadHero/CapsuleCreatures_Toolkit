//! What growth rules can name: a creature's roles, stats and species fields, and what the moment gives.

use indexmap::IndexMap;

use super::{ITEM_INPUT, ITEM_PREFIX, STAT_PREFIX, TRIGGER_INPUT, TRIGGERS};
use crate::compilers::battle::common::{U16_MAX, constant_name, name_of, number, pair_of, part};
use crate::compilers::battle::layout::{Layout, highest, is_per_stat};
use crate::compilers::battle::progression::{HALF_MASK, MAX_WHOLE_BITS, SPECIES_PREFIX};
use crate::compilers::ruleset::{Constants, Range, Ranges};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// The role no rule reads: rules belong to a species already.
const UNREAD_ROLE: &str = "species_key";

/// Where the value of an input comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputSource {
   /// A role of the record.
   Role,
   /// A stat.
   Stat,
   /// A field of its species.
   SpeciesField,
   /// What made the rules run.
   Trigger,
   /// The item it happened with.
   Item,
   /// A value the game or its clock gives.
   Context,
   /// Whether it knows a move.
   KnownMove,
   /// Its passive.
   Passive,
   /// A flag or variable of the game.
   GameState,
   /// Its species, base stage or first type.
   Part,
   /// Whether it has a type.
   HasType,
}

/// Which part of a role an input reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RolePart {
   /// All of it.
   Whole,
   /// The upper half.
   High,
   /// The lower half.
   Low,
   /// A stat's element.
   Stat(String),
   /// An element.
   Element(usize),
}

/// The names of growth rules' expressions.
#[derive(Clone, Debug, Default)]
pub struct WhenScope {
   /// The inputs with their ranges.
   pub ranges: Ranges,
   /// Where each comes from.
   pub sources: IndexMap<String, InputSource>,
   /// The constants and words.
   pub constants: Constants,
   /// The inputs each role gives.
   pub roles: IndexMap<String, Vec<(String, RolePart)>>,
}

/// What a scope is made of.
pub struct ScopeSource<'a> {
   /// The record's layout.
   pub layout: &'a Layout,
   /// The compiled stats.
   pub stats: &'a [Json],
   /// The species fields.
   pub species_fields: &'a [Json],
   /// The compiled context values.
   pub contexts: &'a [Json],
   /// The names of the items.
   pub items: &'a [String],
}

impl WhenScope {
   /// Collects the names.
   pub fn new(source: &ScopeSource<'_>, constants: Constants, at: &str) -> Outcome<Self> {
      let mut scope = Self {
         constants,
         ..Self::default()
      };
      scope.add_roles(source.layout, source.stats);

      for stat in source.stats {
         scope.add(
            &format!("{STAT_PREFIX}{}", name_of(stat)),
            (0, U16_MAX),
            InputSource::Stat,
         );
      }

      for field in source.species_fields {
         let name = format!("{SPECIES_PREFIX}{}", name_of(field));
         scope.add(&name, (0, number(field, "max")), InputSource::SpeciesField);
      }

      let last_trigger = TRIGGERS.len() as i64 - 1;
      scope.add(TRIGGER_INPUT, (0, last_trigger), InputSource::Trigger);
      scope.add(ITEM_INPUT, (0, source.items.len() as i64), InputSource::Item);

      for context in source.contexts {
         let range = pair_of(part(context, "range"));
         scope.add(name_of(context), range, InputSource::Context);
      }

      scope.add_words(source, at)?;
      Ok(scope)
   }

   /// Adds an input.
   pub fn add(&mut self, name: &str, range: Range, source: InputSource) {
      self.ranges.insert(name.to_string(), range);
      self.sources.insert(name.to_string(), source);
   }

   fn add_roles(&mut self, layout: &Layout, stats: &[Json]) {
      let unstored = layout.unstored.iter().map(|role| role.name.as_str());

      for name in layout
         .role_names()
         .chain(unstored)
         .filter(|name| *name != UNREAD_ROLE)
      {
         let Some(role) = layout.any_role(name) else {
            continue;
         };
         let range = (0, highest(role.width));
         let parts = if role.count == 1 && role.width > MAX_WHOLE_BITS {
            vec![
               (format!("{name}_hi"), RolePart::High),
               (format!("{name}_lo"), RolePart::Low),
            ]
         } else if role.count == 1 {
            vec![(name.to_string(), RolePart::Whole)]
         } else if is_per_stat(name) && role.count == stats.len() as i64 {
            let stats = stats.iter().map(name_of);
            stats
               .map(|stat| (format!("{name}.{stat}"), RolePart::Stat(stat.to_string())))
               .collect()
         } else if layout.is_custom(name) && role.width <= MAX_WHOLE_BITS {
            let elements = 0..role.count as usize;
            elements
               .map(|element| (format!("{name}.{element}"), RolePart::Element(element)))
               .collect()
         } else {
            continue;
         };

         for (input, part) in &parts {
            let is_half = matches!(part, RolePart::High | RolePart::Low);
            self.add(
               input,
               if is_half { (0, HALF_MASK) } else { range },
               InputSource::Role,
            );
         }

         self.roles.insert(name.to_string(), parts);
      }
   }

   /// Adds the words for the values of the trigger, the item and the context.
   fn add_words(&mut self, source: &ScopeSource<'_>, at: &str) -> Outcome<()> {
      let mut words: IndexMap<String, i64> = (0..)
         .zip(TRIGGERS)
         .map(|(number, trigger)| (trigger.to_string(), number))
         .collect();

      for (number, item) in (1..).zip(source.items) {
         let word = constant_name(item).to_lowercase();
         words.insert(format!("{ITEM_PREFIX}{word}"), number);
         words.entry(word).or_insert(number);
      }

      for context in source.contexts {
         for (number, value) in (0..).zip(context.entries("values")) {
            let word = value.as_text().unwrap_or_default();

            if words.get(word).is_some_and(|other| *other != number) {
               refuse!(
                  "{at}: the word {} names two values (a trigger, an item or another context value); rename one",
                  repr_text(word)
               );
            }

            words.insert(word.to_string(), number);
         }
      }

      for (word, number) in words {
         if self.ranges.contains_key(&word) {
            if word.starts_with(ITEM_PREFIX) || TRIGGERS.contains(&word.as_str()) {
               refuse!(
                  "{at}: the word {} is also an input name; rename that role or field",
                  repr_text(&word)
               );
            }

            continue;
         }

         if self.constants.get(&word).is_some_and(|other| *other != number) {
            refuse!("{at}: the word {} is also a ruleset constant", repr_text(&word));
         }

         self.constants.insert(word, number);
      }

      Ok(())
   }
}
