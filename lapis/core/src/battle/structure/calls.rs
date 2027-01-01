//! The contact lists and the call methods. A list keeps creatures outside the party and the boxes; a method is a rule
//! for reaching one of them.

use std::path::Path;

use super::nursery_rules::{first_word, scripts_in};
use super::{moved_place, set_or_remove, swap};
use crate::battle::project::BattleProject;
use crate::battle::renames::records_of;
use crate::compilers::battle::call::{
   CALLS_KEY, DEFAULT_OUT_OF, DIRECTIONS, EVENTS, INCOMING, LISTS_KEY, MAX_LABEL_CHARS, MAX_NAME_CHARS,
   METHODS_KEY, MOMENTS, SCRIPTS_KEY,
};
use crate::compilers::battle::call_preview::{Call, CallPreview};
use crate::compilers::battle::common::is_lower_name;
use crate::compilers::battle::limits::{PLATFORMS, platform_limits};
use crate::compilers::script::Language;
use crate::compilers::script::language::CONTACT_METHOD_KINDS;
use crate::error::Outcome;
use crate::json::{self, Json, plain, repr, repr_text};
use crate::python_text::{is_space, lines};
use crate::refuse;
use crate::scripts::renames::{StatementName, follow_rename};

/// The contacts of a new list.
pub const NEW_CAPACITY: i64 = 20;

/// What can be set of a contact list besides its name, in the order pages show it.
pub const LIST_FIELDS: [&str; 3] = ["label", CAPACITY_KEY, ACCEPTS_KEY];

/// The contacts a list holds.
pub const CAPACITY_KEY: &str = "capacity";

/// What may join a list.
pub const ACCEPTS_KEY: &str = "accepts";

/// What can be set of a call method besides its name, in the order pages show it.
pub const METHOD_FIELDS: [&str; 13] = [
   "label",
   "list",
   DIRECTION_KEY,
   CHECK_KEY,
   "requires",
   "odds",
   "out_of",
   "fee",
   ARRIVES_KEY,
   ARRIVAL_FIELDS[0],
   ARRIVAL_FIELDS[1],
   ARRIVAL_FIELDS[2],
   "rest",
];

/// What only a method whose contacts set out has.
pub const ARRIVAL_FIELDS: [&str; 3] = ["after", "arrive_odds", "arrive_out_of"];

/// What odds are out of, with the odds each belongs to.
pub const OUT_OF_FIELDS: [(&str, &str); 2] = [("out_of", "odds"), ("arrive_out_of", "arrive_odds")];

/// Whether an answered contact sets out.
pub const ARRIVES_KEY: &str = "arrives";

/// Whether a script places the call or a contact calls.
pub const DIRECTION_KEY: &str = "direction";

/// The step effect an incoming call is drawn on.
pub const CHECK_KEY: &str = "check";

/// The moments that need an arrival.
pub const ARRIVAL_MOMENTS: [&str; 2] = [MOMENTS[2], MOMENTS[3]];

const CHANGES_KEY: &str = "changes";
const ROLE_KEY: &str = "role";
const VALUE_KEY: &str = "value";

/// The first word of the script statements about contacts.
const SCRIPT_WORD: &str = "contact";

/// What a method's fields are that hold expressions.
const EXPRESSIONS: [&str; 6] = ["requires", "odds", "fee", "after", "arrive_odds", "rest"];

/// The fields that are parts of an object: the keys to it, and the key there.
const PARTS: [(&str, &[&str], &str); 6] = [
   ("odds", &["odds"], VALUE_KEY),
   ("out_of", &["odds"], "out_of"),
   ("fee", &["fee"], VALUE_KEY),
   ("after", &[ARRIVES_KEY], "after"),
   ("arrive_odds", &[ARRIVES_KEY, "odds"], VALUE_KEY),
   ("arrive_out_of", &[ARRIVES_KEY, "odds"], "out_of"),
];

/// The two kinds of entries of the calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallKind {
   /// The contact lists.
   Lists,
   /// The call methods.
   Methods,
}

