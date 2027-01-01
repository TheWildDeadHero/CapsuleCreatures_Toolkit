//! An object's pages: what replaces its fields while conditions hold. The last page whose conditions all hold counts.

use super::fields::{checked, tidy_settings};
use super::{
   CUSTOM, Fields, check_known, follow_route, is_ranged, new_route, object, object_mut, target_mut,
};
use crate::compilers::event_compiler::{MAX_VALUE, MIN_VALUE};
use crate::compilers::object_compiler::SELF_SWITCHES;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::refuse;

/// Most pages of an object.
const MAX_PAGES: usize = 255;

/// The value a variable is compared with when none is given.
const NEW_VALUE: i64 = 1;

/// What a page can replace.
const FIELDS: [&str; 12] = [
   "sprite",
   "facing",
   "movement",
   "range",
   "route",
   "speed",
   "frequency",
   "options",
   "script",
   "trigger",
   "hidden",
   "movement_args",
];

/// What a page's conditions can have.
const CONDITIONS: [&str; 5] = ["flag", "var", "value", "equal", "self"];

/// An object's pages.
pub fn pages(map: &Json, index: i64) -> Outcome<&[Json]> {
   Ok(object(map, index)?.entries("pages"))
}

/// The letters of self switches in their order: one alone, or a list.
fn checked_letters(value: &Json) -> Outcome<Json> {
   let one = std::slice::from_ref(value);
   let given = match value {
      Json::Text(_) => one,
      _ => value.as_array().map_or(&[Json::Null][..], Vec::as_slice),
   };
   let is_letter = |letter: &Json| {
      letter
         .as_text()
         .is_some_and(|letter| SELF_SWITCHES.contains(&letter))
   };

   if !given.iter().all(is_letter) {
      refuse!("a page's self switches are A, B, C or D (or a list of them)");
   }

   let mut letters = SELF_SWITCHES.to_vec();
   letters.retain(|letter| given.iter().any(|given| given.as_text() == Some(letter)));
   Ok(match letters.as_slice() {
      [letter] => (*letter).into(),
      letters => Json::array(letters.iter().copied()),
   })
}

/// Changes a page's conditions.
fn set_conditions(page: &mut Json, conditions: &Fields) -> Outcome<()> {
   check_known(conditions, &CONDITIONS, |unknown| {
      format!("page conditions have no {unknown}")
   })?;
   let old = page.get("when").filter(|when| when.as_object().is_some());
   let mut when = old.cloned().unwrap_or(Json::object([]));

   for (condition, value) in conditions {
      let is_off = |value: &&Json| match *condition {
         "equal" => value.as_bool() == Some(false),
         "self" => value.as_text() == Some("") || value.as_array().is_some_and(Vec::is_empty),
         _ => false,
      };
      let Some(value) = value.as_ref().filter(|value| !is_off(value)) else {
         when.remove(condition);
         continue;
      };

      match *condition {
         "flag" | "var" => {
            if value.as_text().is_none_or(str::is_empty) {
               refuse!("a page's {condition} is a name from the scripts manifest");
            }
         }
         "value" => {
            if !value
               .as_integer()
               .is_some_and(|value| (MIN_VALUE..=MAX_VALUE).contains(&value))
            {
               refuse!("a page's value is {MIN_VALUE}-{MAX_VALUE}");
            }
         }
         "equal" => {
            if value.as_bool() != Some(true) {
               refuse!("a page's equal is true or false");
            }
         }
         _ => {
            when.set(condition, checked_letters(value)?);
            continue;
         }
      }

      when.set(condition, value.clone());
   }

   if !when.has("var") {
      when.remove("value");
      when.remove("equal");
   } else if !when.has("value") {
      when.set("value", NEW_VALUE);
   }

   if !["flag", "var", "self"]
      .iter()
      .any(|condition| when.has(condition))
   {
      refuse!("a page needs a condition: a flag, a variable or self switches");
   }

   page.set("when", when);
   Ok(())
}

/// Drops what a page's other fields make useless; a page that hides its object holds nothing else.
pub(super) fn tidy(page: &mut Json) {
   if page.get("hidden").is_some_and(Json::is_true) {
      if let Some(fields) = page.as_object_mut() {
         fields.retain(|field, _| ["when", "hidden"].contains(&field.as_str()));
      }

      return;
   }

   page.remove("hidden");
   let movement = page.get("movement").map(plain);

   if let Some(movement) = &movement {
      if !is_ranged(movement) {
         page.remove("range");
      }

      if movement != CUSTOM {
         page.remove("route");
      }
   }

   tidy_settings(page, movement.as_deref());

   if movement.as_deref() == Some(CUSTOM) && !page.has("route") {
      page.set("route", new_route());
   }
}

/// Changes what a page replaces; a field taken off is the object's again.
fn set_fields(page: &mut Json, fields: &Fields) -> Outcome<()> {
   check_known(fields, &FIELDS, |unknown| {
      format!("a page has no field(s) {unknown}")
   })?;

   for (field, value) in fields {
      let is_shown = |value: &&Json| *field == "hidden" && value.as_bool() == Some(false);
      let Some(value) = value.as_ref().filter(|value| !is_shown(value)) else {
         page.remove(field);
         continue;
      };
      page.set(field, checked(field, value)?);

      // A page that replaces something shows the object.
      if *field != "hidden" {
         page.remove("hidden");
      }
   }

   follow_route(page, fields);
   tidy(page);
   Ok(())
}

/// Adds a page after the others and gives its index.
pub fn add_page(map: &mut Json, index: i64, conditions: &Fields, fields: &Fields) -> Outcome<usize> {
   if pages(map, index)?.len() >= MAX_PAGES {
      refuse!("an object has at most {MAX_PAGES} pages");
   }

   let mut page = Json::object([]);
   set_conditions(&mut page, conditions)?;
   set_fields(&mut page, fields)?;
   let pages = object_mut(map, index)?.list_or_new("pages");
   pages.push(page);
   Ok(pages.len() - 1)
}

/// Changes a page. Its conditions stay when none are given.
pub fn set_page(
   map: &mut Json,
   index: i64,
   page: i64,
   conditions: Option<&Fields>,
   fields: &Fields,
) -> Outcome<()> {
   let page = target_mut(map, index, Some(page))?;

   if let Some(conditions) = conditions {
      set_conditions(page, conditions)?;
   }

   set_fields(page, fields)
}

/// The place of a page.
fn place_of(map: &Json, index: i64, page: i64) -> Outcome<usize> {
   let count = pages(map, index)?.len();

   match usize::try_from(page).ok().filter(|page| *page < count) {
      Some(page) => Ok(page),
      None => refuse!("object {index} has no page {page}"),
   }
}

/// Moves a page to another place among the object's.
pub fn move_page(map: &mut Json, index: i64, page: i64, to: i64) -> Outcome<()> {
   let from = place_of(map, index, page)?;
   let count = pages(map, index)?.len();
   let Some(to) = usize::try_from(to).ok().filter(|to| *to < count) else {
      refuse!("a page index is 0-{}", count - 1);
   };
   let pages = object_mut(map, index)?.list_or_new("pages");
   let page = pages.remove(from);
   pages.insert(to, page);
   Ok(())
}

/// Removes a page.
pub fn remove_page(map: &mut Json, index: i64, page: i64) -> Outcome<()> {
   let page = place_of(map, index, page)?;
   let object = object_mut(map, index)?;
   let pages = object.list_or_new("pages");
   pages.remove(page);

   if pages.is_empty() {
      object.remove("pages");
   }

   Ok(())
}
