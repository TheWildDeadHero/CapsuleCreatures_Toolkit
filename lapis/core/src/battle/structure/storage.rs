//! The boxes that hold the creatures outside the party, as the structure states them, and what they take of a save.

use super::set_or_remove;
use crate::battle::project::BattleProject;
use crate::battle::test_saves::NEW_LEVEL;
use crate::compilers::battle::limits::{DEFAULT_PLATFORM, PlatformLimits, platform_limits};
use crate::compilers::battle::save_layout::{COPIES, image_size, medium, section_sizes};
use crate::compilers::battle::storage::{DEFAULT_NAMES, NUMBER_PLACEHOLDER, STORAGE_KEY};
use crate::compilers::script::save_shape::Shape;
use crate::error::Outcome;
use crate::json::{Json, plain, repr, repr_text};
use crate::refuse;
use crate::scripts::save_shapes;

/// How many boxes there are.
pub const COUNT_KEY: &str = "box_count";

/// The slots of each box.
pub const SIZE_KEY: &str = "box_size";

/// The numbers of the storage.
pub const STORAGE_FIELDS: [&str; 2] = [COUNT_KEY, SIZE_KEY];

const NAMES_KEY: &str = "names";

/// The boxes of a new storage.
pub const NEW_COUNT: i64 = 8;

/// The slots of a new storage's boxes.
pub const NEW_SIZE: i64 = 30;

/// The role of a creature's level.
const LEVEL_ROLE: &str = "level";

/// The boxes as stated; each number 0 when it is missing.
#[derive(Clone, Debug, PartialEq)]
pub struct StorageSection {
   /// How many boxes there are.
   pub count: Json,
   /// The slots of each.
   pub size: Json,
   /// Their names: a list, or one name with a place for the box's number.
   pub names: Json,
}

impl StorageSection {
   /// Every slot; 0 while a number is wrong.
   pub fn slots(&self) -> i64 {
      self
         .count
         .as_integer()
         .and_then(|count| Some(count * self.size.as_integer()?))
         .unwrap_or_default()
   }

   /// The names of the boxes.
   pub fn box_names(&self) -> Vec<String> {
      match &self.names {
         Json::Text(name) => {
            let numbers = 1..=self.count.as_integer().unwrap_or_default();
            numbers
               .map(|number| name.replace(NUMBER_PLACEHOLDER, &number.to_string()))
               .collect()
         }
         Json::Array(names) => names.iter().map(plain).collect(),
         _ => Vec::new(),
      }
   }
}

/// A box with its slots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxRow {
   /// Its name.
   pub name: String,
   /// Its first slot of the storage.
   pub first: i64,
   /// Its slots.
   pub size: i64,
}

/// A text about how much of the engine's room is used, and whether it is too much.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageBudget {
   /// The numbers in words.
   pub text: String,
   /// Whether a limit is passed.
   pub is_over: bool,
}

/// The name a box has by its number, from 0, when it has none of its own.
fn default_name(index: i64) -> String {
   DEFAULT_NAMES.replace(NUMBER_PLACEHOLDER, &(index + 1).to_string())
}

fn check_number(field: &str, value: i64) -> Outcome<()> {
   if value < 1 {
      refuse!("{field}: 1 or more (got {value})");
   }

   Ok(())
}

/// How a save fits its medium, in words and as a verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveReport {
   /// The sizes in words, or what is wrong.
   pub text: String,
   /// Whether something is wrong.
   pub is_over: bool,
}

impl BattleProject {
   /// The highest level the record of a boxed creature holds; [`NEW_LEVEL`] while the battle does not compile.
   pub fn highest_boxed_level(&self) -> i64 {
      match self.compile(None) {
         Ok(_) => self.role_max(LEVEL_ROLE),
         Err(_) => NEW_LEVEL,
      }
   }

   /// The boxes.
   pub fn storage(&self) -> StorageSection {
      let storage = self
         .value(STORAGE_KEY)
         .filter(|storage| storage.as_object().is_some());
      let field = |key: &str, missing: Json| {
         storage
            .as_ref()
            .and_then(|storage| storage.get(key))
            .cloned()
            .unwrap_or(missing)
      };
      StorageSection {
         count: field(COUNT_KEY, 0.into()),
         size: field(SIZE_KEY, 0.into()),
         names: field(NAMES_KEY, DEFAULT_NAMES.into()),
      }
   }

   /// Whether the structure has boxes.
   pub fn has_storage(&self) -> bool {
      self
         .value(STORAGE_KEY)
         .is_some_and(|storage| storage.as_object().is_some())
   }

   /// The boxes with their slots.
   pub fn box_rows(&self) -> Vec<BoxRow> {
      let storage = self.storage();
      let size = storage.size.as_integer().unwrap_or_default();
      let named = (0..).zip(storage.box_names());
      named
         .map(|(index, name)| BoxRow {
            name,
            first: index * size,
            size,
         })
         .collect()
   }

   fn check_storage(&self) -> Outcome<()> {
      if !self.has_storage() {
         refuse!("the structure states no storage boxes: enable them first");
      }

      Ok(())
   }

   fn amend_storage(&self, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      self.check_storage()?;
      self.guarded(|| {
         self.amend(STORAGE_KEY, |data| {
            if let Some(own) = data.get_mut(STORAGE_KEY) {
               change(own);
            }
         });
         Ok(())
      })
   }

   /// Gives the structure boxes, named as the engine names them.
   pub fn enable_storage(&self, count: i64, size: i64) -> Outcome<()> {
      if self.has_storage() {
         refuse!("the structure states storage boxes already");
      }

      check_number(COUNT_KEY, count)?;
      check_number(SIZE_KEY, size)?;
      let storage = Json::object([(COUNT_KEY, count.into()), (SIZE_KEY, size.into())]);
      self.guarded(|| {
         self.amend(STORAGE_KEY, |data| data.set(STORAGE_KEY, storage));
         Ok(())
      })
   }

