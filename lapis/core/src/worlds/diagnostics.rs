//! What the areas of the editor find in a world: missing pictures, scripts nothing starts, maps without a place.

use super::format::Cell;
use super::world::World;
use crate::error::{Outcome, StudioError};
use crate::map_contents::{encounters, events, locations, objects, override_sets};
use crate::plugins;

/// How bad a finding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
   /// Worth knowing.
   Info,
   /// Probably not meant.
   Warning,
   /// The game does not work with it.
   Error,
}

impl Severity {
   /// Its name.
   pub fn text(self) -> &'static str {
      match self {
         Self::Info => "info",
         Self::Warning => "warning",
         Self::Error => "error",
      }
   }
}

/// A finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
   /// How bad it is.
   pub severity: Severity,
   /// What it is.
   pub message: String,
   /// The map it is on; none for the world.
   pub map: Option<String>,
   /// The cell it is at.
   pub at: Option<Cell>,
   /// The area that found it; filled in with the validator's own name when it is empty.
   pub source: String,
}

impl Diagnostic {
   /// A finding about the whole world.
   pub fn new(severity: Severity, message: impl Into<String>) -> Self {
      Self {
         severity,
         message: message.into(),
         map: None,
         at: None,
         source: String::new(),
      }
   }

   /// A finding on a map.
   pub fn on_map(severity: Severity, message: impl Into<String>, map: &str, at: Option<Cell>) -> Self {
      Self {
         map: Some(map.to_string()),
         at,
         ..Self::new(severity, message)
      }
   }
}

/// An area's look at a world, or at one map of it.
#[derive(Clone, Copy)]
pub struct Validator {
   /// The area: "events", "encounters", ...
   pub source: &'static str,
   /// Finds what is wrong. With a map, only findings about it and about the world as a whole are needed.
   pub check: fn(&World, Option<&str>) -> Vec<Diagnostic>,
}

/// Every area's validator, in the order of their names. An area that finds things in worlds adds its own.
pub const VALIDATORS: &[Validator] = &[
   Validator {
      source: "studio.encounters",
      check: |world, map| found_or_failed(encounters::diagnostics(world, map)),
   },
   Validator {
      source: "studio.events",
      check: |world, map| found_or_failed(events::diagnostics(world, map)),
   },
   Validator {
      source: "studio.locations",
      check: |world, map| found_or_failed(locations::diagnostics(world, map)),
   },
   Validator {
      source: "studio.objects",
      check: |world, map| found_or_failed(objects::diagnostics(world, map)),
   },
   Validator {
      source: "studio.overrides",
      check: |world, map| found_or_failed(override_sets::diagnostics(world, map)),
   },
   Validator {
      source: "studio.plugin_data",
      check: plugins::data::diagnostics,
   },
   Validator {
      source: "plugins",
      check: |world, map| plugins::active().map_or(Vec::new(), |own| own.validate(world, map)),
   },
];

/// What a look found, or that it failed.
fn found_or_failed(found: Outcome<Vec<Diagnostic>>) -> Vec<Diagnostic> {
   let failed = |problem: StudioError| {
      let message = format!("validator failed: {}", problem.message());
      vec![Diagnostic::new(Severity::Error, message)]
   };
   found.unwrap_or_else(failed)
}

impl World {
   /// What the areas find in the world, or on a map of it.
   pub fn diagnose(&self, map: Option<&str>) -> Vec<Diagnostic> {
      self.diagnose_with(VALIDATORS, map)
   }

   /// What some validators find.
   pub fn diagnose_with(&self, validators: &[Validator], map: Option<&str>) -> Vec<Diagnostic> {
      let mut found = Vec::new();

      for validator in validators {
         found.extend(
            (validator.check)(self, map)
               .into_iter()
               .map(|finding| Diagnostic {
                  source: match finding.source.as_str() {
                     "" => validator.source.to_string(),
                     _ => finding.source.clone(),
                  },
                  ..finding
               }),
         );
      }

      found
   }
}
