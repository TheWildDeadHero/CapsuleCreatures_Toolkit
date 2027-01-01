//! What a plugin's block may hold: its fields, their checks and their numbers.

use indexmap::IndexMap;

use crate::error::Outcome;
use crate::json::{Json, plain, repr};
use crate::refuse;

/// What a field holds.
#[derive(Clone, Debug)]
pub enum FieldKind {
   /// A whole number in a range.
   Integer(Json, Json),
   /// A number in a range.
   Number(Json, Json),
   /// Yes or no.
   Boolean,
   /// Any value.
   Any,
   /// One of some names.
   Choice(Vec<String>),
   /// A text with at most this many letters.
   Text(usize),
   /// The name of a record of a kind.
   Reference(String),
   /// Several values of one kind, at most this many.
   List(Box<Field>, usize),
   /// Named fields.
   Block(IndexMap<String, Field>),
}

/// A value of a block.
#[derive(Clone, Debug)]
pub struct Field {
   /// What it holds.
   pub kind: FieldKind,
   /// Its value when the block leaves it out; without one it must be there.
   pub default: Option<Json>,
   /// Its title; empty: its key.
   pub title: String,
   /// What it is for.
   pub help: String,
}

/// Gives the number a reference means.
pub type Resolve<'a> = &'a dyn Fn(&str, &str, &str) -> Outcome<i64>;

fn number(value: &Json) -> Option<f64> {
   match value {
      Json::Integer(number) => Some(*number as f64),
      Json::Decimal(number) if !number.is_nan() => Some(*number),
      Json::BigInteger(digits) => digits.parse().ok(),
      _ => None,
   }
}

fn check_range(value: &Json, lowest: &Json, highest: &Json, at: &str) -> Vec<String> {
   let limits = (number(lowest), number(highest));
   let is_inside = match (value, lowest, highest) {
      (Json::Integer(value), Json::Integer(lowest), Json::Integer(highest)) => {
         (lowest..=highest).contains(&value)
      }
      _ => number(value).is_some_and(|value| {
         limits.0.is_none_or(|lowest| lowest <= value) && limits.1.is_none_or(|highest| value <= highest)
      }),
   };

   if is_inside {
      return Vec::new();
   }

   vec![format!(
      "{at}: {} is outside {}..{}",
      plain(value),
      plain(lowest),
      plain(highest)
   )]
}

impl Field {
   /// Reads a field's description.
   pub fn read(described: &Json) -> Outcome<Self> {
      let limit = |key: &str| described.get(key).cloned().unwrap_or(Json::Null);
      let most = |key: &str| {
         let given = described.integer(key).unwrap_or(i64::MAX);
         usize::try_from(given).unwrap_or_default()
      };
      let kind = match described.text("type").unwrap_or_default() {
         "integer" => FieldKind::Integer(limit("minimum"), limit("maximum")),
         "number" => FieldKind::Number(limit("minimum"), limit("maximum")),
         "boolean" => FieldKind::Boolean,
         "json" => FieldKind::Any,
         "choice" => {
            let names = described.entries("choices").iter().filter_map(Json::as_text);
            FieldKind::Choice(names.map(str::to_string).collect())
         }
         "text" => FieldKind::Text(most("max_length")),
         "ref" => FieldKind::Reference(described.text("kind").unwrap_or_default().to_string()),
         "list" => {
            let item = described.get("item").unwrap_or(&Json::Null);
            FieldKind::List(Box::new(Self::read(item)?), most("max_items"))
         }
         "block" => {
            let mut fields = IndexMap::new();

            for (key, own) in described
               .get("fields")
               .and_then(Json::as_object)
               .into_iter()
               .flatten()
            {
               fields.insert(key.clone(), Self::read(own)?);
            }

            FieldKind::Block(fields)
         }
         other => refuse!("a connector declares a field of the unknown type \"{other}\""),
      };
      let text = |key: &str| described.text(key).unwrap_or_default().to_string();
      Ok(Self {
         kind,
         default: described.get("default").cloned(),
         title: text("title"),
         help: text("help"),
      })
   }