   /// Takes the boxes out.
   pub fn disable_storage(&self) -> Outcome<()> {
      self.check_storage()?;
      self.guarded(|| {
         self.amend(STORAGE_KEY, |data| data.remove(STORAGE_KEY));
         Ok(())
      })
   }

   /// Sets one of [`STORAGE_FIELDS`]. A list of names follows a new number of boxes.
   pub fn set_storage_field(&self, field: &str, value: i64) -> Outcome<()> {
      if !STORAGE_FIELDS.contains(&field) {
         refuse!(
            "a storage field is one of {} (got {})",
            STORAGE_FIELDS.join(", "),
            repr_text(field)
         );
      }

      check_number(field, value)?;
      self.amend_storage(|own| {
         own.set(field, value);

         if let Some(names) = own.list_mut(NAMES_KEY).filter(|_| field == COUNT_KEY) {
            let count = names.len() as i64;
            names.extend((count..value).map(|index| Json::from(default_name(index))));
            names.truncate(usize::try_from(value).unwrap_or_default());
         }
      })
   }

   /// Sets the names of the boxes: a list, or one name with [`NUMBER_PLACEHOLDER`].
   pub fn set_box_names(&self, names: Json) -> Outcome<()> {
      let names = Some(names).filter(|names| names.as_text() != Some(DEFAULT_NAMES));
      self.amend_storage(|own| set_or_remove(own, NAMES_KEY, names))
   }

   /// Names one box; one name for all becomes a list first.
   pub fn rename_box(&self, index: i64, name: &str) -> Outcome<()> {
      let mut names = self.storage().box_names();
      let count = names.len();
      let place = usize::try_from(index).ok().and_then(|at| names.get_mut(at));
      let Some(place) = place else {
         refuse!("no box {index} ({count} boxes)");
      };
      *place = name.trim().to_string();
      self.set_box_names(Json::array(names))
   }

   /// How much of the platforms' room the boxes take.
   pub fn storage_budget(&self, targets: &[String]) -> Outcome<StorageBudget> {
      let limits = targets
         .iter()
         .map(|target| platform_limits(Some(target)))
         .collect::<Outcome<Vec<_>>>()?;
      let least = |of: fn(&PlatformLimits) -> i64| limits.iter().map(of).min().unwrap_or_default();
      let (most_boxes, most_slots) = (least(|own| own.boxes), least(|own| own.box_slots));
      let most_bytes = least(|own| own.storage_bytes);
      let storage = self.storage();
      let record = self
         .compile(targets.first().map(String::as_str))
         .map_or(0, |battle| battle.layout.bytes);
      let count = storage.count.as_integer().unwrap_or_default();
      let slots = storage.slots();
      let bytes = slots * record;
      Ok(StorageBudget {
         text: format!(
            "{count}/{most_boxes} boxes, {slots}/{most_slots} slots, {bytes}/{most_bytes} B of records ({})",
            targets.join(", ")
         ),
         is_over: count > most_boxes || slots > most_slots || bytes > most_bytes,
      })
   }

   /// The boxes as text, with the room they take.
   pub fn storage_lines(&self, targets: &[String]) -> Outcome<Vec<String>> {
      if !self.has_storage() {
         return Ok(vec![
            "(no storage boxes: the structure states no storage section)".to_string(),
         ]);
      }

      let storage = self.storage();
      let mut lines = vec![format!(
         "{} boxes of {} slots; names {}",
         plain(&storage.count),
         plain(&storage.size),
         repr(&storage.names)
      )];
      let boxes = self.box_rows();
      lines.extend(boxes.iter().enumerate().map(|(index, own)| {
         let last = own.first + own.size - 1;
         format!("{index} {}: slots {}-{last}", own.name, own.first)
      }));
      lines.push(self.storage_budget(targets)?.text);
      Ok(lines)
   }

   /// The parts the game's scripts have in a save; none without scripts.
   pub fn script_parts(&self) -> Outcome<Vec<Shape>> {
      let Some(manifest) = self.scripts_manifest() else {
         return Ok(Vec::new());
      };

      match save_shapes::shapes(&manifest) {
         Ok(parts) => Ok(parts),
         Err(problem) => refuse!("the game's scripts do not compile: {problem}"),
      }
   }

   /// How the game's save fits a platform's medium.
   pub fn save_report(&self, platform: Option<&str>) -> Outcome<SaveReport> {
      let name = platform.unwrap_or(DEFAULT_PLATFORM);
      let medium = medium(name)?;
      let failed = |text: String| Ok(SaveReport { text, is_over: true });
      let battle = match self.compile(Some(&medium.platform)) {
         Ok(battle) => battle,
         Err(problem) => return failed(format!("the battle data does not compile: {problem}")),
      };
      let parts = match self.script_parts() {
         Ok(parts) => parts,
         Err(problem) => return failed(problem.to_string()),
      };
      let sizes = section_sizes(&battle, &parts);
      let size_of = |name: &str| {
         sizes
            .iter()
            .find(|(own, _)| *own == name)
            .map_or(0, |(_, size)| *size)
      };
      let size = image_size(&sizes);
      let units = (size + medium.unit - 1) / medium.unit;
      let copies = COPIES.min(medium.bytes / (units * medium.unit));
      Ok(SaveReport {
         text: format!(
            "save image {size} of {} B (boxes {} B, script {} B; {copies} copies, {name})",
            medium.bytes,
            size_of("boxes"),
            size_of("script")
         ),
         is_over: size > medium.bytes || copies < COPIES,
      })
   }
}
