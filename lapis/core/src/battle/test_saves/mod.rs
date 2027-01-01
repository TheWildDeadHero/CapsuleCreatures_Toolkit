//! Test saves: a bag, boxes, nurseries, step counters and the game's own data to try a battle with, written as the
//! engine's saves are.

mod boxes;
mod counters;
mod game_block;
mod nurseries;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::game_files;
use super::items::POCKET_KEY;
use super::kinds::Kind;
use super::project::BattleProject;
use crate::compilers::battle::common::name_of;
use crate::compilers::battle::save_layout::{SavedData, assemble, sections_of, set_game_section};
use crate::documents::{Document, DocumentRef};
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{Json, Layout, plain, repr, repr_text};
use crate::refuse;

pub use boxes::{BoxedCreature, NEW_LEVEL};
pub use game_block::{ROW_BYTES, bytes_of_hex};
pub use nurseries::{HeldCreature, MAX_LEVEL, WaitingResult};

/// The schema of test saves.
pub const SCHEMA: &str = "capsule.testsave/1";

/// The folder of test saves in a game.
pub const FOLDER: &str = "testsaves";

/// What ends a test save's file name.
const SUFFIX: &str = ".json";

/// A test save's key of its bag.
const POCKETS_KEY: &str = "pockets";

const ITEM_KEY: &str = "item";
const COUNT_KEY: &str = "count";

/// The number of a save's copy.
const SEQUENCE: u32 = 1;

/// How a test save is printed.
const PRINTED: Layout = Layout {
   indent: Some(1),
   ascii: true,
};

/// A test save with the battle it is for.
#[derive(Clone)]
pub struct TestSave {
   project: Rc<BattleProject>,
   document: DocumentRef,
}

/// A whole number as Python counts them: also true and false.
fn whole(value: Option<&Json>) -> Option<i64> {
   let value = value?;
   value.as_integer().or_else(|| value.as_bool().map(i64::from))
}

/// The value of a key as text; "None" without one.
fn shown(entry: &Json, key: &str) -> String {
   entry.get(key).map_or("None".to_string(), plain)
}

/// The value of a key as a problem names it.
fn quoted(entry: &Json, key: &str) -> String {
   entry.get(key).map_or("None".to_string(), repr)
}

/// Checks a whole number.
fn check_whole(value: i64, (lowest, highest): (i64, i64), what: &str) -> Outcome<()> {
   if !(lowest..=highest).contains(&value) {
      refuse!("{what}: {lowest} to {highest} (got {value})");
   }

   Ok(())
}

impl BattleProject {
   /// The folder of the game's test saves.
   pub fn test_save_folder(&self) -> PathBuf {
      game_files::game_folder(self.battle().path()).join(FOLDER)
   }

   /// The game's test saves, by name.
   pub fn test_save_paths(&self) -> Vec<PathBuf> {
      let files = std::fs::read_dir(self.test_save_folder())
         .into_iter()
         .flatten()
         .flatten();
      let is_save = |path: &PathBuf| path.to_string_lossy().ends_with(SUFFIX);
      let mut paths: Vec<PathBuf> = files.map(|file| file.path()).filter(is_save).collect();
      paths.sort();
      paths
   }

   /// The names of the game's test saves.
   pub fn test_save_names(&self) -> Vec<String> {
      let stem = |path: &PathBuf| Some(path.file_stem()?.to_string_lossy().into_owned());
      self.test_save_paths().iter().filter_map(stem).collect()
   }

   fn species_words(&self) -> Vec<String> {
      let species = self.list(Kind::Species.key());
      let entries = species.iter().filter(|entry| entry.as_object().is_some());
      entries.map(|entry| shown(entry, "name")).collect()
   }

   fn check_species(&self, species: &str) -> Outcome<()> {
      if !self.species_words().iter().any(|own| own == species) {
         refuse!("no species {}", repr_text(species));
      }

      Ok(())
   }
}

impl TestSave {
   /// Makes an empty test save.
   pub fn create(project: &Rc<BattleProject>, name: &str) -> Outcome<Self> {
      let stem = name.trim();
      let stem = stem.strip_suffix(SUFFIX).unwrap_or(stem);
      let is_plain = Path::new(stem)
         .file_name()
         .is_some_and(|own| own.to_str() == Some(stem));

      if stem.is_empty() || !is_plain || stem.starts_with('.') {
         refuse!(
            "{}: a test save's name is a plain file name (no folders)",
            repr_text(name)
         );
      }

      let path = project.test_save_folder().join(format!("{stem}{SUFFIX}"));

      if path.exists() {
         refuse!("{stem}{SUFFIX} already exists");
      }

      let data = Json::object([("schema", SCHEMA.into()), (POCKETS_KEY, Json::object([]))]);
      let document = Document::new(data, &path, SCHEMA)?;
      document.save()?;
      Ok(Self::of(project, document))
   }