impl CallKind {
   /// The calls' key of the entries.
   pub fn key(self) -> &'static str {
      match self {
         Self::Lists => LISTS_KEY,
         Self::Methods => METHODS_KEY,
      }
   }

   /// What one of them is called.
   pub fn word(self) -> &'static str {
      match self {
         Self::Lists => "contact list",
         Self::Methods => "call method",
      }
   }

   fn new_name(self) -> &'static str {
      match self {
         Self::Lists => "contacts",
         Self::Methods => "call",
      }
   }

   /// The most of them every platform takes.
   pub fn most(self) -> i64 {
      let limits = PLATFORMS
         .iter()
         .filter_map(|platform| platform_limits(Some(platform)).ok());
      let most = limits.map(|limits| match self {
         Self::Lists => limits.call_lists,
         Self::Methods => limits.call_methods,
      });
      most.min().unwrap_or_default()
   }

   /// The words after "contact" of the script statements that name one.
   fn statement_kinds(self) -> Outcome<Vec<String>> {
      let words = Language::current()?.words("ContactOp").to_vec();
      let is_own = |word: &String| CONTACT_METHOD_KINDS.contains(&word.as_str()) == (self == Self::Methods);
      Ok(words.into_iter().filter(is_own).collect())
   }
}

/// What a call writes into the contact's record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallChange {
   /// When.
   pub moment: &'static str,
   /// The role.
   pub role: String,
   /// Its new value, an expression.
   pub value: String,
}

/// An expression as its field shows it.
fn shown(value: Option<&Json>) -> String {
   value
      .filter(|value| !value.is_null())
      .map_or(String::new(), plain)
}

/// A text as the structure holds it: a plain number is a number.
pub(super) fn number_or_name(text: &str) -> Json {
   if text.is_empty() || !text.chars().all(|c| c.is_ascii_digit()) {
      return text.into();
   }

   let digits = text.trim_start_matches('0');
   let digits = if digits.is_empty() { "0" } else { digits };
   json::parse(digits).unwrap_or_else(|_| text.into())
}

/// An expression as the structure holds it: a plain number is a number, and an empty one is none.
fn expression(value: &Json) -> Option<Json> {
   let text = shown(Some(value));
   Some(text.trim())
      .filter(|text| !text.is_empty())
      .map(number_or_name)
}

/// A text without the spaces around it; an empty one is none.
fn text_of(value: &Json) -> Option<Json> {
   let text = shown(Some(value));
   Some(text.trim())
      .filter(|text| !text.is_empty())
      .map(|text| text.into())
}

fn whole(value: &Json, what: &str) -> Outcome<Json> {
   let is_fine = match value {
      Json::Integer(number) => *number >= 1,
      Json::BigInteger(_) => !plain(value).starts_with('-'),
      _ => false,
   };

   if !is_fine {
      refuse!("{what}: a whole number 1 or more (got {})", repr(value));
   }

   Ok(value.clone())
}

fn choice<T: AsRef<str>>(value: &Json, choices: &[T], what: &str) -> Outcome<String> {
   let found = value
      .as_text()
      .filter(|text| choices.iter().any(|own| own.as_ref() == *text));

   match found {
      Some(text) => Ok(text.to_string()),
      None => {
         let names: Vec<&str> = choices.iter().map(AsRef::as_ref).collect();
         let names = if names.is_empty() {
            "none there yet".to_string()
         } else {
            names.join(", ")
         };
         refuse!("{what}: one of {names} (got {})", repr(value))
      }
   }
}

/// An object inside a method, with the keys to it.
fn inside<'a>(method: &'a Json, keys: &[&str]) -> Option<&'a Json> {
   let found = keys.iter().try_fold(method, |at, key| at.get(key))?;
   found.as_object().map(|_| found)
}

fn inside_or_new<'a>(method: &'a mut Json, keys: &[&str]) -> &'a mut Json {
   keys.iter().fold(method, |at, key| at.object_or_new(key))
}

