//! What entries give for their parameters: names turned into numbers, texts into codes.

use indexmap::IndexMap;

use super::super::encounter_compiler::Species;
use super::super::manifests::shown;
use super::super::text_encoder::CodePage;
use super::checks::{are_distinct, check_keys, integer, joined};
use super::outline::Area;
use super::parameters::{Kind, NO_VALUE, Parameter};
use crate::error::Outcome;
use crate::json::{Json, JsonArray};
use crate::refuse;

/// A value of a parameter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
   /// One number.
   Number(i64),
   /// The codes of a text.
   Text(Vec<u8>),
   /// The numbers of a list.
   List(Vec<i64>),
}

/// What an entry changes of its computed habitat.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Override {
   /// Areas it adds.
   pub added: Vec<usize>,
   /// Areas it takes out.
   pub removed: Vec<usize>,
   /// Whether the habitat is hidden.
   pub is_hidden: bool,
}

/// Turns the values of a manifest into numbers.
pub struct Resolver<'a> {
   /// The battle's species, when the game has a battle.
   pub species: Option<&'a Species>,
   /// The areas' numbers by name.
   pub areas: IndexMap<&'a str, usize>,
   /// The game's code page.
   pub code_page: &'a CodePage,
}

impl<'a> Resolver<'a> {
   /// A resolver for some areas.
   pub fn new(species: Option<&'a Species>, areas: &'a [Area], code_page: &'a CodePage) -> Self {
      Self {
         species,
         areas: areas.iter().map(|area| area.name.as_str()).zip(0..).collect(),
         code_page,
      }
   }

   /// A species' number.
   pub fn species_number(&self, name: &Json, at: &str) -> Outcome<usize> {
      match self.species {
         Some(species) => species.number(Some(name), at),
         None => refuse!("{at}: names a species, but the project names no battle manifest (\"battle\")"),
      }
   }

   fn area_number(&self, name: &Json, at: &str) -> Outcome<usize> {
      match name.as_text().and_then(|name| self.areas.get(name)) {
         Some(number) => Ok(*number),
         None => refuse!(
            "{at}: unknown area {} ({})",
            shown(Some(name)),
            joined(self.areas.keys(), "the manifest declares none")
         ),
      }
   }

   fn scalar(&self, parameter: &Parameter, value: &Json, at: &str) -> Outcome<i64> {
      let place =
         |names: &[String], name: &Json| names.iter().position(|own| Some(own.as_str()) == name.as_text());

      match parameter.kind {
         Kind::Number | Kind::Text => integer(Some(value), parameter.lowest, parameter.highest, at),
         Kind::Choice => match place(&parameter.choices, value) {
            Some(number) => Ok(number as i64),
            None => refuse!(
               "{at}: unknown choice {} ({})",
               shown(Some(value)),
               parameter.choices.join(", ")
            ),
         },
         Kind::Flags => {
            let Some(names) = value.as_array().filter(|names| are_distinct(names)) else {
               refuse!("{at}: a list of flag names, each once");
            };
            let mut bits = 0;

            for name in names {
               match place(&parameter.flags, name) {
                  Some(bit) => bits |= 1 << bit,
                  None => refuse!(
                     "{at}: unknown flag {} ({})",
                     shown(Some(name)),
                     parameter.flags.join(", ")
                  ),
               }
            }

            Ok(bits)
         }
         Kind::Species => Ok(self.species_number(value, at)? as i64),
         Kind::Area => Ok(self.area_number(value, at)? as i64),
      }
   }

   fn text(&self, parameter: &Parameter, value: &Json, at: &str) -> Outcome<Vec<u8>> {
      let Some(text) = value.as_text() else {
         refuse!("{at}: expected a text");
      };
      let codes = self.code_page.encode_text(text, at, None)?;
      let length = codes.len() as i64 - 1;

      if length > parameter.longest {
         refuse!("{at}: {length} characters; at most {}", parameter.longest);
      }

      Ok(codes)
   }

   /// A value an entry gives.
   pub fn value(&self, parameter: &Parameter, value: &Json, at: &str) -> Outcome<Value> {
      if parameter.is_list {
         let fits = |values: &&JsonArray| values.len() as i64 <= parameter.longest;
         let Some(values) = value.as_array().filter(fits) else {
            refuse!("{at}: a list of up to {} values", parameter.longest);
         };
         let numbers = values.iter().enumerate();
         let numbers = numbers.map(|(k, value)| self.scalar(parameter, value, &format!("{at}[{k}]")));
         return Ok(Value::List(numbers.collect::<Outcome<_>>()?));
      }

      match parameter.kind {
         Kind::Text => self.text(parameter, value, at).map(Value::Text),
         _ => self.scalar(parameter, value, at).map(Value::Number),
      }
   }

   /// The value of an entry that gives none.
   pub fn default(&self, parameter: &Parameter, at: &str) -> Outcome<Value> {
      if let Some(given) = &parameter.default {
         return self.value(parameter, given, &format!("{at} default"));
      }

      if parameter.is_list {
         return Ok(Value::List(Vec::new()));
      }

      match parameter.kind {
         Kind::Text => self.text(parameter, &"".into(), at).map(Value::Text),
         Kind::Species | Kind::Area => Ok(Value::Number(NO_VALUE)),
         Kind::Number => Ok(Value::Number(0.clamp(parameter.lowest, parameter.highest))),
         _ => Ok(Value::Number(0)),
      }
   }

   /// What an entry gives for the habitat.
   pub fn habitat_override(&self, given: &Json, at: &str) -> Outcome<Override> {
      check_keys(given, &["add", "hidden", "remove"], at)?;
      let areas = |key: &str| -> Outcome<Vec<usize>> {
         let names = match given.get(key) {
            None => &[],
            Some(Json::Array(names)) => names.as_slice(),
            Some(_) => refuse!("{at} {key}: a list of area names"),
         };
         names
            .iter()
            .map(|name| self.area_number(name, &format!("{at} {key}")))
            .collect()
      };
      let (added, removed) = (areas("add")?, areas("remove")?);

      if added.iter().any(|area| removed.contains(area)) {
         refuse!("{at}: an area is both added and removed");
      }

      let is_hidden = match given.get("hidden") {
         None => false,
         Some(Json::Bool(hidden)) => *hidden,
         Some(_) => refuse!("{at} hidden: true or false"),
      };
      Ok(Override {
         added,
         removed,
         is_hidden,
      })
   }
}