   /// Opens a test save by its name, or by a path.
   pub fn open(project: &Rc<BattleProject>, name: &str) -> Outcome<Self> {
      let given = Path::new(name);
      let is_name = !given.is_absolute() && given.components().count() == 1;
      let path = if is_name {
         let suffix = if given.extension().is_some() { "" } else { SUFFIX };
         project.test_save_folder().join(format!("{name}{suffix}"))
      } else {
         given.to_path_buf()
      };
      Ok(Self::of(project, Document::open(&path, SCHEMA)?))
   }

   /// A test save of an open document.
   pub fn of(project: &Rc<BattleProject>, document: DocumentRef) -> Self {
      Self {
         project: project.clone(),
         document,
      }
   }

   /// The document.
   pub fn document(&self) -> &DocumentRef {
      &self.document
   }

   /// The items of each pocket.
   pub fn bag(&self) -> Vec<(String, Vec<Json>)> {
      let data = self.document.data();
      let pockets = data
         .get(POCKETS_KEY)
         .and_then(Json::as_object)
         .into_iter()
         .flatten();
      let slots = |(name, slots): (&String, &Json)| {
         let slots = slots.as_array()?.iter().filter(|slot| slot.as_object().is_some());
         Some((name.clone(), slots.cloned().collect()))
      };
      pockets.filter_map(slots).collect()
   }

   /// Puts some of an item into its pocket. Gives how many are there now.
   pub fn put(&self, item: &str, count: i64) -> Outcome<i64> {
      let pocket = self.project.item_field(item, POCKET_KEY)?;

      if pocket.is_null() {
         refuse!("{} has no pocket (it cannot go into the bag)", repr_text(item));
      }

      if count < 1 {
         refuse!("a count is 1 or more (got {count})");
      }

      let pocket = plain(&pocket);
      let rows = self.project.pockets();
      let Some(row) = rows.iter().find(|row| row.name == pocket) else {
         refuse!("no pocket {}", repr_text(&pocket));
      };
      self.document.amend(|save| {
         let slots = save.object_or_new(POCKETS_KEY).list_or_new(&pocket);
         let slot = slots.iter().position(|slot| slot.text(ITEM_KEY) == Some(item));
         let held = slot
            .and_then(|slot| whole(slots[slot].get(COUNT_KEY)))
            .unwrap_or_default();
         let total = held + count;

         if total > row.quantity_max {
            refuse!("{pocket} holds at most {} of one item", row.quantity_max);
         }

         match slot {
            Some(slot) => slots[slot].set(COUNT_KEY, total),
            None if slots.len() as i64 >= row.capacity => {
               refuse!("{pocket} is full ({} slots)", row.capacity)
            }
            None => slots.push(Json::object([(ITEM_KEY, item.into()), (COUNT_KEY, total.into())])),
         }

         Ok(total)
      })
   }

   /// Takes some of an item, or all of it. Gives how many are left.
   pub fn take(&self, item: &str, count: Option<i64>) -> Outcome<i64> {
      self.document.amend(|save| {
         let pockets = save.get_mut(POCKETS_KEY).and_then(Json::as_object_mut);

         for slots in pockets
            .into_iter()
            .flat_map(|pockets| pockets.values_mut())
            .filter_map(Json::as_array_mut)
         {
            let Some(place) = slots.iter().position(|slot| slot.text(ITEM_KEY) == Some(item)) else {
               continue;
            };
            let held = whole(slots[place].get(COUNT_KEY)).unwrap_or_default();
            let left = count.map_or(0, |count| held - count);

            match left {
               ..0 => refuse!("the save holds {held} {item}"),
               0 => {
                  slots.remove(place);
               }
               left => slots[place].set(COUNT_KEY, left),
            }

            return Ok(left);
         }

         refuse!("the save holds no {}", repr_text(item))
      })
   }

   /// What in the save does not fit the battle.
   pub fn problems(&self) -> Outcome<Vec<String>> {
      let mut problems = self.bag_problems()?;
      problems.extend(self.box_problems());
      problems.extend(self.counter_problems());
      problems.extend(self.nursery_problems());
      problems.extend(self.game_problems());
      Ok(problems)
   }

