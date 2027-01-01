//! How creatures transform in general, and the values the game gives the rules.

use super::{ITEM_INPUT, TRIGGER_INPUT, TRIGGERS};
use crate::compilers::battle::common::{
   check_keys, flag_or, integer, is_lower_name, joined, name_of, pair, part, position,
};
use crate::compilers::battle::layout::Layout;
use crate::compilers::battle::progression::source_or_empty;
use crate::compilers::ruleset::Range;
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// The trigger a player cannot stop.
pub const UNCANCELLABLE: &str = "item_use";

/// The context value that is the time of day.
pub const TIME_OF_DAY: &str = "time_of_day";

/// Where a context value comes from.
pub const CONTEXT_SOURCES: [&str; 2] = ["game", "clock"];

/// Most context values.
pub const MAX_CONTEXT_VALUES: usize = 8;

/// The values of the time of day, and of a context value without a range.
const BYTE_RANGE: Range = (0, 0xFF);

/// Highest and, negative, lowest context value.
const CONTEXT_LIMIT: i64 = (1 << 30) - 1;

/// The keys of the transformation rules.
const TRANSFORMATION_KEYS: [&str; 6] = [
   "context_values",
   "cancel",
   "blocked",
   "learn",
   "form_role",
   "allow_eggs",
];

/// The keys of a context value.
const CONTEXT_KEYS: [&str; 4] = ["name", "values", "range", "default"];

/// The names of a context value's values, and its range.
fn values_of<'a>(entry: &'a Json, is_clock: bool, at: &str) -> Outcome<(&'a [Json], Range)> {
   if entry.has("values") && entry.has("range") {
      refuse!("{at}: give values (names) or range, not both");
   }

   if let Some(given) = entry.get("values") {
      let is_word = |value: &Json| value.as_text().is_some_and(is_lower_name);
      let Some(values) = given
         .as_array()
         .filter(|values| !values.is_empty() && values.iter().all(is_word))
      else {
         refuse!("{at}.values: a list of lower-case identifiers (value 0 first)");
      };

      if (1..values.len()).any(|index| values[..index].contains(&values[index])) {
         refuse!("{at}.values: a name is given twice");
      }

      return Ok((values, (0, values.len() as i64 - 1)));
   }

   let Some(given) = entry.get("range") else {
      return Ok((&[], BYTE_RANGE));
   };
   let whole = |value: &Json| value.as_integer().or(value.as_bool().map(i64::from));
   let Some([low, high]) = given.as_array().map(Vec::as_slice) else {
      refuse!("{at}.range: [lo, hi]");
   };

   if !matches!((whole(low), whole(high)), (Some(low), Some(high)) if low <= high) {
      refuse!("{at}.range: [lo, hi]");
   }

   let place = format!("{at}.range");
   let range = (
      integer(low, -CONTEXT_LIMIT, CONTEXT_LIMIT, &place)?,
      integer(high, -CONTEXT_LIMIT, CONTEXT_LIMIT, &place)?,
   );

   if is_clock && (range.0 < BYTE_RANGE.0 || range.1 > BYTE_RANGE.1) {
      refuse!("{at}: the clock's time of day is 0 to {}", BYTE_RANGE.1);
   }

   Ok((&[], range))
}

/// Compiles the values the game gives growth rules.
pub fn compile_contexts(source: Option<&Json>, at: &str) -> Outcome<Vec<Json>> {
   let Some(source) = source.filter(|source| !source.is_null()) else {
      return Ok(Vec::new());
   };
   let Some(entries) = source
      .as_array()
      .filter(|entries| entries.len() <= MAX_CONTEXT_VALUES)
   else {
      refuse!("{at}: a list of at most {MAX_CONTEXT_VALUES} context values");
   };
   let mut contexts: Vec<Json> = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let at = format!("{at}[{index}]");
      check_keys(entry, &CONTEXT_KEYS, &at)?;
      let Some(name) = entry.text("name").filter(|name| is_lower_name(name)) else {
         refuse!("{at}.name: a lower-case identifier");
      };
      let is_taken = contexts.iter().any(|other| name_of(other) == name);

      if is_taken || [TRIGGER_INPUT, ITEM_INPUT].contains(&name) {
         refuse!("{at}.name: {} is taken", repr_text(name));
      }

      let is_clock = name == TIME_OF_DAY;
      let (values, range) = values_of(entry, is_clock, &at)?;
      let place = format!("{at}.default");
      let default = match entry.get("default") {
         None => range.0,
         Some(Json::Text(word)) => {
            let found = values.iter().position(|value| value.as_text() == Some(word));
            let Some(number) = found else {
               refuse!(
                  "{place}: one of {}",
                  joined(values.iter().filter_map(Json::as_text), "its values (none named)")
               );
            };
            number as i64
         }
         Some(given) => integer(given, range.0, range.1, &place)?,
      };
      contexts.push(Json::object([
         ("name", name.into()),
         ("values", Json::array(values.iter().cloned())),
         ("range", pair(range)),
         ("default", default.into()),
         ("source", i64::from(is_clock).into()),
      ]));
   }

   Ok(contexts)
}

/// Compiles how creatures transform.
pub fn compile_transformation(source: Option<&Json>, layout: &Layout, at: &str) -> Outcome<Json> {
   let source = source_or_empty(source);
   let at = format!("{at}: transformation");
   check_keys(&source, &TRANSFORMATION_KEYS, &at)?;
   let triggers = source.get("cancel").map_or(Some(Vec::new()), |given| {
      let given = given.as_array()?.iter();
      given
         .map(|trigger| position(&TRIGGERS, Some(trigger)))
         .collect::<Option<Vec<usize>>>()
   });
   let Some(triggers) = triggers else {
      refuse!("{at}.cancel: a list of triggers ({})", TRIGGERS.join(", "));
   };

   if triggers.iter().any(|trigger| TRIGGERS[*trigger] == UNCANCELLABLE) {
      refuse!(
         "{at}.cancel: {} is the item's own logic (it transforms or fails); a player cannot stop it",
         repr_text(UNCANCELLABLE)
      );
   }

   let cancel = triggers.iter().fold(0_i64, |mask, trigger| mask | 1 << trigger);
   let learn = flag_or(&source, "learn", true, &at)?;
   let given = part(&source, "form_role");
   let mut form_role = Json::Null;
   let mut is_stored = false;

   if !given.is_null() {
      let name = given.as_text().unwrap_or_default();
      let own = layout.is_custom(name) || layout.is_unstored(name);
      let Some(role) = layout.any_role(name).filter(|_| own) else {
         refuse!("{at}.form_role: a custom role of the layout (the record's form)");
      };

      if role.count != 1 {
         refuse!(
            "{at}.form_role: {} holds {} elements; a form is one value",
            repr(given),
            role.count
         );
      }

      form_role = role.id.into();
      is_stored = layout.role(name).is_some();
   }

   let contexts = compile_contexts(source.get("context_values"), &format!("{at}.context_values"))?;
   Ok(Json::object([
      ("contexts", Json::Array(contexts)),
      ("cancel", cancel.into()),
      ("learn", learn.into()),
      ("form_role", form_role),
      ("form_role_name", given.clone()),
      ("form_stored", is_stored.into()),
      ("blocked_text", part(&source, "blocked").clone()),
   ]))
}
