//! What the battle data names of the game's scripts: the scripts its records run, and the flags and variables its
//! expressions read. A rename in the scripts follows into it, saved at once.

use std::path::Path;

use super::outline::OutlineKind;
use crate::compilers::script::battle_data::{
   BATTLE_SCHEMA, CALL_RECORDS, NURSERY_RECORD, STRUCTURE_KEY, STRUCTURE_SCHEMA,
};
use crate::documents::{Document, Workspace};
use crate::json::{self, Json};

/// A step into a manifest.
#[derive(Clone, Debug)]
enum Step {
   Key(String),
   Index(usize),
}

/// A text of the structure manifest.
#[derive(Clone, Debug)]
struct Holder {
   /// The way to it.
   path: Vec<Step>,
   /// Where it is, for the user.
   label: String,
   /// The records its words may start with ("first.knows.surf").
   records: Vec<String>,
   /// For one of a combination, a nursery or the calls, every record that can take part there.
   members: Option<Vec<String>>,
}

/// An expression as a rename sees it.
pub(crate) struct ExpressionPlace<'a> {
   /// The records its words may start with.
   pub records: &'a [String],
   /// For one of a combination, a nursery or the calls, every record that can take part there.
   pub members: Option<&'a [String]>,
}

/// A part of a manifest with the way to it.
#[derive(Clone)]
struct Part<'a> {
   value: &'a Json,
   path: Vec<Step>,
}

impl<'a> Part<'a> {
   fn key(&self, key: &str) -> Option<Self> {
      let value = self.value.get(key)?;
      let mut path = self.path.clone();
      path.push(Step::Key(key.to_string()));
      Some(Self { value, path })
   }

   /// The part behind several keys.
   fn inside(&self, keys: &[&str]) -> Option<Self> {
      keys.iter().try_fold(self.clone(), |part, key| part.key(key))
   }

   /// Every entry of a list.
   fn items(&self, key: &str) -> Vec<Self> {
      let Some(list) = self.key(key) else {
         return Vec::new();
      };
      let entry = |(at, value): (usize, &'a Json)| {
         let mut path = list.path.clone();
         path.push(Step::Index(at));
         Self { value, path }
      };
      let entries = list.value.as_array().map_or(&[][..], Vec::as_slice);
      entries.iter().enumerate().map(entry).collect()
   }

   /// The objects of a list.
   fn records(&self, key: &str) -> Vec<Self> {
      let mut items = self.items(key);
      items.retain(|item| item.value.as_object().is_some());
      items
   }

   fn name(&self) -> String {
      self.value.get("name").map_or("None".to_string(), json::plain)
   }

   /// The text behind some keys, if there is one.
   fn text(&self, keys: &[&str], label: String, records: &[String]) -> Option<Holder> {
      let found = self.inside(keys).filter(|part| part.value.as_text().is_some())?;
      Some(Holder {
         path: found.path,
         label,
         records: records.to_vec(),
         members: (!records.is_empty()).then(|| records.to_vec()),
      })
   }
}

/// Every expression of the structure manifest that may read a flag or a variable.
fn expressions(structure: &Json) -> Vec<Holder> {
   let all = Part {
      value: structure,
      path: Vec::new(),
   };
   let mut found = Vec::new();

   for key in ["when", "hook_when"] {
      found.extend(all.text(&["lead", key], format!("lead.{key}"), &[]));
   }

   for (at, action) in all.records("field_actions").iter().enumerate() {
      let label = format!("field_actions[{at}] {}: requires", action.name());
      found.extend(action.text(&["requires"], label, &[]));
   }

   for method in all.records("combine_methods") {
      found.extend(method_expressions(&method));
   }

   found.extend(nursery_expressions(&all));
   found.extend(call_expressions(&all));
   found
}

