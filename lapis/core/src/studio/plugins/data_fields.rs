//! The controls for a block's fields, by what each holds, and the values they give.

use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, python_line};
use crate::plugins::connectors::{Field, FieldKind};
use crate::refuse;
use crate::studio::form::{Element, Input, Kind};
use crate::studio::worlds::choice_of;

/// Starts the ids of the fields' controls.
pub const FIELD: &str = "field.";

/// Starts the ids of the buttons that take a field's JSON.
pub const APPLY: &str = "apply.";

/// The choice for no reference.
const NO_REFERENCE: &str = "(none)";

/// Digits a decimal number keeps after the point.
const DECIMAL_DIGITS: u32 = 3;

/// Parts of one that a decimal number keeps.
const DECIMAL_PARTS: f64 = 10_u32.pow(DECIMAL_DIGITS) as f64;

/// A number's text: whole numbers without a point.
fn number_text(value: f64) -> String {
   let rounded = (value * DECIMAL_PARTS).round() / DECIMAL_PARTS;
   format!("{rounded}")
}

fn number_of(value: &Json) -> Option<f64> {
   match value {
      Json::Integer(number) => Some(*number as f64),
      Json::Decimal(number) => Some(*number),
      _ => None,
   }
}

/// Whether a field is shown as JSON: lists, blocks, and what is not known here.
pub fn is_json(field: &Field) -> bool {
   matches!(
      field.kind,
      FieldKind::Any | FieldKind::List(..) | FieldKind::Block(_)
   )
}

/// What a field holds as the text its control shows.
pub fn shown_value(field: &Field, value: &Json) -> String {
   match &field.kind {
      FieldKind::Integer(lowest, _) => value
         .as_integer()
         .or(lowest.as_integer())
         .unwrap_or(0)
         .to_string(),
      FieldKind::Number(lowest, _) => number_text(number_of(value).or(number_of(lowest)).unwrap_or_default()),
      FieldKind::Boolean => value.is_true().to_string(),
      FieldKind::Reference(_) if value.is_null() => NO_REFERENCE.to_string(),
      FieldKind::Choice(_) | FieldKind::Reference(_) => json::plain(value),
      FieldKind::Text(_) if value.is_null() => String::new(),
      FieldKind::Text(_) => json::plain(value),
      FieldKind::Any | FieldKind::List(..) | FieldKind::Block(_) => python_line(value),
   }
}

/// The control of a field with a value. `names` are those a reference can have; `typed` is JSON not taken yet.
pub fn control(key: &str, field: &Field, value: &Json, names: &[String], typed: Option<&str>) -> Element {
   let id = format!("{FIELD}{key}");
   let label = if field.title.is_empty() { key } else { &field.title };
   let default = field
      .default
      .as_ref()
      .map(|own| format!(" (default: {})", python_line(own)));
   let tip = format!("{}{}", field.help, default.unwrap_or_default());
   let shown = shown_value(field, value);
   let element = match &field.kind {
      FieldKind::Integer(lowest, highest) => {
         let end = |own: &Json| own.as_integer().unwrap_or_default();
         let value = shown.parse().unwrap_or_default();
         Element::number(id, label, value, end(lowest), end(highest))
      }
      FieldKind::Boolean => Element::check(id, label, value.is_true()),
      FieldKind::Choice(choices) => choice_of(&id, label, &shown, choices),
      FieldKind::Reference(_) => {
         let none = [NO_REFERENCE.to_string()];
         Element::line(id, label, shown).suggesting(none.iter().chain(names).cloned())
      }
      FieldKind::Number(lowest, highest) => {
         let end = |own: &Json| number_of(own).unwrap_or_default();
         let value = shown.parse().unwrap_or_default();
         Element::decimal(id, label, value, (end(lowest), end(highest)), DECIMAL_DIGITS)
      }
      FieldKind::Text(_) => Element::line(id, label, shown),
      FieldKind::Any | FieldKind::List(..) | FieldKind::Block(_) => {
         let text = Element::new(Kind::Lines, id, label).with_value(typed.unwrap_or(&shown));
         let apply = Element::button(format!("{APPLY}{key}"), "Apply", "Apply the JSON (Ctrl+Return)");
         return Element::group(
            Kind::Column,
            format!("json.{key}"),
            vec![text.taking_enter().with_hint("JSON").with_tip(tip.trim()), apply],
         );
      }
   };
   element.with_tip(tip.trim())
}

/// The value a control gives.
pub fn value_of(field: &Field, input: &Input) -> Outcome<Json> {
   let text = input.text().unwrap_or_default();
   Ok(match &field.kind {
      FieldKind::Integer(..) => match input.number() {
         Some(number) => number.into(),
         None => refuse!("not a whole number: {text}"),
      },
      FieldKind::Number(lowest, highest) => {
         let Ok(number) = text.trim().parse::<f64>() else {
            refuse!("not a number: {text}");
         };
         let lowest = number_of(lowest).unwrap_or(f64::MIN);
         let highest = number_of(highest).unwrap_or(f64::MAX);
         let number = number.min(highest).max(lowest);
         let number = (number * DECIMAL_PARTS).round() / DECIMAL_PARTS;

         if number.fract() == 0.0 {
            (number as i64).into()
         } else {
            Json::Decimal(number)
         }
      }
      FieldKind::Boolean => input.flag().into(),
      FieldKind::Choice(_) | FieldKind::Reference(_) => match text {
         "" | NO_REFERENCE => Json::Null,
         name => name.into(),
      },
      // A longer text cannot be typed in the Python editor; here its end is left out.
      FieldKind::Text(most) => text.chars().take(*most).collect::<String>().into(),
      FieldKind::Any | FieldKind::List(..) | FieldKind::Block(_) => {
         let text = if text.is_empty() { "null" } else { text };
         json::parse(text).map_err(|e| StudioError::new(format!("not JSON ({e})")))?
      }
   })
}