fn name_of(entry: &Json) -> String {
   entry.get("name").map_or("None".to_string(), plain)
}

fn is_named(entry: &Json, name: &str) -> bool {
   entry.text("name") == Some(name)
}

fn label_of(entry: &Json, name: &str) -> String {
   let usual = || name.chars().take(MAX_LABEL_CHARS).collect();
   entry.get("label").map_or_else(usual, plain)
}

/// Whether a line of code has a statement of a word and one of some kinds that names an entry.
pub(super) fn names_entry(code: &str, statement: &str, kinds: &[String], name: &str) -> bool {
   let is_word = |c: char| c.is_alphanumeric() || c == '_';
   code.match_indices(statement).any(|(at, word)| {
      let next = |text: &'_ str| {
         let trimmed = text.trim_start_matches(is_space);
         (trimmed.len() < text.len()).then(|| text.len() - trimmed.len())
      };
      let after = &code[at + word.len()..];

      if code[..at].ends_with(is_word) {
         return false;
      }

      let Some(spaces) = next(after) else {
         return false;
      };
      let (kind, rest) = first_word(&after[spaces..]);
      let named = next(rest).map(|spaces| first_word(&rest[spaces..]).0);
      kinds.iter().any(|own| own == kind) && named == Some(name)
   })
}

/// Takes the arrival of a method away, with what changes then.
fn drop_arrival(method: &mut Json) {
   method.remove(ARRIVES_KEY);

   if let Some(changes) = method.get_mut(CHANGES_KEY) {
      for moment in ARRIVAL_MOMENTS {
         changes.remove(moment);
      }
   }

   if method.get(CHANGES_KEY).is_some_and(|changes| !changes.is_true()) {
      method.remove(CHANGES_KEY);
   }
}

/// Writes a part of a method; what holds it is made for it. Odds and a fee without a value go.
fn write_part(method: &mut Json, keys: &[&str], key: &str, value: Option<Json>) {
   let Some((last, before)) = keys.split_last() else {
      return;
   };
   let holder = inside_or_new(method, before);

   if value.is_none() && key == VALUE_KEY {
      holder.remove(last);
   } else {
      set_or_remove(holder.object_or_new(last), key, value);
   }
}

impl BattleProject {
   /// The contact lists or the call methods.
   pub fn call_entries(&self, kind: CallKind) -> Vec<Json> {
      let calls = self.value(CALLS_KEY);
      let entries = calls
         .as_ref()
         .map(|calls| calls.entries(kind.key()))
         .unwrap_or_default();
      let records = entries.iter().filter(|entry| entry.as_object().is_some());
      records.cloned().collect()
   }

   /// Their names.
   pub fn call_names(&self, kind: CallKind) -> Vec<String> {
      self.call_entries(kind).iter().map(name_of).collect()
   }

   /// A contact list or a call method.
   pub fn call_entry(&self, kind: CallKind, name: &str) -> Outcome<Json> {
      let mut entries = self.call_entries(kind).into_iter();

      match entries.find(|entry| is_named(entry, name)) {
         Some(entry) => Ok(entry),
         None => refuse!("no {} {}", kind.word(), repr_text(name)),
      }
   }