   /// What the field's kind is called.
   pub fn type_name(&self) -> &'static str {
      match self.kind {
         FieldKind::Integer(..) => "integer",
         FieldKind::Number(..) => "number",
         FieldKind::Boolean => "boolean",
         FieldKind::Any => "json",
         FieldKind::Choice(_) => "choice",
         FieldKind::Text(_) => "text",
         FieldKind::Reference(_) => "ref",
         FieldKind::List(..) => "list",
         FieldKind::Block(_) => "block",
      }
   }

   /// The fields of a block; none for another kind.
   pub fn fields(&self) -> impl Iterator<Item = (&String, &Self)> {
      let fields = match &self.kind {
         FieldKind::Block(fields) => Some(fields),
         _ => None,
      };
      fields.into_iter().flatten()
   }

   /// What is wrong with a value.
   pub fn check(&self, value: &Json, at: &str) -> Vec<String> {
      let wrong = |needed: &str| vec![format!("{at}: {needed} is needed, not {}", repr(value))];

      match &self.kind {
         FieldKind::Integer(lowest, highest) => match value {
            Json::Integer(_) | Json::BigInteger(_) => check_range(value, lowest, highest, at),
            _ => wrong("a whole number"),
         },
         FieldKind::Number(lowest, highest) => match number(value) {
            Some(_) => check_range(value, lowest, highest, at),
            None => wrong("a number"),
         },
         FieldKind::Boolean => match value {
            Json::Bool(_) => Vec::new(),
            _ => wrong("true or false"),
         },
         FieldKind::Any => Vec::new(),
         FieldKind::Choice(names) => match value.as_text() {
            Some(name) if names.iter().any(|own| own == name) => Vec::new(),
            _ => wrong(&format!("one of {}", names.join(", "))),
         },
         FieldKind::Text(most) => match value.as_text().map(|text| text.chars().count()) {
            None => wrong("text"),
            Some(count) if count > *most => vec![format!("{at}: at most {most} characters ({count} given)")],
            Some(_) => Vec::new(),
         },
         FieldKind::Reference(kind) => match value {
            Json::Null if self.default == Some(Json::Null) => Vec::new(),
            Json::Text(name) if !name.is_empty() => Vec::new(),
            _ => wrong(&format!("the name of a {kind}")),
         },
         FieldKind::List(item, most) => match value.as_array() {
            None => wrong("a list"),
            Some(items) if items.len() > *most => {
               vec![format!("{at}: at most {most} entries ({} given)", items.len())]
            }
            Some(items) => {
               let checks = items.iter().enumerate();
               checks
                  .flat_map(|(number, own)| item.check(own, &format!("{at}[{number}]")))
                  .collect()
            }
         },
         FieldKind::Block(fields) => self.check_block(fields, value, at),
      }
   }

   fn check_block(&self, fields: &IndexMap<String, Self>, value: &Json, at: &str) -> Vec<String> {
      let Some(entries) = value.as_object() else {
         return vec![format!("{at}: an object is needed, not {}", repr(value))];
      };
      let mut unknown: Vec<&str> = entries
         .keys()
         .filter(|key| !fields.contains_key(*key))
         .map(String::as_str)
         .collect();
      unknown.sort_unstable();

      if !unknown.is_empty() {
         let known: Vec<&str> = fields.keys().map(String::as_str).collect();
         let known = if known.is_empty() {
            "none".to_string()
         } else {
            known.join(", ")
         };
         return vec![format!(
            "{at}: unknown key(s) {} (it has {known})",
            unknown.join(", ")
         )];
      }

      let mut found = Vec::new();

      for (key, field) in fields {
         match entries.get(key) {
            Some(own) => found.extend(field.check(own, &format!("{at}.{key}"))),
            None if field.default.is_none() => found.push(format!("{at}: {key} is needed")),
            None => {}
         }
      }

      found
   }

   /// A block with every field: the ones it leaves out have their defaults.
   pub fn complete(&self, block: &Json) -> Json {
      let FieldKind::Block(fields) = &self.kind else {
         return block.clone();
      };

      if block.as_object().is_none() {
         return block.clone();
      }

      let mut full = Json::object([]);

      for (key, field) in fields {
         let own = block.get(key).or(field.default.as_ref());
         full.set(key, own.map_or(Json::Null, |own| field.complete(own)));
      }

      full
   }

   /// A checked value with the numbers of its names, as the game's data holds it.
   pub fn resolve(&self, value: &Json, numbers: Resolve<'_>, at: &str) -> Outcome<Json> {
      let resolved = match &self.kind {
         FieldKind::Choice(names) => {
            let place = names.iter().position(|own| Some(own.as_str()) == value.as_text());
            place
               .and_then(|place| i64::try_from(place).ok())
               .map_or(Json::Null, Json::from)
         }
         FieldKind::Reference(kind) => match value.as_text() {
            Some(name) => numbers(kind, name, at)?.into(),
            None => Json::Null,
         },
         FieldKind::List(item, _) => {
            let mut resolved = Vec::new();

            for (number, own) in value.as_array().into_iter().flatten().enumerate() {
               resolved.push(item.resolve(own, numbers, &format!("{at}[{number}]"))?);
            }

            Json::Array(resolved)
         }
         FieldKind::Block(fields) => {
            let full = self.complete(value);
            let mut resolved = Json::object([]);

            for (key, field) in fields {
               let own = full.get(key).unwrap_or(&Json::Null);
               resolved.set(key, field.resolve(own, numbers, &format!("{at}.{key}"))?);
            }

            resolved
         }
         _ => value.clone(),
      };
      Ok(resolved)
   }

   /// A block for a record that has none: the fields that must be there, with a first value where their kind has one.
   pub fn new_block(&self) -> Json {
      let mut block = Json::object([]);

      for (key, field) in self.fields().filter(|(_, field)| field.default.is_none()) {
         let first = match &field.kind {
            FieldKind::Choice(names) => names.first().map_or(Json::Null, |name| name.as_str().into()),
            FieldKind::Integer(lowest, _) | FieldKind::Number(lowest, _) => lowest.clone(),
            FieldKind::Boolean => false.into(),
            FieldKind::Text(_) => "".into(),
            FieldKind::List(..) => Json::Array(Vec::new()),
            FieldKind::Any | FieldKind::Reference(_) | FieldKind::Block(_) => Json::Null,
         };

         if !first.is_null() {
            block.set(key, first);
         }
      }

      block
   }

   /// The paths of the fields that name a record of a kind.
   pub fn reference_paths(&self, kind: &str) -> Vec<Vec<PathStep>> {
      let inside = |step: PathStep, field: &Self| {
         let paths = field.reference_paths(kind).into_iter();
         let paths = paths.map(|mut path| {
            path.insert(0, step.clone());
            path
         });
         paths.collect::<Vec<_>>()
      };

      match &self.kind {
         FieldKind::Reference(own) if own == kind => vec![Vec::new()],
         FieldKind::List(item, _) => inside(PathStep::EveryItem, item),
         FieldKind::Block(fields) => {
            let paths = fields.iter();
            paths
               .flat_map(|(key, field)| inside(PathStep::Key(key.clone()), field))
               .collect()
         }
         _ => Vec::new(),
      }
   }
}

/// A step from a block to a value inside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathStep {
   /// The value of a key.
   Key(String),
   /// Each item of a list.
   EveryItem,
}

/// A path as messages show it.
pub fn path_text(path: &[PathStep]) -> String {
   let steps: Vec<&str> = path
      .iter()
      .map(|step| match step {
         PathStep::Key(key) => key,
         PathStep::EveryItem => "*",
      })
      .collect();
   steps.join(".")
}

/// Counts the values at a path that are a name, and changes them to another one.
pub fn rename_at(value: &mut Json, path: &[PathStep], old: &str, new: Option<&str>) -> usize {
   let Some((step, rest)) = path.split_first() else {
      if value.as_text() != Some(old) {
         return 0;
      }

      if let Some(new) = new {
         *value = new.into();
      }

      return 1;
   };

   match step {
      PathStep::Key(key) => value.get_mut(key).map_or(0, |own| rename_at(own, rest, old, new)),
      PathStep::EveryItem => {
         let items = value.as_array_mut().into_iter().flatten();
         items.map(|own| rename_at(own, rest, old, new)).sum()
      }
   }
}