   fn bag_problems(&self) -> Outcome<Vec<String>> {
      let mut problems = Vec::new();
      let rows = self.project.pockets();
      let names = self.project.names(Kind::Items);

      for (pocket, slots) in self.bag() {
         let Some(row) = rows.iter().find(|row| row.name == pocket) else {
            problems.push(format!("no pocket {}", repr_text(&pocket)));
            continue;
         };

         if slots.len() as i64 > row.capacity {
            problems.push(format!("{pocket}: {} items, {} slots", slots.len(), row.capacity));
         }

         for slot in &slots {
            match slot
               .text(ITEM_KEY)
               .filter(|item| names.iter().any(|own| own == item))
            {
               None => problems.push(format!("{pocket}: unknown item {}", quoted(slot, ITEM_KEY))),
               Some(item) => {
                  let own = self.project.item_field(item, POCKET_KEY)?;

                  if own.as_text() != Some(&pocket) {
                     let own = if own.is_true() {
                        plain(&own)
                     } else {
                        "no pocket".to_string()
                     };
                     problems.push(format!("{pocket}: {item} belongs in {own}"));
                  }
               }
            }

            if !whole(slot.get(COUNT_KEY)).is_some_and(|count| (1..=row.quantity_max).contains(&count)) {
               problems.push(format!(
                  "{pocket}: {} x{} (1-{})",
                  shown(slot, ITEM_KEY),
                  shown(slot, COUNT_KEY),
                  row.quantity_max
               ));
            }
         }
      }

      Ok(problems)
   }

   /// The save as the engine keeps it; the game's first platform without one.
   pub fn image(&self, platform: Option<&str>) -> Outcome<Vec<u8>> {
      let problems = self.problems()?;

      if !problems.is_empty() {
         refuse!("the test save does not check: {}", problems.join("; "));
      }

      let targets = game_files::targets(self.project.battle().path()).unwrap_or_default();
      let platform = platform
         .filter(|platform| !platform.is_empty())
         .or(targets.first().map(String::as_str));
      let battle = match self.project.compile(platform) {
         Ok(battle) => battle,
         Err(problem) => refuse!("the battle data does not compile: {problem}"),
      };
      let mut bag = BTreeMap::new();

      for (pocket, slots) in self.bag() {
         let pockets = battle.inventory.entries("pockets");
         let items = slots.iter().filter_map(|slot| {
            let count = whole(slot.get(COUNT_KEY))?;
            Some((battle.item_number(slot.text(ITEM_KEY)?)?, count as u16))
         });
         let place = pockets.iter().position(|own| name_of(own) == pocket);
         bag.extend(place.map(|place| (place, items.collect())));
      }

      let boxes = self.box_records(&battle)?;
      let parts = self.project.script_parts()?;
      let variables = self.counter_values();

      if !variables.is_empty() && parts.is_empty() {
         refuse!("the test save's step counters need the game's scripts (their implicit variables)");
      }

      let data = SavedData {
         bag,
         boxes,
         current_box: self.current_box() as u8,
         variables,
         nurseries: self.nursery_records(&battle)?,
      };
      let mut sections = sections_of(&battle, &parts, &data)?;

      if let Some((version, block)) = self.game_block()? {
         set_game_section(&mut sections, &block, version);
      }

      Ok(assemble(&sections, SEQUENCE))
   }

   /// Writes the save as the engine keeps it. Gives its bytes.
   pub fn export(&self, path: &Path, platform: Option<&str>) -> Outcome<usize> {
      let image = self.image(platform)?;
      std::fs::write(path, &image).map_err(|problem| StudioError::new(system_message(&problem, path)))?;
      Ok(image.len())
   }

   /// The save as text, with what does not fit.
   pub fn lines(&self) -> Outcome<Vec<String>> {
      let slot = |slot: &Json| format!("{} x{}", shown(slot, ITEM_KEY), shown(slot, COUNT_KEY));
      let pocket = |(name, slots): &(String, Vec<Json>)| {
         let items: Vec<String> = slots.iter().map(slot).collect();
         let items = if items.is_empty() {
            "empty".to_string()
         } else {
            items.join(", ")
         };
         format!("{name}: {items}")
      };
      let mut lines: Vec<String> = self.bag().iter().map(pocket).collect();

      if lines.is_empty() {
         lines.push("(an empty bag)".to_string());
      }

      lines.extend(self.box_lines());
      lines.extend(self.counter_lines());
      lines.extend(self.nursery_lines());
      lines.extend(self.game_lines());
      lines.extend(
         self
            .problems()?
            .iter()
            .map(|problem| format!("problem: {problem}")),
      );
      Ok(lines)
   }

   /// The save as JSON text.
   pub fn json_text(&self) -> String {
      PRINTED.format(&self.document.data())
   }
}
