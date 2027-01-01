//! JSON values.

use indexmap::IndexMap;

/// The entries of a JSON object, in file order.
pub type JsonObject = IndexMap<String, Json>;

/// The entries of a JSON array.
pub type JsonArray = Vec<Json>;

/// A JSON value. An object keeps its keys in file order, so a saved manifest diffs cleanly.
#[derive(Clone, Debug, Default)]
pub enum Json {
   /// `null`.
   #[default]
   Null,
   /// `true` or `false`.
   Bool(bool),
   /// A whole number.
   Integer(i64),
   /// A whole number too large for [`Json::Integer`], as its digits.
   BigInteger(String),
   /// A number with a fraction or an exponent.
   Decimal(f64),
   /// Text.
   Text(String),
   /// An array.
   Array(JsonArray),
   /// An object.
   Object(JsonObject),
}

impl Json {
   /// Whether Python would count the value as true: nothing, 0 and what is empty are not.
   pub fn is_true(&self) -> bool {
      match self {
         Json::Null => false,
         Json::Bool(flag) => *flag,
         Json::Integer(number) => *number != 0,
         Json::BigInteger(_) => true,
         Json::Decimal(number) => *number != 0.0,
         Json::Text(text) => !text.is_empty(),
         Json::Array(values) => !values.is_empty(),
         Json::Object(entries) => !entries.is_empty(),
      }
   }

   /// An object made of some entries.
   pub fn object<const N: usize>(entries: [(&str, Json); N]) -> Json {
      Json::Object(
         entries
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
      )
   }

   /// An array made of some values.
   pub fn array<T: Into<Json>>(values: impl IntoIterator<Item = T>) -> Json {
      Json::Array(values.into_iter().map(Into::into).collect())
   }

   /// Whether this is `null`.
   pub fn is_null(&self) -> bool {
      matches!(self, Json::Null)
   }

   /// The text, or nothing for another kind of value.
   pub fn as_text(&self) -> Option<&str> {
      match self {
         Json::Text(text) => Some(text),
         _ => None,
      }
   }

   /// The whole number, or nothing for another kind of value.
   pub fn as_integer(&self) -> Option<i64> {
      match self {
         Json::Integer(number) => Some(*number),
         _ => None,
      }
   }

   /// The truth value, or nothing for another kind of value.
   pub fn as_bool(&self) -> Option<bool> {
      match self {
         Json::Bool(flag) => Some(*flag),
         _ => None,
      }
   }

   /// The array, or nothing for another kind of value.
   pub fn as_array(&self) -> Option<&JsonArray> {
      match self {
         Json::Array(values) => Some(values),
         _ => None,
      }
   }

   /// The array to change, or nothing for another kind of value.
   pub fn as_array_mut(&mut self) -> Option<&mut JsonArray> {
      match self {
         Json::Array(values) => Some(values),
         _ => None,
      }
   }

   /// The object, or nothing for another kind of value.
   pub fn as_object(&self) -> Option<&JsonObject> {
      match self {
         Json::Object(entries) => Some(entries),
         _ => None,
      }
   }

   /// The object to change, or nothing for another kind of value.
   pub fn as_object_mut(&mut self) -> Option<&mut JsonObject> {
      match self {
         Json::Object(entries) => Some(entries),
         _ => None,
      }
   }

   /// The value of a key; nothing when it is missing, or this is no object.
   pub fn get(&self, key: &str) -> Option<&Json> {
      self.as_object()?.get(key)
   }

   /// The value of a key that is present and not `null`.
   pub fn given(&self, key: &str) -> Option<&Json> {
      self.get(key).filter(|value| !value.is_null())
   }

   /// Whether an object has a key.
   pub fn has(&self, key: &str) -> bool {
      self.get(key).is_some()
   }

   /// The text a key holds.
   pub fn text(&self, key: &str) -> Option<&str> {
      self.get(key)?.as_text()
   }

   /// The whole number a key holds.
   pub fn integer(&self, key: &str) -> Option<i64> {
      self.get(key)?.as_integer()
   }

   /// The array a key holds.
   pub fn list(&self, key: &str) -> Option<&JsonArray> {
      self.get(key)?.as_array()
   }

