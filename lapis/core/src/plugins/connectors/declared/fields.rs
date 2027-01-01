//! The values a call gives, and the fields c.integer(), c.block() and the like make of them.

use indexmap::IndexMap;

use super::super::attach::REFERENCE_KINDS;
use super::values::Value;
use crate::error::StudioError;
use crate::json::{Json, plain, repr, repr_text};

/// Why nothing was read.
pub enum Stop {
   /// The declarations are wrong; the build would say the same.
   Wrong(StudioError),
   /// This is more Python than is read here.
   Unread,
}

impl From<StudioError> for Stop {
   fn from(problem: StudioError) -> Self {
      Self::Wrong(problem)
   }
}

/// What reading gives, or why it stopped.
pub type Run<T> = Result<T, Stop>;

/// The values given to a call.
#[derive(Default)]
pub struct Given {
   /// Those given by their place.
   pub plain: Vec<Value>,
   /// Those given by their name.
   pub named: IndexMap<String, Value>,
}

impl Given {
   /// An argument by its place or its name.
   pub fn take(&mut self, name: &str) -> Option<Value> {
      if self.plain.is_empty() {
         self.named.shift_remove(name)
      } else {
         Some(self.plain.remove(0))
      }
   }

   /// An argument that is a number.
   pub fn number(&mut self, name: &str) -> Run<Json> {
      match self.take(name) {
         Some(Value::Data(number @ (Json::Integer(_) | Json::Decimal(_)))) => Ok(number),
         _ => Err(Stop::Unread),
      }
   }
}

/// The number of a limit, to compare.
fn limit(value: &Json) -> f64 {
   match value {
      Json::Integer(number) => *number as f64,
      Json::Decimal(number) => *number,
      _ => 0.0,
   }
}

/// The description of a field that c.integer(), c.block() and the like make.
pub fn field(name: &str, mut given: Given) -> Run<Json> {
   let mut own = Vec::new();
   let kind = match name {
      "integer" | "number" => {
         let (lowest, highest) = (given.number("minimum")?, given.number("maximum")?);

         if limit(&lowest) > limit(&highest) {
            return Err(
               StudioError::new(format!(
                  "{name}({}, {}): the smallest value is above the largest",
                  plain(&lowest),
                  plain(&highest)
               ))
               .into(),
            );
         }

         own.extend([("minimum", lowest), ("maximum", highest)]);
         name
      }
      "json" | "boolean" => name,
      "choice" => {
         let choices: Vec<Json> = given
            .plain
            .drain(..)
            .map(|choice| choice.data())
            .collect::<Option<_>>()
            .ok_or(Stop::Unread)?;
         let is_name = |choice: &Json| choice.as_text().is_some_and(|text| !text.is_empty());
         let is_repeated = (1..choices.len()).any(|at| choices[..at].contains(&choices[at]));

         if choices.is_empty() || is_repeated || !choices.iter().all(is_name) {
            let shown: Vec<String> = choices.iter().map(repr).collect();
            let end = if choices.len() == 1 { "," } else { "" };
            return Err(
               StudioError::new(format!("choice({}{end}): needs distinct names", shown.join(", "))).into(),
            );
         }

         own.push(("choices", Json::Array(choices)));
         name
      }
      "text" => {
         own.push(("max_length", given.number("max_length")?));
         name
      }
      "ref" => {
         let kind = given
            .take("kind")
            .and_then(|kind| kind.data())
            .ok_or(Stop::Unread)?;

         if !kind.as_text().is_some_and(|kind| REFERENCE_KINDS.contains(&kind)) {
            return Err(
               StudioError::new(format!(
                  "ref({}): references name one of {}",
                  repr(&kind),
                  REFERENCE_KINDS.join(", ")
               ))
               .into(),
            );
         }

         own.push(("kind", kind));
         name
      }
      "list_of" => {
         let Some(Value::Field(item)) = given.take("item") else {
            return Err(Stop::Unread);
         };
         own.extend([("item", item), ("max_items", given.number("max_items")?)]);
         "list"
      }
      "block" => return block(given),
      _ => return Err(Stop::Unread),
   };
   let default = given.take("default");
   let mut described = Json::object([("type", kind.into())]);

   match default {
      Some(default) => described.set("default", default.data().ok_or(Stop::Unread)?),
      None => described.set("required", true),
   }

   add_texts(&mut described, &mut given)?;

   for (key, value) in own {
      described.set(key, value);
   }

   Ok(described)
}

/// Adds a field's title and help; nothing else may be left.
fn add_texts(described: &mut Json, given: &mut Given) -> Run<()> {
   for key in ["title", "help"] {
      if let Some(text) = given.take(key) {
         let text = text.as_text().ok_or(Stop::Unread)?;

         if !text.is_empty() {
            described.set(key, text);
         }
      }
   }

   (given.plain.is_empty() && given.named.is_empty())
      .then_some(())
      .ok_or(Stop::Unread)
}

fn block(mut given: Given) -> Run<Json> {
   let mut named = match given.plain.pop() {
      None | Some(Value::Data(Json::Null)) => IndexMap::new(),
      Some(Value::Dictionary(entries)) => entries,
      Some(_) => return Err(Stop::Unread),
   };
   let mut texts = Given::default();

   for key in ["title", "help"] {
      if let Some(text) = given.named.shift_remove(key) {
         texts.named.insert(key.to_string(), text);
      }
   }

   let mut both: Vec<&str> = named
      .keys()
      .filter(|key| given.named.contains_key(*key))
      .map(String::as_str)
      .collect();
   both.sort_unstable();

   if !both.is_empty() {
      return Err(
         StudioError::new(format!(
            "block(): {} given both in the mapping and as keywords",
            both.join(", ")
         ))
         .into(),
      );
   }

   named.extend(given.named);
   let mut fields = Json::object([]);

   for (key, value) in named {
      match value {
         Value::Field(described) => fields.set(&key, described),
         Value::Unread => return Err(Stop::Unread),
         _ => {
            return Err(
               StudioError::new(format!(
                  "block field {} is not a field (use c.integer(), c.choice(), ...)",
                  repr_text(&key)
               ))
               .into(),
            );
         }
      }
   }

   let mut described = Json::object([("type", "block".into()), ("required", true.into())]);
   add_texts(&mut described, &mut texts)?;
   described.set("fields", fields);
   Ok(described)
}