   /// A contact list's fields with their usual values, in the order of [`LIST_FIELDS`].
   pub fn contact_list(&self, name: &str) -> Outcome<[(&'static str, Json); 3]> {
      let entry = self.call_entry(CallKind::Lists, name)?;
      Ok([
         (LIST_FIELDS[0], label_of(&entry, name).into()),
         (CAPACITY_KEY, entry.get(CAPACITY_KEY).cloned().unwrap_or(0.into())),
         (ACCEPTS_KEY, shown(entry.get(ACCEPTS_KEY)).into()),
      ])
   }

   /// A call method's fields with their usual values, in the order of [`METHOD_FIELDS`].
   pub fn call_method(&self, name: &str) -> Outcome<Vec<(&'static str, Json)>> {
      let entry = self.call_entry(CallKind::Methods, name)?;
      let text = |key: &str, usual: &str| entry.get(key).map_or(usual.to_string(), plain);
      let value = |field: &str| -> Json {
         if let Some((_, keys, key)) = PARTS.iter().find(|(own, ..)| *own == field) {
            let given = inside(&entry, keys).and_then(|part| part.given(key));
            return if *key == "out_of" {
               given.cloned().unwrap_or(DEFAULT_OUT_OF.into())
            } else {
               shown(given).into()
            };
         }

         match field {
            "label" => label_of(&entry, name).into(),
            DIRECTION_KEY => text(field, DIRECTIONS[0]).into(),
            ARRIVES_KEY => inside(&entry, &[ARRIVES_KEY]).is_some().into(),
            "requires" | "rest" => shown(entry.get(field)).into(),
            _ => text(field, "").into(),
         }
      };
      Ok(METHOD_FIELDS.map(|field| (field, value(field))).to_vec())
   }

   /// What a method's calls write, in the order it is written.
   pub fn call_changes(&self, name: &str) -> Outcome<Vec<CallChange>> {
      let entry = self.call_entry(CallKind::Methods, name)?;
      let changes = inside(&entry, &[CHANGES_KEY]);
      let rows = |moment: &'static str| {
         let rows = changes.map(|changes| changes.entries(moment)).unwrap_or_default();
         let rows = rows.iter().filter(|row| row.as_object().is_some());
         rows.map(move |row| CallChange {
            moment,
            role: row.get(ROLE_KEY).map_or(String::new(), plain),
            value: shown(row.get(VALUE_KEY)),
         })
      };
      Ok(MOMENTS.into_iter().flat_map(rows).collect())
   }

   /// The script an event starts.
   pub fn call_script(&self, event: &str) -> Option<String> {
      let calls = self.value(CALLS_KEY)?;
      let script = inside(&calls, &[SCRIPTS_KEY])?.get(event)?;
      script.is_true().then(|| plain(script))
   }

   fn checked_call_name(&self, kind: CallKind, name: &str, current: Option<&str>) -> Outcome<()> {
      let word = kind.word();

      if name.chars().count() > MAX_NAME_CHARS || !is_lower_name(name) {
         refuse!("a {word}'s name: 1 to {MAX_NAME_CHARS} lower-case letters, digits and _ (a letter first)");
      }

      if Some(name) != current && self.call_names(kind).iter().any(|own| own == name) {
         refuse!("there is already a {word} {}", repr_text(name));
      }

      Ok(())
   }

   /// A free name for a new list or method.
   pub fn new_call_name(&self, kind: CallKind) -> String {
      let taken = self.call_names(kind);
      let first = kind.new_name();
      let numbered = (2..).map(|number| format!("{first}_{number}"));
      let mut names = std::iter::once(first.to_string()).chain(numbered);
      names.find(|name| !taken.contains(name)).unwrap_or_default()
   }

   fn amend_calls(&self, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      self.guarded(|| {
         self.amend(CALLS_KEY, change);
         Ok(())
      })
   }

   fn amend_call_entry(&self, kind: CallKind, name: &str, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      self.call_entry(kind, name)?;
      self.amend_calls(|data| {
         let calls = data.object_or_new(CALLS_KEY);

         if let Some(entry) = records_of(calls, kind.key()).find(|entry| is_named(entry, name)) {
            change(entry);
         }
      })
   }

   fn add_call_entry(&self, kind: CallKind, name: &str, entry: Json) -> Outcome<()> {
      self.checked_call_name(kind, name, None)?;
      let most = kind.most();

      if self.call_entries(kind).len() as i64 >= most {
         refuse!("at most {most} {}s", kind.word());
      }

      self.amend_calls(|data| {
         if !data.has(CALLS_KEY) {
            data.set(CALLS_KEY, Json::object([(LISTS_KEY, Json::Array(Vec::new()))]));
         }

         data.object_or_new(CALLS_KEY).list_or_new(kind.key()).push(entry);
      })
   }