/// The expressions of a combination method: its conditions over one record, then those over all of them.
fn method_expressions(method: &Part) -> Vec<Holder> {
   let at = format!("combine_methods {}", method.name());
   let slots = method
      .key("inputs")
      .map_or(Vec::new(), |inputs| inputs.records("slots"));
   let rules = method.records("results");
   let role = |slot: &Part| slot.value.get("role").map_or(String::new(), json::plain);
   let roles: Vec<String> = slots.iter().map(role).collect();
   let mut found: Vec<Holder> = Vec::new();

   for (number, slot) in slots.iter().enumerate() {
      found.extend(slot.text(&["requires"], format!("{at}: slot {number} requires"), &[]));
   }

   for (number, rule) in rules.iter().enumerate() {
      for (input, matcher) in rule.items("recipe").iter().enumerate() {
         let label = format!("{at}: rule {number} input {input} when");
         found.extend(matcher.text(&["when"], label, &[]));
      }
   }

   for condition in &mut found {
      condition.members = Some(roles.clone());
   }

   for (number, slot) in slots.iter().enumerate() {
      found.extend(slot.text(&["quantity"], format!("{at}: slot {number} quantity"), &roles));
   }

   for key in ["odds", "fee"] {
      found.extend(method.text(&[key, "value"], format!("{at}: {key}"), &roles));
   }

   found.extend(method.text(&["level"], format!("{at}: level"), &roles));

   for (number, rule) in rules.iter().enumerate() {
      let label = |part: &str| format!("{at}: rule {number} {part}");

      for key in ["when", "expression", "weight"] {
         found.extend(rule.text(&[key], label(key), &roles));
      }

      found.extend(rule.text(&["chance", "value"], label("chance"), &roles));
      found.extend(rule.text(&["pick"], label("pick"), &roles));
      found.extend(rule.text(&["pick", "where"], label("pick"), &roles));
   }

   for list in method.records("lists") {
      let role = list.value.get("role").map_or("None".to_string(), json::plain);
      found.extend(list.text(&["amount"], format!("{at}: list {role} amount"), &roles));
   }

   found
}

fn nursery_expressions(all: &Part) -> Vec<Holder> {
   let records = [NURSERY_RECORD.to_string()];
   let several = all.value.list("nurseries").is_some();
   let nurseries = if several {
      all.records("nurseries")
   } else {
      all.key("nursery").into_iter().collect()
   };
   let mut found = Vec::new();

   for nursery in nurseries {
      let at = if several {
         format!("nurseries {}", nursery.name())
      } else {
         "nursery".to_string()
      };

      for key in ["gain", "fee"] {
         found.extend(nursery.text(&[key, "value"], format!("{at}.{key}"), &records));
      }
   }

   found
}

fn call_expressions(all: &Part) -> Vec<Holder> {
   const ROWS: [(&str, &[&str]); 6] = [
      ("requires", &["requires"]),
      ("odds", &["odds", "value"]),
      ("fee", &["fee", "value"]),
      ("after", &["arrives", "after"]),
      ("arrive_odds", &["arrives", "odds", "value"]),
      ("rest", &["rest"]),
   ];
   let records = CALL_RECORDS.map(str::to_string);
   let Some(calls) = all.key("calls") else {
      return Vec::new();
   };
   let mut found = Vec::new();

   for list in calls.records("lists") {
      let label = format!("contact list {}: accepts", list.name());
      found.extend(list.text(&["accepts"], label, &records));
   }

   for method in calls.records("methods") {
      let at = format!("call method {}", method.name());

      for (row, keys) in ROWS {
         found.extend(method.text(keys, format!("{at}: {row}"), &records));
      }

      let changes = method.key("changes");
      let moments = changes
         .iter()
         .flat_map(|changes| changes.value.as_object().into_iter().flatten());

      for (moment, _) in moments {
         for change in changes.iter().flat_map(|changes| changes.records(moment)) {
            let role = change.value.get("role").map_or("None".to_string(), json::plain);
            found.extend(change.text(&["value"], format!("{at}: {moment} {role}"), &records));
         }
      }
   }

   found
}

/// Every place of the structure manifest that names a script.
fn script_names(structure: &Json) -> Vec<Holder> {
   let all = Part {
      value: structure,
      path: Vec::new(),
   };
   let mut found = Vec::new();

   for key in ["field_actions", "step_effects"] {
      for (at, record) in all.records(key).iter().enumerate() {
         let label = format!("{key}[{at}] {}: script", record.name());
         found.extend(record.text(&["script"], label, &[]));
      }
   }

   found.extend(all.text(&["eggs", "hatch_script"], "eggs.hatch_script".to_string(), &[]));
   let scripts = all.inside(&["calls", "scripts"]);
   let events = scripts
      .iter()
      .flat_map(|scripts| scripts.value.as_object().into_iter().flatten());

   for (event, _) in events {
      found.extend(all.text(
         &["calls", "scripts", event],
         format!("calls.scripts.{event}"),
         &[],
      ));
   }

   found
}

fn text_at<'a>(manifest: &'a mut Json, path: &[Step]) -> Option<&'a mut Json> {
   path.iter().try_fold(manifest, |at, step| match step {
      Step::Key(key) => at.get_mut(key),
      Step::Index(index) => at.as_array_mut()?.get_mut(*index),
   })
}

/// Whether a piece of an expression is a name, maybe with parts after dots.
fn is_name(piece: &str) -> bool {
   let starts_well = piece.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
   starts_well && piece.split('.').all(|part| !part.is_empty())
}

/// An expression with some of its words replaced; nothing when it holds none of them.
fn with_words_replaced(expression: &str, rename: impl Fn(&str) -> Option<String>) -> Option<String> {
   with_pieces_replaced(expression, |piece| {
      is_name(piece).then(|| rename(piece)).flatten()
   })
}