   /// The entries of the array a key holds; none when it holds something else.
   pub fn entries(&self, key: &str) -> &[Json] {
      self.list(key).map_or(&[], Vec::as_slice)
   }

   /// The array a key holds, to change.
   pub fn list_mut(&mut self, key: &str) -> Option<&mut JsonArray> {
      self.as_object_mut()?.get_mut(key)?.as_array_mut()
   }

   /// The value of a key, to change.
   pub fn get_mut(&mut self, key: &str) -> Option<&mut Json> {
      self.as_object_mut()?.get_mut(key)
   }

   /// Sets a key; one that exists keeps its place.
   pub fn set(&mut self, key: &str, value: impl Into<Json>) {
      if let Json::Object(entries) = self {
         entries.insert(key.to_string(), value.into());
      }
   }

   /// The value with some keys set.
   pub fn with(mut self, entries: &[(&str, Json)]) -> Self {
      entries
         .iter()
         .for_each(|(key, value)| self.set(key, value.clone()));
      self
   }

   /// Removes a key; the others keep their order.
   pub fn remove(&mut self, key: &str) -> Option<Json> {
      self.as_object_mut()?.shift_remove(key)
   }

   /// The array a key holds, replaced by an empty one when it holds something else.
   pub fn list_or_new(&mut self, key: &str) -> &mut JsonArray {
      self.child_of_kind(
         key,
         |value| value.as_array().is_some(),
         || Json::Array(Vec::new()),
      );
      self.list_mut(key).expect("just made")
   }

   /// The object a key holds, replaced by an empty one when it holds something else.
   pub fn object_or_new(&mut self, key: &str) -> &mut Json {
      self.child_of_kind(
         key,
         |value| value.as_object().is_some(),
         || Json::Object(JsonObject::new()),
      );
      self.get_mut(key).expect("just made")
   }

   fn child_of_kind(&mut self, key: &str, fits: fn(&Json) -> bool, make: fn() -> Json) {
      if !matches!(self, Json::Object(_)) {
         *self = Json::Object(JsonObject::new());
      }

      if !self.get(key).is_some_and(fits) {
         self.set(key, make());
      }
   }
}

/// Two values are equal when they hold the same; the order of an object's keys does not count.
impl PartialEq for Json {
   fn eq(&self, other: &Json) -> bool {
      match (self, other) {
         (Json::Null, Json::Null) => true,
         (Json::Bool(a), Json::Bool(b)) => a == b,
         (Json::Integer(a), Json::Integer(b)) => a == b,
         (Json::BigInteger(a), Json::BigInteger(b)) => a == b,
         (Json::Decimal(a), Json::Decimal(b)) => a == b,
         (Json::Text(a), Json::Text(b)) => a == b,
         (Json::Array(a), Json::Array(b)) => a == b,
         (Json::Object(a), Json::Object(b)) => a == b,
         _ => false,
      }
   }
}

impl From<bool> for Json {
   fn from(value: bool) -> Json {
      Json::Bool(value)
   }
}

impl From<i64> for Json {
   fn from(value: i64) -> Json {
      Json::Integer(value)
   }
}

impl From<i32> for Json {
   fn from(value: i32) -> Json {
      Json::Integer(value.into())
   }
}

impl From<u32> for Json {
   fn from(value: u32) -> Json {
      Json::Integer(value.into())
   }
}

impl From<u16> for Json {
   fn from(value: u16) -> Json {
      Json::Integer(value.into())
   }
}

impl From<usize> for Json {
   fn from(value: usize) -> Json {
      Json::Integer(value as i64)
   }
}

impl From<f64> for Json {
   fn from(value: f64) -> Json {
      Json::Decimal(value)
   }
}

impl From<&str> for Json {
   fn from(value: &str) -> Json {
      Json::Text(value.to_string())
   }
}

impl From<String> for Json {
   fn from(value: String) -> Json {
      Json::Text(value)
   }
}

impl From<JsonArray> for Json {
   fn from(value: JsonArray) -> Json {
      Json::Array(value)
   }
}

impl From<JsonObject> for Json {
   fn from(value: JsonObject) -> Json {
      Json::Object(value)
   }
}

impl<T: Into<Json>> From<Option<T>> for Json {
   fn from(value: Option<T>) -> Json {
      value.map_or(Json::Null, Into::into)
   }
}