   /// Adds a contact list, inside a step of the battle.
   pub fn add_contact_list(&self, name: &str, capacity: i64) -> Outcome<()> {
      let capacity = whole(&capacity.into(), CAPACITY_KEY)?;
      let entry = Json::object([("name", name.into()), (CAPACITY_KEY, capacity)]);
      self.add_call_entry(CallKind::Lists, name, entry)
   }

   /// Adds a call method that is always answered and free, inside a step of the battle; without a list for the first.
   pub fn add_call_method(&self, name: &str, list: Option<&str>) -> Outcome<()> {
      let lists = self.call_names(CallKind::Lists);
      let Some(first) = lists.first() else {
         refuse!("a call method needs a contact list: add one first");
      };
      let list = list.filter(|list| !list.is_empty()).unwrap_or(first);
      let list = choice(&list.into(), &lists, "list")?;
      let entry = Json::object([("name", name.into()), ("list", list.into())]);
      self.add_call_entry(CallKind::Methods, name, entry)
   }

   /// Removes a contact list or a call method, inside a step of the battle. Refused while a method or the game's
   /// scripts name it. Everything goes with the last list.
   pub fn remove_call_entry(&self, kind: CallKind, name: &str) -> Outcome<()> {
      self.call_entry(kind, name)?;
      let mut users = Vec::new();

      if kind == CallKind::Lists {
         let methods = self.call_entries(CallKind::Methods).into_iter();
         let methods = methods.filter(|method| method.text("list") == Some(name));
         users.extend(methods.map(|method| {
            let name = method.get("name").cloned().unwrap_or_default();
            format!("call method {}", repr(&name))
         }));
      }

      users.extend(self.scripts_with_call_entry(kind, name)?);

      if !users.is_empty() {
         refuse!(
            "{} {} is used by {}",
            kind.word(),
            repr_text(name),
            users.join(", ")
         );
      }

      self.amend_calls(|data| {
         let calls = data.object_or_new(CALLS_KEY);
         let entries = calls.list_or_new(kind.key());

         if let Some(at) = entries.iter().position(|entry| is_named(entry, name)) {
            entries.remove(at);
         }

         if entries.is_empty() {
            match kind {
               CallKind::Lists => data.remove(CALLS_KEY),
               CallKind::Methods => calls.remove(METHODS_KEY),
            };
         }
      })
   }

   /// Renames a contact list or a call method, inside a step of the battle; the methods of a list follow. The scripts
   /// follow with [`BattleProject::follow_call_entry_in_scripts`].
   pub fn rename_call_entry(&self, kind: CallKind, old: &str, new: &str) -> Outcome<()> {
      self.call_entry(kind, old)?;
      self.checked_call_name(kind, new, Some(old))?;
      self.amend_calls(|data| {
         let calls = data.object_or_new(CALLS_KEY);

         if let Some(entry) = records_of(calls, kind.key()).find(|entry| is_named(entry, old)) {
            entry.set("name", new);
         }

         if kind == CallKind::Lists {
            records_of(calls, METHODS_KEY)
               .filter(|method| method.text("list") == Some(old))
               .for_each(|method| method.set("list", new));
         }
      })
   }

   /// Moves a contact list or a call method up or down as far as the list goes, inside a step of the battle.
   pub fn move_call_entry(&self, kind: CallKind, name: &str, distance: isize) -> Outcome<()> {
      self.call_entry(kind, name)?;
      let names = self.call_names(kind);
      let from = names.iter().position(|own| own == name).unwrap_or_default();

      match moved_place(from, distance, names.len()) {
         Some(to) => self.amend_calls(|data| {
            let calls = data.object_or_new(CALLS_KEY);
            swap(calls.list_or_new(kind.key()), from, to);
         }),
         None => Ok(()),
      }
   }

