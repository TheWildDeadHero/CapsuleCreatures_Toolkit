//! Fields of a style with a range or words, as elements.

use crate::json::{Json, plain};
use crate::studio::form::{Element, Input};

use super::desk::choice_of;

/// A setting of a style.
pub struct Setting<'a> {
   /// Its element's name.
   pub id: String,
   /// Its name for the user.
   pub label: &'a str,
   /// What it does.
   pub tip: String,
   /// Its least and greatest number.
   pub range: (i64, i64),
   /// Its words, when it has words instead of numbers.
   pub words: &'a [&'a str],
   /// What the user reads for the number below the least one, which leaves the setting out.
   pub left_out: Option<&'a str>,
}

impl Setting<'_> {
   /// Its element with a value; null: left out.
   pub fn element(&self, value: &Json, enabled: bool) -> Element {
      if !self.words.is_empty() {
         let words = self.words.iter().copied();
         return choice_of(&self.id, self.label, &plain(value), words)
            .with_tip(&self.tip)
            .when(enabled);
      }

      let (low, high) = self.range;
      let first = low - i64::from(self.left_out.is_some());
      let number = value.as_integer().unwrap_or(first);
      let element = Element::number(&self.id, self.label, number, first, high)
         .with_tip(format!("{} ({low}-{high})", self.tip))
         .when(enabled);

      match self.left_out {
         Some(text) => element.lowest_as(text),
         None => element,
      }
   }

   /// The value the user gave; null leaves it out.
   pub fn value(&self, input: &Input) -> Option<Json> {
      if !self.words.is_empty() {
         return input.text().map(Json::from);
      }

      let number = input.number()?;
      let is_out = self.left_out.is_some() && number < self.range.0;
      Some(if is_out { Json::Null } else { number.into() })
   }
}
