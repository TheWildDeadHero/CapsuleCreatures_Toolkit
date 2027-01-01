//! A JSON file shown as a tree, read-only: what a page shows for a file its editor cannot open.

use std::collections::BTreeSet;
use std::path::Path;

use super::form::{Element, Input, Kind, Row};
use crate::documents::{DataFile, Part};
use crate::error::Outcome;

/// The tree's name.
const TREE: &str = "data.tree";

/// The name of the button that closes the view.
const CLOSE: &str = "data.close";

/// Parts the numbers of a row's key.
const PLACE_MARK: char = '.';

/// The view of a file.
pub struct DataView {
   file: DataFile,
   open: BTreeSet<Vec<usize>>,
   chosen: String,
}

/// What an input did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataDeed {
   /// It is not for the view.
   None,
   /// The view changed.
   Changed,
   /// The view should go.
   Close,
}

fn key_of(place: &[usize]) -> String {
   let numbers: Vec<String> = place.iter().map(ToString::to_string).collect();
   numbers.join(&PLACE_MARK.to_string())
}

fn place_of(key: &str) -> Option<Vec<usize>> {
   key.split(PLACE_MARK).map(|number| number.parse().ok()).collect()
}

impl DataView {
   /// Reads a file.
   pub fn open(path: &Path) -> Outcome<Self> {
      Ok(Self {
         file: DataFile::open(path)?,
         open: BTreeSet::new(),
         chosen: String::new(),
      })
   }

   /// The file.
   pub fn file(&self) -> &DataFile {
      &self.file
   }

   fn add_rows(&self, part: Part<'_>, place: &mut Vec<usize>, rows: &mut Vec<Row>) {
      for at in 0..part.len() {
         let Some((name, child)) = part.child(at) else {
            continue;
         };
         place.push(at);
         let mut row = Row::new(key_of(place), [name, child.summary()]).below(place.len() - 1);
         let is_open = self.open.contains(place);

         if !child.is_empty() {
            row = row.grouping(is_open);
         }

         rows.push(row);

         if is_open {
            self.add_rows(child, place, rows);
         }

         place.pop();
      }
   }

   /// What it shows.
   pub fn form(&self) -> Element {
      let mut rows = Vec::new();
      self.add_rows(Part::Value(&self.file.data), &mut Vec::new(), &mut rows);
      let columns = ["Key", "Value"].map(|title| (title, Default::default()));
      Element::group(
         Kind::Column,
         "data",
         vec![
            Element::text("data.banner", self.file.banner()),
            Element::table(TREE, &self.chosen, columns, rows).growing(),
            Element::group(
               Kind::Row,
               "data.buttons",
               vec![Element::button(CLOSE, "Close", "Back to the page")],
            ),
         ],
      )
      .growing()
   }

   /// Takes what the user did.
   pub fn input(&mut self, id: &str, input: &Input) -> DataDeed {
      match (id, input) {
         (CLOSE, _) => return DataDeed::Close,
         (TREE, Input::Value(key)) => self.chosen.clone_from(key),
         (TREE, Input::OpenRow(key, is_open)) => match place_of(key) {
            Some(place) if *is_open => {
               self.open.insert(place);
            }
            Some(place) => {
               self.open.remove(&place);
            }
            None => return DataDeed::None,
         },
         _ => return DataDeed::None,
      }

      DataDeed::Changed
   }
}
