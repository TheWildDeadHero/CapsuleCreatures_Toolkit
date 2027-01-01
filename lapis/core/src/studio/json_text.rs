//! A value edited as JSON text: it is taken over with Apply.

use crate::json::{self, Json, Layout};
use crate::studio::form::{Element, Input, Kind};

/// How the text is laid out.
const LAYOUT: Layout = Layout {
   indent: Some(1),
   ascii: false,
};

/// The text while it differs from the value.
#[derive(Clone, Debug, Default)]
pub struct JsonText {
   typed: Option<String>,
   /// The value the text was typed over.
   shown: Json,
   problem: Option<String>,
}

impl JsonText {
   /// Shows a value; typed text that was not applied stays while the value is the same.
   pub fn show(&mut self, value: Json) {
      if value != self.shown {
         self.shown = value;
         self.discard();
      }
   }

   /// Shows the value again.
   pub fn discard(&mut self) {
      self.typed = None;
      self.problem = None;
   }

   /// The text with its button. With a note it can only be read.
   pub fn form(&self, id: &str, label: &str, tip: &str, note: Option<&str>) -> Element {
      let enabled = note.is_none();
      let mut text = Element::new(Kind::Code, format!("{id}.text"), label)
         .with_tip(tip)
         .when(enabled)
         .growing();
      text.value = match (&self.typed, note) {
         (Some(typed), None) => typed.clone(),
         _ if self.shown.is_null() => String::new(),
         _ => LAYOUT.format(&self.shown),
      };
      let status_id = format!("{id}.status");
      let status = match (note, &self.problem, &self.typed) {
         (Some(note), _, _) => Element::text(status_id, note),
         (None, Some(problem), _) => Element::problem(status_id, problem),
         (None, None, Some(_)) => Element::text(status_id, "Not applied yet."),
         (None, None, None) => Element::text(status_id, ""),
      };
      let row = vec![
         status.growing(),
         Element::button(format!("{id}.apply"), "Apply", "").when(enabled),
      ];
      Element::group(
         Kind::Column,
         format!("{id}.pane"),
         vec![text, Element::group(Kind::Row, format!("{id}.row"), row)],
      )
      .growing()
   }

   /// Takes what the user did with the part of the element after its name; gives a value to apply.
   pub fn input(&mut self, part: &str, input: &Input) -> Option<Json> {
      match part {
         "text" => {
            let text = input.text().unwrap_or_default();
            self.problem = None;
            self.typed = (LAYOUT.format(&self.shown) != text).then(|| text.to_string());
            None
         }
         "apply" => {
            let Some(typed) = &self.typed else {
               return Some(self.shown.clone());
            };

            match json::parse(typed) {
               Ok(value) => {
                  self.discard();
                  Some(value)
               }
               Err(problem) => {
                  self.problem = Some(json_problem(problem.message()));
                  None
               }
            }
         }
         _ => None,
      }
   }
}

/// The reader's "WHAT: line 3 column 5 (char 40)" with the line in front.
fn json_problem(message: &str) -> String {
   let parts = message.rsplit_once(": line ");
   let parts = parts.and_then(|(what, place)| Some((what, place.split_once(' ')?.0)));

   match parts {
      Some((what, line)) => format!("JSON error, line {line}: {what}"),
      None => format!("JSON error, {message}"),
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn applies_what_is_json() {
      let mut text = JsonText::default();
      text.show(Json::array([1]));
      let typed = |value: &str| Input::Value(value.to_string());
      assert_eq!(text.input("text", &typed("[1, ")), None);
      assert_eq!(text.input("apply", &Input::Press), None);
      let form = text.form("shapes", "", "", None);
      let status = form.find("shapes.status").expect("a status");
      assert!(status.label.starts_with("JSON error, line 1: "));
      text.input("text", &typed("[1, 2]"));
      assert_eq!(text.input("apply", &Input::Press), Some(Json::array([1, 2])));
   }
}