/// An expression with some of its pieces (letters, digits, "_" and dots without a gap) replaced; nothing when it
/// holds none of them.
pub(crate) fn with_pieces_replaced(
   expression: &str,
   rename: impl Fn(&str) -> Option<String>,
) -> Option<String> {
   let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.';
   let mut out = String::new();
   let mut rest = expression;
   let mut is_found = false;

   while let Some(start) = rest.find(is_part) {
      let word = &rest[start..];
      let word = &word[..word.find(|c| !is_part(c)).unwrap_or(word.len())];
      let renamed = rename(word);
      is_found |= renamed.is_some();
      out.push_str(&rest[..start]);
      out.push_str(renamed.as_deref().unwrap_or(word));
      rest = &rest[start + word.len()..];
   }

   out.push_str(rest);
   is_found.then_some(out)
}

/// Renames a word, also behind a record it may start with.
pub(crate) fn behind_record(
   word: &str,
   records: &[String],
   rename: impl Fn(&str) -> Option<String>,
) -> Option<String> {
   match word.split_once('.') {
      Some((head, own)) if records.iter().any(|record| record == head) => {
         let renamed = Some(own).filter(|own| own.contains('.')).and_then(rename)?;
         Some(format!("{head}.{renamed}"))
      }
      _ => rename(word),
   }
}

/// Lets every expression of a structure manifest follow a rename of its words. Gives the places that hold one;
/// a rename to the same word only finds them.
pub(crate) fn rename_words(
   structure: &mut Json,
   rename: impl Fn(&str, &ExpressionPlace<'_>) -> Option<String>,
) -> Vec<String> {
   let mut found = Vec::new();

   for holder in expressions(structure) {
      let place = ExpressionPlace {
         records: &holder.records,
         members: holder.members.as_deref(),
      };
      let Some(value) = text_at(structure, &holder.path) else {
         continue;
      };
      let text = value.as_text().unwrap_or_default();

      if let Some(changed) = with_words_replaced(text, |word| rename(word, &place)) {
         *value = changed.into();
         found.push(holder.label);
      }
   }

   found
}

/// Renames a script, a flag or a variable in a structure manifest. Gives the places that named it.
fn rename_in(structure: &mut Json, kind: OutlineKind, old: &str, new: &str) -> Vec<String> {
   if kind != OutlineKind::Script {
      let (old, new) = (format!("{}.{old}", kind.word()), format!("{}.{new}", kind.word()));
      return rename_words(structure, |word, place| {
         behind_record(word, place.records, |own| (own == old).then(|| new.clone()))
      });
   }

   let mut found = Vec::new();

   for holder in script_names(structure) {
      if let Some(value) = text_at(structure, &holder.path)
         && value.as_text() == Some(old)
      {
         *value = new.into();
         found.push(holder.label);
      }
   }

   found
}

/// Follows a rename of the scripts into the game's battle data and writes it: the open document when a page has it
/// open. Gives the places that changed; none when the battle data cannot be opened or names nothing of the scripts.
pub fn follow_game_rename(
   battle: &Path,
   workspace: Option<&Workspace>,
   kind: OutlineKind,
   (old, new): (&str, &str),
) -> Vec<String> {
   let is_followed = matches!(
      kind,
      OutlineKind::Script | OutlineKind::Flag | OutlineKind::Variable
   );

   if !is_followed || old == new {
      return Vec::new();
   }

   let structure = json::load(battle)
      .ok()
      .filter(|content| content.text("schema") == Some(BATTLE_SCHEMA))
      .and_then(|content| Some(battle.parent()?.join(content.text(STRUCTURE_KEY)?)))
      .and_then(|file| {
         let open = workspace.and_then(|workspace| workspace.find(&file));
         open.or_else(|| Document::open(&file, STRUCTURE_SCHEMA).ok())
      });
   let Some(structure) = structure else {
      return Vec::new();
   };
   let mut changed = structure.data().clone();
   let found = rename_in(&mut changed, kind, old, new);
   let label = format!("Follow the scripts' rename of {old}");
   let write = |data: &mut Json| {
      *data = changed;
      Ok(())
   };

   if !found.is_empty()
      && structure
         .edit(&label, write)
         .and_then(|()| structure.save())
         .is_err()
   {
      return Vec::new();
   }

   found
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn words_are_replaced_whole_and_behind_records() {
      let records = ["first".to_string()];
      let own = |word: &str| (word == "flag.a").then(|| "flag.b".to_string());
      let replace = |text| with_words_replaced(text, |word| behind_record(word, &records, own));
      assert_eq!(
         replace("flag.a && first.flag.a").as_deref(),
         Some("flag.b && first.flag.b")
      );
      assert_eq!(replace("flag.ab || other.flag.a || 2.5 > 1"), None);
   }
}
