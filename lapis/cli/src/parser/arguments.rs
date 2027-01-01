//! What a command was given.

use super::*;

impl Arguments {
   /// A word, if it was given or has a default.
   pub fn maybe(&self, name: &str) -> Option<&str> {
      match self.values.get(name)? {
         Value::One(word) => Some(word),
         _ => None,
      }
   }

   /// A word that is always there.
   pub fn text(&self, name: &str) -> &str {
      self.maybe(name).unwrap_or_default()
   }

   /// A whole number, if it was given or has a default.
   pub fn maybe_whole(&self, name: &str) -> Option<i64> {
      self.maybe(name)?.parse().ok()
   }

   /// A whole number that is always there.
   pub fn whole(&self, name: &str) -> i64 {
      self.maybe_whole(name).unwrap_or_default()
   }

   /// A number, if it was given or has a default.
   pub fn maybe_decimal(&self, name: &str) -> Option<f64> {
      self.maybe(name)?.parse().ok()
   }

   /// Whether an option without words was given.
   pub fn flag(&self, name: &str) -> bool {
      self.maybe_flag(name).unwrap_or_default()
   }

   /// What an option without words set, if it was given or has a default.
   pub fn maybe_flag(&self, name: &str) -> Option<bool> {
      match self.values.get(name)? {
         Value::Flag(flag) => Some(*flag),
         _ => None,
      }
   }

   /// The words of an argument that takes several, if it was given.
   pub fn maybe_list(&self, name: &str) -> Option<Vec<String>> {
      match self.values.get(name)? {
         Value::Many(words) => Some(words.clone()),
         Value::One(word) => Some(vec![word.clone()]),
         Value::Each(each) => Some(each.concat()),
         Value::Flag(_) => None,
      }
   }

   /// The words of an argument that takes several; none when it was not given.
   pub fn list(&self, name: &str) -> Vec<String> {
      self.maybe_list(name).unwrap_or_default()
   }

   /// The whole numbers of an argument that takes several, if it was given.
   pub fn maybe_wholes(&self, name: &str) -> Option<Vec<i64>> {
      Some(
         self
            .maybe_list(name)?
            .iter()
            .filter_map(|word| word.parse().ok())
            .collect(),
      )
   }

   /// The words of each time a repeated option was given.
   pub fn each(&self, name: &str) -> Vec<Vec<String>> {
      match self.values.get(name) {
         Some(Value::Each(each)) => each.clone(),
         _ => Vec::new(),
      }
   }
}
