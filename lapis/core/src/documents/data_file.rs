//! Any JSON file as a tree to look at, for files no editor of the Studio opens.

use std::fs;
use std::path::{Path, PathBuf};

use super::schemas;
use crate::compilers::manifest_paths::resolved;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json, format_flat};
use crate::refuse;

/// Characters of a value a line shows.
const SUMMARY_LENGTH: usize = 80;

/// Entries shown below one line; more are put in groups of so many.
pub const GROUP_SIZE: usize = 200;

/// A JSON file that is only shown.
#[derive(Clone, Debug)]
pub struct DataFile {
   /// The file.
   pub path: PathBuf,
   /// What it holds.
   pub data: Json,
   /// Its size in bytes.
   pub size: usize,
}

/// Something in a file: a value, or some entries of one.
#[derive(Clone, Copy, Debug)]
pub enum Part<'a> {
   /// A value.
   Value(&'a Json),
   /// Entries of an object or a list: the first, and the one after the last.
   Group(&'a Json, usize, usize),
}

impl DataFile {
   /// Reads a file.
   pub fn open(path: &Path) -> Outcome<Self> {
      let name = path.file_name().unwrap_or_default().to_string_lossy();
      let named = |problem: String| StudioError::new(format!("{name}: {problem}"));
      let bytes = fs::read(path).map_err(|problem| named(system_message(&problem, path)))?;
      let Ok(text) = std::str::from_utf8(&bytes) else {
         refuse!("{name}: the file is not UTF-8 text");
      };
      let data = json::parse(text).map_err(|problem| named(problem.to_string()))?;
      Ok(Self {
         path: resolved(path),
         data,
         size: bytes.len(),
      })
   }

   /// What it says it is.
   pub fn schema(&self) -> Option<&str> {
      self.data.text("schema")
   }

   /// Whether an editor of the Studio opens such files.
   pub fn is_editable(&self) -> bool {
      self
         .schema()
         .is_some_and(|schema| schemas::empty(schema).is_some())
   }

   /// What the file is, for people.
   pub fn banner(&self) -> String {
      let what = match self.schema().filter(|schema| !schema.is_empty()) {
         Some(schema) => format!("schema {schema}"),
         None => "no schema".to_string(),
      };
      let owner = if self.is_editable() {
         "a studio editor opens it for editing"
      } else {
         "no studio editor: importer / game data, shown read-only"
      };
      format!(
         "{} ({} bytes, {what}): read-only here; {owner}",
         self.path.file_name().unwrap_or_default().to_string_lossy(),
         self.size
      )
   }

   /// The part at a place: the numbers of the entries to go through from the top.
   pub fn part(&self, place: &[usize]) -> Option<Part<'_>> {
      let mut part = Part::Value(&self.data);

      for &at in place {
         part = part.child(at)?.1;
      }

      Some(part)
   }
}

/// How many entries a value has.
fn count(value: &Json) -> usize {
   match value {
      Json::Array(items) => items.len(),
      Json::Object(entries) => entries.len(),
      _ => 0,
   }
}

fn entry(value: &Json, at: usize) -> Option<(String, Part<'_>)> {
   match value {
      Json::Array(items) => Some((format!("[{at}]"), Part::Value(items.get(at)?))),
      Json::Object(entries) => {
         let (key, value) = entries.get_index(at)?;
         Some((key.clone(), Part::Value(value)))
      }
      _ => None,
   }
}

impl<'a> Part<'a> {
   /// How many lines are below it.
   pub fn len(self) -> usize {
      match self {
         Self::Value(value) => match count(value) {
            entries if entries > GROUP_SIZE => entries.div_ceil(GROUP_SIZE),
            entries => entries,
         },
         Self::Group(_, start, end) => end - start,
      }
   }

   /// Whether nothing is below it.
   pub fn is_empty(self) -> bool {
      self.len() == 0
   }

   /// A line below it: its name and what it is.
   pub fn child(self, at: usize) -> Option<(String, Part<'a>)> {
      match self {
         Self::Value(value) if count(value) > GROUP_SIZE => {
            let start = at * GROUP_SIZE;
            let end = (start + GROUP_SIZE).min(count(value));
            let name = if value.as_array().is_some() {
               format!("[{start}-{}]", end.saturating_sub(1))
            } else {
               format!("{start}-{} (keys)", end.saturating_sub(1))
            };
            (start < end).then_some((name, Self::Group(value, start, end)))
         }
         Self::Value(value) => entry(value, at),
         Self::Group(value, start, end) => {
            let at = start + at;
            (at < end).then(|| entry(value, at)).flatten()
         }
      }
   }

   /// What stands beside its name.
   pub fn summary(self) -> String {
      match self {
         Self::Group(value, start, end) => format!("({} of {})", end - start, count(value)),
         Self::Value(Json::Object(entries)) => format!("{{{} keys}}", entries.len()),
         Self::Value(Json::Array(items)) => format!("[{} items]", items.len()),
         Self::Value(value) => {
            let text = format_flat(value);

            if text.chars().count() <= SUMMARY_LENGTH {
               return text;
            }

            let start: String = text.chars().take(SUMMARY_LENGTH - 1).collect();
            start + "…"
         }
      }
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn puts_many_entries_in_groups() {
      let file = DataFile {
         path: PathBuf::from("a.json"),
         data: Json::object([("rows", Json::array(0..450)), ("name", "x".repeat(90).into())]),
         size: 1,
      };
      let rows = file.part(&[0]).expect("the rows are there");
      assert_eq!(rows.len(), 3);
      assert_eq!(rows.summary(), "[450 items]");
      let (name, last) = rows.child(2).expect("the last group is there");
      assert_eq!((name.as_str(), last.len()), ("[400-449]", 50));
      assert_eq!(last.summary(), "(50 of 450)");
      let (name, value) = last.child(1).expect("the entry is there");
      assert_eq!((name.as_str(), value.summary().as_str()), ("[401]", "401"));
      assert_eq!(
         file.part(&[1]).map(|name| name.summary().chars().count()),
         Some(80)
      );
      assert!(file.banner().contains("no schema"));
   }
}