   /// Sets one of [`LIST_FIELDS`], inside a step of the battle; an empty text takes it away.
   pub fn set_contact_list(&self, name: &str, field: &str, value: &Json) -> Outcome<()> {
      self.call_entry(CallKind::Lists, name)?;
      choice(&field.into(), &LIST_FIELDS, "a contact list's value")?;
      let value = match field {
         CAPACITY_KEY => Some(whole(value, field)?),
         ACCEPTS_KEY => expression(value),
         _ => text_of(value),
      };
      self.amend_call_entry(CallKind::Lists, name, |entry| {
         set_or_remove(entry, field, value);
      })
   }

   /// The step effect an incoming method is checked by: its own, one whose name says call, or the first.
   fn incoming_check(&self, method: &Json) -> Outcome<Json> {
      if let Some(check) = method.given(CHECK_KEY) {
         return Ok(check.clone());
      }

      let steps = self.step_effect_names();
      let named = steps.iter().find(|name| name.contains("call"));

      match named.or(steps.first()) {
         Some(name) => Ok(name.as_str().into()),
         None => refuse!("an incoming call needs a step effect for its check (Structure > Step effects)"),
      }
   }

   /// Sets one of [`METHOD_FIELDS`], inside a step of the battle; an empty text takes it away. An incoming call gets a
   /// check and loses its fee, an outgoing one loses its check.
   pub fn set_call_method(&self, name: &str, field: &str, value: &Json) -> Outcome<()> {
      let method = self.call_entry(CallKind::Methods, name)?;
      choice(&field.into(), &METHOD_FIELDS, "a call method's value")?;

      if ARRIVAL_FIELDS.contains(&field) && inside(&method, &[ARRIVES_KEY]).is_none() {
         refuse!(
            "{field}: call method {} has no arrival (set arrives first)",
            repr_text(name)
         );
      }

      let amend = |change: &dyn Fn(&mut Json)| self.amend_call_entry(CallKind::Methods, name, change);

      if field == DIRECTION_KEY {
         let direction = choice(value, &DIRECTIONS, field)?;
         let check = if direction == INCOMING {
            Some(self.incoming_check(&method)?)
         } else {
            None
         };
         let stated = Some(direction.as_str()).filter(|direction| *direction != DIRECTIONS[0]);
         return amend(&|entry| {
            set_or_remove(entry, DIRECTION_KEY, stated.map(Json::from));
            set_or_remove(entry, CHECK_KEY, check.clone());

            if direction == INCOMING {
               entry.remove("fee");
            }
         });
      }

      if field == ARRIVES_KEY {
         let is_on = value.is_true();
         return amend(&|entry| {
            if !is_on {
               drop_arrival(entry);
            } else if !entry.has(ARRIVES_KEY) {
               entry.set(ARRIVES_KEY, Json::object([]));
            }
         });
      }

      if let Some((_, keys, key)) = PARTS.iter().find(|(own, ..)| *own == field) {
         let value = match OUT_OF_FIELDS.iter().find(|(own, _)| *own == field) {
            Some((_, odds)) => {
               let has_odds = inside(&method, keys).is_some_and(|part| part.given(VALUE_KEY).is_some());

               if !has_odds {
                  refuse!("{field}: set {odds} first");
               }

               Some(whole(value, field)?).filter(|value| *value != DEFAULT_OUT_OF.into())
            }
            None => expression(value),
         };
         return amend(&|entry| write_part(entry, keys, key, value.clone()));
      }

      match field {
         "list" => {
            choice(value, &self.call_names(CallKind::Lists), field)?;
         }
         CHECK_KEY => {
            choice(value, &self.step_effect_names(), field)?;
         }
         _ => {}
      }

      let value = if EXPRESSIONS.contains(&field) {
         expression(value)
      } else {
         text_of(value)
      };
      amend(&|entry| set_or_remove(entry, field, value.clone()))
   }

   /// Adds a change after the moment's others, inside a step of the battle.
   pub fn add_call_change(&self, name: &str, moment: &str, role: &str, value: &str) -> Outcome<()> {
      self.call_entry(CallKind::Methods, name)?;
      choice(&moment.into(), &MOMENTS, "moment")?;
      choice(&role.into(), &self.egg_role_choices(), ROLE_KEY)?;
      let value = change_value(value)?;
      self.amend_call_entry(CallKind::Methods, name, |entry| {
         let changes = entry.object_or_new(CHANGES_KEY);
         let change = Json::object([(ROLE_KEY, role.into()), (VALUE_KEY, value)]);
         changes.list_or_new(moment).push(change);
      })
   }

