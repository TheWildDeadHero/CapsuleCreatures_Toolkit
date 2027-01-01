//! The values of a connector's declarations.

use std::path::PathBuf;
use std::rc::Rc;

use indexmap::IndexMap;

use super::lines::{Line, Word};
use crate::json::{Json, plain};

/// The names of a module or of a function that runs.
pub type Names = IndexMap<String, Value>;

/// A function of a connector's module.
#[derive(Debug)]
pub struct Function {
   /// What is between its brackets.
   pub arguments: Vec<Word>,
   /// Its lines.
   pub lines: Vec<Line>,
   /// The file it is in.
   pub module: PathBuf,
}

/// A value.
#[derive(Clone, Debug)]
pub enum Value {
   /// Plain data.
   Data(Json),
   /// A list or a tuple.
   List(Vec<Value>),
   /// A dictionary with texts as keys.
   Dictionary(IndexMap<String, Value>),
   /// A field's description.
   Field(Json),
   /// A function.
   Function(Rc<Function>),
   /// Another module of the plugin.
   Module(PathBuf),
   /// What register() declares to.
   Declarations,
   /// A function of [`Value::Declarations`].
   Declaring(String),
   /// A function of a value.
   Method(Box<Value>, String),
   /// Something that is not read here: it only matters when it is used.
   Unread,
}

impl Value {
   /// The value as plain data; nothing when it is more than that.
   pub fn data(&self) -> Option<Json> {
      match self {
         Self::Data(data) => Some(data.clone()),
         Self::List(items) => items
            .iter()
            .map(Self::data)
            .collect::<Option<Vec<_>>>()
            .map(Json::Array),
         Self::Dictionary(entries) => {
            let entries = entries
               .iter()
               .map(|(key, value)| Some((key.clone(), value.data()?)));
            entries.collect::<Option<_>>().map(Json::Object)
         }
         _ => None,
      }
   }

   /// Whether Python counts it as true.
   pub fn is_true(&self) -> bool {
      match self {
         Self::Data(data) => data.is_true(),
         Self::List(items) => !items.is_empty(),
         Self::Dictionary(entries) => !entries.is_empty(),
         _ => true,
      }
   }

   /// Its items: a list's, a dictionary's keys, a text's letters.
   pub fn items(&self) -> Option<Vec<Self>> {
      match self {
         Self::List(items) => Some(items.clone()),
         Self::Dictionary(entries) => Some(entries.keys().map(|key| Self::text(key)).collect()),
         Self::Data(Json::Text(text)) => Some(text.chars().map(|c| Self::text(&c.to_string())).collect()),
         Self::Data(Json::Array(items)) => Some(items.iter().cloned().map(Self::of).collect()),
         Self::Data(Json::Object(entries)) => Some(entries.keys().map(|key| Self::text(key)).collect()),
         _ => None,
      }
   }

   /// Plain data as a value.
   pub fn of(data: Json) -> Self {
      match data {
         Json::Array(items) => Self::List(items.into_iter().map(Self::of).collect()),
         Json::Object(entries) => {
            let entries = entries.into_iter().map(|(key, value)| (key, Self::of(value)));
            Self::Dictionary(entries.collect())
         }
         data => Self::Data(data),
      }
   }

   /// A text.
   pub fn text(text: &str) -> Self {
      Self::Data(text.into())
   }

   /// Its text, when it is one.
   pub fn as_text(&self) -> Option<&str> {
      match self {
         Self::Data(data) => data.as_text(),
         _ => None,
      }
   }

   /// Its whole number, when it is one.
   pub fn as_whole(&self) -> Option<i64> {
      match self {
         Self::Data(data) => data.as_integer(),
         _ => None,
      }
   }

   /// How a text shows it.
   pub fn shown(&self) -> Option<String> {
      self.data().map(|data| plain(&data))
   }
}

/// The number of plain data.
fn number(value: &Value) -> Option<f64> {
   match value {
      Value::Data(Json::Integer(number)) => Some(*number as f64),
      Value::Data(Json::Decimal(number)) => Some(*number),
      Value::Data(Json::Bool(flag)) => Some(f64::from(u8::from(*flag))),
      _ => None,
   }
}

/// Whether two values are the same for Python.
fn is_same(left: &Value, right: &Value) -> Option<bool> {
   match (number(left), number(right)) {
      (Some(left), Some(right)) => Some(left == right),
      _ => Some(left.data()? == right.data()?),
   }
}

/// A number with its bits moved up; nothing when they do not fit.
fn shifted(number: i64, bits: i64) -> Option<i64> {
   let factor = 1_i64.checked_shl(u32::try_from(bits).ok()?)?;
   number.checked_mul(factor).filter(|_| factor > 0)
}

/// Calculates with two numbers.
fn calculated(sign: &str, left: &Value, right: &Value) -> Option<Json> {
   if let (Some(left), Some(right)) = (left.as_whole(), right.as_whole()) {
      let found = match sign {
         "+" => left.checked_add(right)?,
         "-" => left.checked_sub(right)?,
         "*" => left.checked_mul(right)?,
         "//" if right > 0 => left.div_euclid(right),
         "%" if right > 0 => left.rem_euclid(right),
         "<<" => shifted(left, right)?,
         ">>" => left >> u32::try_from(right).ok()?.min(i64::BITS - 1),
         "/" if right != 0 => return Some(Json::Decimal(left as f64 / right as f64)),
         _ => return None,
      };
      return Some(found.into());
   }

   let (left, right) = (number(left)?, number(right)?);
   let found = match sign {
      "+" => left + right,
      "-" => left - right,
      "*" => left * right,
      "/" if right != 0.0 => left / right,
      _ => return None,
   };
   Some(Json::Decimal(found))
}

/// The value of an operator between two values.
pub fn combined(sign: &str, left: &Value, right: &Value) -> Option<Value> {
   let truth = |flag: bool| Some(Value::Data(flag.into()));

   match (sign, left, right) {
      ("==", ..) => truth(is_same(left, right)?),
      ("!=", ..) => truth(!is_same(left, right)?),
      ("in" | "not in", ..) => {
         let is_in = match (left.as_text(), right.as_text()) {
            (Some(part), Some(text)) => text.contains(part),
            _ => right
               .items()?
               .iter()
               .any(|own| is_same(left, own).unwrap_or(false)),
         };
         truth(is_in == (sign == "in"))
      }
      ("<" | ">" | "<=" | ">=", ..) => {
         let order = match (left.as_text(), right.as_text()) {
            (Some(left), Some(right)) => left.cmp(right),
            _ => number(left)?.partial_cmp(&number(right)?)?,
         };
         truth(match sign {
            "<" => order.is_lt(),
            ">" => order.is_gt(),
            "<=" => order.is_le(),
            _ => order.is_ge(),
         })
      }
      ("+", Value::List(first), Value::List(second)) => {
         Some(Value::List(first.iter().chain(second).cloned().collect()))
      }
      ("+", ..) if left.as_text().is_some() => {
         Some(Value::text(&format!("{}{}", left.as_text()?, right.as_text()?)))
      }
      ("*", Value::List(items), _) => {
         let times = usize::try_from(right.as_whole()?).unwrap_or(0);
         Some(Value::List(
            items.iter().cloned().cycle().take(items.len() * times).collect(),
         ))
      }
      _ => calculated(sign, left, right).map(Value::Data),
   }
}
