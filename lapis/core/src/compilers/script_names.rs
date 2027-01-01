//! The names a world's scripts give it: scripts, flags and variables, as events, objects and rules use them.

use std::collections::{HashMap, HashSet};

use super::manifests::shown;
use crate::error::{Outcome, StudioError};
use crate::json::Json;
use crate::refuse;

/// "No script, flag or variable" in the compiled tables.
pub const NO_CONDITION: i64 = 0xFFFF;

/// A variable of the scripts manifest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VariableName {
   /// Its number.
   pub id: i64,
   /// Its lowest value.
   pub lowest: i64,
   /// Its highest value.
   pub highest: i64,
}

/// The names of the world's scripts manifest.
#[derive(Clone, Debug, Default)]
pub struct ScriptNames {
   /// Scripts with their numbers; none when the world names no scripts manifest.
   pub scripts: Option<HashMap<String, i64>>,
   /// Flags with their numbers.
   pub flags: HashMap<String, i64>,
   /// Variables.
   pub variables: HashMap<String, VariableName>,
   /// The manifest's file name, for messages.
   pub source: String,
   /// Scripts that use self switches, directly or through the scripts they call.
   pub uses_self: HashSet<String>,
   /// Scripts that may wait: an immediate trigger must not start them.
   pub waiting: HashSet<String>,
}

impl ScriptNames {
   /// A script's number.
   pub fn script(&self, name: Option<&Json>, at: &str) -> Outcome<i64> {
      let Some(scripts) = &self.scripts else {
         refuse!("{at}: events run scripts; name the scripts manifest in the world (\"scripts\")");
      };
      self.known(scripts, name, "script", at).copied()
   }

   /// A flag's number.
   pub fn flag(&self, name: Option<&Json>, at: &str) -> Outcome<i64> {
      if self.scripts.is_none() {
         refuse!("{at}: flags come from the scripts manifest; name it in the world (\"scripts\")");
      }

      self.known(&self.flags, name, "flag", at).copied()
   }

   /// A variable's number and range.
   pub fn variable(&self, name: Option<&Json>, at: &str) -> Outcome<VariableName> {
      if self.scripts.is_none() {
         refuse!("{at}: variables come from the scripts manifest; name it in the world (\"scripts\")");
      }

      self.known(&self.variables, name, "variable", at).copied()
   }

   fn known<'a, T>(
      &self,
      names: &'a HashMap<String, T>,
      name: Option<&Json>,
      what: &str,
      at: &str,
   ) -> Outcome<&'a T> {
      name
         .and_then(Json::as_text)
         .and_then(|name| names.get(name))
         .ok_or_else(|| {
            StudioError::new(format!(
               "{at}: unknown {what} {} (in {})",
               shown(name),
               self.source
            ))
         })
   }
}