   /// The moment of a change and its place in the moment's list.
   fn call_change_place(&self, name: &str, index: i64) -> Outcome<(&'static str, usize)> {
      let changes = self.call_changes(name)?;
      let found = usize::try_from(index).ok().filter(|index| *index < changes.len());
      let Some(index) = found else {
         refuse!(
            "call method {} has no change {index} ({} changes, counted from 0)",
            repr_text(name),
            changes.len()
         );
      };
      let moment = changes[index].moment;
      let first = changes.iter().position(|change| change.moment == moment);
      Ok((moment, index - first.unwrap_or_default()))
   }

   /// Sets the value of a change by its place, inside a step of the battle.
   pub fn set_call_change(&self, name: &str, index: i64, value: &str) -> Outcome<()> {
      let (moment, place) = self.call_change_place(name, index)?;
      let value = change_value(value)?;
      self.amend_call_entry(CallKind::Methods, name, |entry| {
         let changes = entry.object_or_new(CHANGES_KEY);

         if let Some(change) = records_of(changes, moment).nth(place) {
            change.set(VALUE_KEY, value);
         }
      })
   }

   /// Removes a change by its place, inside a step of the battle.
   pub fn remove_call_change(&self, name: &str, index: i64) -> Outcome<()> {
      let (moment, place) = self.call_change_place(name, index)?;
      self.amend_call_entry(CallKind::Methods, name, |entry| {
         let changes = entry.object_or_new(CHANGES_KEY);
         let rows = changes.list_or_new(moment);

         if place < rows.len() {
            rows.remove(place);
         }

         if rows.is_empty() {
            changes.remove(moment);
         }

         if !changes.is_true() {
            entry.remove(CHANGES_KEY);
         }
      })
   }

   /// Sets the script an event starts, or none, inside a step of the battle.
   pub fn set_call_script(&self, event: &str, script: Option<&str>) -> Outcome<()> {
      choice(&event.into(), &EVENTS, "event")?;

      if self.call_entries(CallKind::Lists).is_empty() {
         refuse!("the structure has no contact lists: add one first");
      }

      let script = script.filter(|script| !script.is_empty());

      if let Some(script) = script {
         choice(&script.into(), &self.game_script_names().scripts, "script")?;
      }

      self.amend_calls(|data| {
         let calls = data.object_or_new(CALLS_KEY);
         let mut kept = Json::object([]);

         for own in EVENTS {
            let now = if own == event {
               script.map(Json::from)
            } else {
               let given = inside(calls, &[SCRIPTS_KEY]).and_then(|scripts| scripts.get(own));
               given.filter(|script| script.is_true()).cloned()
            };

            if let Some(now) = now {
               kept.set(own, now);
            }
         }

         set_or_remove(calls, SCRIPTS_KEY, Some(kept).filter(Json::is_true));
      })
   }

   /// The lines of the game's scripts that name a contact list or a call method.
   pub fn scripts_with_call_entry(&self, kind: CallKind, name: &str) -> Outcome<Vec<String>> {
      let manifest = self.scripts_manifest();
      let Some(folder) = manifest.as_deref().and_then(Path::parent) else {
         return Ok(Vec::new());
      };
      let kinds = kind.statement_kinds()?;
      let mut found = Vec::new();

      for path in scripts_in(folder) {
         let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
         };
         let file = path.strip_prefix(folder).unwrap_or(&path).to_string_lossy();
         let file = file.replace(std::path::MAIN_SEPARATOR, "/");
         let named = lines(&text).into_iter().zip(1..);
         let named = named.filter(|(line, _)| {
            let code = line.split("//").next().unwrap_or_default();
            names_entry(code, SCRIPT_WORD, &kinds, name)
         });
         found.extend(named.map(|(_, number)| format!("{file}: line {number}")));
      }

