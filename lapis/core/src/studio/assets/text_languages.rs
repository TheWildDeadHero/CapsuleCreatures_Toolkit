//! The texts of a table beside those of the other languages, with what is missing.

use std::collections::BTreeSet;
use std::path::Path;

use super::session::AssetSession;
use crate::assets::asset_tables::{self, EVERY_LANGUAGE, LANGUAGE_KEYS, OpenTables, TableRef};
use crate::compilers::manifest_paths::resolved;
use crate::documents::DocumentRef;
use crate::studio::form::{CellForm, Element, Row, Tone};
use crate::texts::tables;

/// What a missing text says.
const MISSING_TEXT: &str = "(missing)";

/// Missing keys that are named.
const MISSING_SHOWN: usize = 8;

/// Languages that make the others worth showing.
const SEVERAL: usize = 2;

/// The languages of the manifest's tables, side by side.
#[derive(Clone, Debug, Default)]
pub struct Languages {
   titles: Vec<String>,
   rows: Vec<Row>,
   /// What a build takes and which keys each language lacks.
   pub summary: String,
}

impl Languages {
   /// The texts as a table; `chosen` is the key shown.
   pub fn table(&self, id: &str, chosen: Option<&str>) -> Element {
      let titles = std::iter::once("Key".to_string()).chain(self.titles.iter().cloned());
      let columns = titles.map(|title| (title, CellForm::Text));
      Element::table(
         id,
         chosen.unwrap_or_default(),
         columns.collect::<Vec<_>>(),
         self.rows.clone(),
      )
      .growing()
   }
}

/// Every table of the manifest, when there are several languages.
fn open_all(session: &AssetSession, refs: &[TableRef]) -> OpenTables {
   let named: BTreeSet<&str> = refs
      .iter()
      .map(|table| table.language.as_str())
      .filter(|language| !language.is_empty())
      .collect();

   if named.len() < SEVERAL {
      return OpenTables::default();
   }

   refs
      .iter()
      .filter_map(|table| Some((table.path.clone(), session.table(&table.path).ok()?)))
      .collect()
}

/// A text of a table on one line.
fn text_of(open: &OpenTables, path: &Path, key: &str) -> String {
   let row = open
      .get(path)
      .and_then(|table| tables::entry(&table.data(), key).ok());
   row.map(|row| row.text.replace('\n', "\\n")).unwrap_or_default()
}

/// The languages beside a table's texts.
pub fn languages_of(
   session: &AssetSession,
   refs: &[TableRef],
   table: &DocumentRef,
   missing_only: bool,
) -> Languages {
   let language = |table: &DocumentRef| table.data().text("language").unwrap_or_default().to_string();
   let mut open = open_all(session, refs);

   if open.is_empty() {
      open.insert(resolved(table.path()), table.clone());
   }

   let matrix = asset_tables::key_matrix(&open);
   let mut names: BTreeSet<String> = open.values().map(language).collect();
   names.remove(EVERY_LANGUAGE);

   if names.is_empty() {
      names.insert(language(table));
   }

   let data = session.document.data();
   let file = session.document.path();
   let known = session.open_tables();
   let build = asset_tables::build_language(&data, file, None, &known).filter(|build| !build.is_empty());
   let fallback = asset_tables::language_setting(&data, LANGUAGE_KEYS[1])
      .ok()
      .flatten();
   let mut rows = Vec::new();

   for key in tables::rows(&table.data()).into_iter().map(|row| row.key) {
      let by = matrix.get(&key).cloned().unwrap_or_default();
      let is_everywhere = by.contains_key(EVERY_LANGUAGE);

      if missing_only && (is_everywhere || names.iter().all(|name| by.contains_key(name))) {
         continue;
      }

      let mut tone = Tone::Plain;
      let mut cells = vec![key.clone()];
      cells.extend(names.iter().map(|name| {
         if let Some(path) = by.get(name).or_else(|| by.get(EVERY_LANGUAGE)) {
            return text_of(&open, path, &key);
         }

         let filled = fallback
            .filter(|fallback| fallback != name)
            .and_then(|fallback| Some((fallback, by.get(fallback)?)));

         match filled {
            Some((fallback, path)) => {
               if tone == Tone::Plain {
                  tone = Tone::Faint;
               }

               format!("({fallback}) {}", text_of(&open, path, &key))
            }
            None => {
               tone = Tone::Problem;
               MISSING_TEXT.to_string()
            }
         }
      }));
      rows.push(Row::new(key, cells).toned(tone));
   }

   let listed: Vec<&str> = names.iter().map(String::as_str).collect();
   let listed = listed.join(", ");
   let mut summary = format!(
      "Languages: {}; a build takes {}",
      if listed.is_empty() { "none" } else { &listed },
      build.as_deref().unwrap_or("no language")
   );

   if let Some(fallback) = fallback {
      summary += &format!(", fallback {fallback}");
   }

   if let Some(problem) = asset_tables::language_problem(&data, file, None, &known) {
      summary += &format!("\nerror: {problem}");
   }

   for (language, missing) in asset_tables::missing_translations(&open) {
      let filled = asset_tables::fallback_keys(&open, &language, fallback).len();
      let note = match fallback.filter(|_| filled > 0) {
         Some(fallback) => format!(" ({filled} from {fallback})"),
         None => String::new(),
      };
      let shown = missing[..missing.len().min(MISSING_SHOWN)].join(", ");
      let more = if missing.len() > MISSING_SHOWN { "..." } else { "" };
      summary += &format!("\n{language} lacks {} keys{note}: {shown}{more}", missing.len());
   }

   let titles = names.into_iter().map(|name| {
      if Some(&name) == build.as_ref() {
         format!("{name} (build)")
      } else {
         name
      }
   });
   Languages {
      titles: titles.collect(),
      rows,
      summary,
   }
}