      Ok(found)
   }

   /// Renames a contact list or a call method in the game's scripts, which are saved at once. Gives the places.
   pub fn follow_call_entry_in_scripts(&self, kind: CallKind, old: &str, new: &str) -> Outcome<Vec<String>> {
      let kinds = kind.statement_kinds()?;
      let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
      let name = StatementName {
         word: SCRIPT_WORD,
         kinds: &kinds,
         ..StatementName::default()
      };
      let places = follow_rename(self.scripts_manifest().as_deref(), &name, old, new);
      Ok(places.iter().map(|place| format!("scripts: {place}")).collect())
   }

   /// A creature for a preview: its own roles are as a new one has them, unless they are given.
   pub fn test_contact(&self, species: &str, level: i64, roles: &[(String, i64)]) -> Json {
      let mut record = Json::object([("species", species.into()), ("level", level.into())]);
      let layout = self.value("monster_layout");
      let listed = layout
         .as_ref()
         .map(|layout| layout.entries("roles"))
         .unwrap_or_default();

      for role in listed {
         if let (Some(name), Some(default)) = (role.get("custom"), role.get("default")) {
            record.set(&plain(name), default.clone());
         }
      }

      for (role, value) in roles {
         record.set(role, *value);
      }

      record
   }

   /// What a call would be before any draw.
   pub fn preview_call(&self, method: &str, call: &Call) -> Outcome<CallPreview> {
      match self.compile(None) {
         Ok(battle) => battle.call_preview(method, call),
         Err(_) => refuse!("the battle data does not compile"),
      }
   }

   /// The calls as text, a line each.
   pub fn call_lines(&self) -> Outcome<Vec<String>> {
      let text = |fields: &[(&str, Json)]| {
         let given = fields.iter().filter(|(_, value)| *value != "".into());
         let words = given.map(|(field, value)| match value {
            Json::Bool(is_on) => format!("{field} {is_on}"),
            value => format!("{field} {}", plain(value)),
         });
         words.collect::<Vec<_>>().join(", ")
      };
      let lists = self.call_names(CallKind::Lists);

      if lists.is_empty() {
         return Ok(vec!["calls: none".to_string()]);
      }

      let mut lines = Vec::new();

      for name in &lists {
         lines.push(format!("list {name}: {}", text(&self.contact_list(name)?)));
      }

      for name in &self.call_names(CallKind::Methods) {
         let fields = self.call_method(name)?;
         let value = |field: &str| {
            fields
               .iter()
               .find(|(own, _)| *own == field)
               .map(|(_, value)| value)
         };
         let has_arrival = value(ARRIVES_KEY).is_some_and(Json::is_true);
         let is_useless = |field: &str| {
            let odds = OUT_OF_FIELDS.iter().find(|(own, _)| *own == field);
            (ARRIVAL_FIELDS.contains(&field) && !has_arrival)
               || odds.is_some_and(|(_, odds)| value(odds) == Some(&"".into()))
         };
         let shown: Vec<(&str, Json)> = fields
            .iter()
            .filter(|(field, _)| !is_useless(field))
            .cloned()
            .collect();
         lines.push(format!("method {name}: {}", text(&shown)));

         for (at, change) in self.call_changes(name)?.iter().enumerate() {
            let CallChange { moment, role, value } = change;
            lines.push(format!("   {at}: {moment}: {role} = {value}"));
         }
      }

      let scripts = EVENTS
         .iter()
         .filter_map(|event| Some(format!("{event} {}", self.call_script(event)?)));
      let scripts: Vec<String> = scripts.collect();
      lines.push(format!("scripts: {}", super::listed(&scripts)));
      Ok(lines)
   }
}

fn change_value(value: &str) -> Outcome<Json> {
   match expression(&value.into()) {
      Some(value) => Ok(value),
      None => refuse!("a change needs a value: a number or an expression"),
   }
}
