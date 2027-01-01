//! The records blocks can be on, and the blocks there: read, set and removed.

use std::path::PathBuf;

use super::attach::{CELL, point, point_names};
use super::game::{BLOCKS_KEY, Game};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr_text};
use crate::python_text::{DECIMAL, whole_number};
use crate::refuse;
use crate::worlds::Cell;

/// The key of a map's blocks on single cells.
pub const CELL_BLOCKS_KEY: &str = "cell_ext";

/// The key of the cell a block is on.
pub const CELL_AT_KEY: &str = "at";

/// What parts a map's name from a cell.
const CELL_MARK: char = '@';

/// A record a block can be on.
#[derive(Clone, Debug)]
pub struct Target {
   /// The attach point.
   pub point: &'static str,
   /// The record's name; a cell's is "MAP@x,y".
   pub name: String,
   /// The file it is in.
   pub path: PathBuf,
   /// The list of the file it is in, and its place there.
   pub entry: Option<(&'static str, usize)>,
   /// The cell.
   pub cell: Option<Cell>,
}

/// The map and the cell of a cell record's name.
pub fn parse_cell(name: &str) -> Outcome<(String, Cell)> {
   let read = || {
      let (map, at) = name.split_once(CELL_MARK)?;
      let (x, y) = at.split_once(',').filter(|(_, y)| !y.contains(','))?;
      let number = |text: &str| i32::try_from(whole_number(text, DECIMAL)?).ok();
      (!map.is_empty()).then_some((map.to_string(), Cell::new(number(x)?, number(y)?)))
   };
   read().ok_or_else(|| StudioError::new(format!("a cell is named MAP@x,y, not {}", repr_text(name))))
}

/// The entries of a list that have a name, as targets.
fn named_entries(
   data: &Json,
   path: &std::path::Path,
   (point, list, key): (&'static str, &'static str, &str),
) -> Vec<Target> {
   let named = data.entries(list).iter().enumerate();
   named
      .filter_map(|(at, entry)| {
         Some(Target {
            point,
            name: entry.text(key)?.to_string(),
            path: path.to_path_buf(),
            entry: Some((list, at)),
            cell: None,
         })
      })
      .collect()
}

/// Every record of an attach point, in the manifests' order; for cells, one target per map.
pub fn targets(game: &Game<'_>, attach: &str) -> Outcome<Vec<Target>> {
   let Some(point) = point(attach) else {
      refuse!(
         "there is no attach point {} (there are {})",
         repr_text(attach),
         point_names()
      );
   };
   let whole = |path: PathBuf, name: &str| Target {
      point: point.name,
      name: name.to_string(),
      path,
      entry: None,
      cell: None,
   };

   if let Some(list) = point.battle_list {
      return Ok(match game.path_of("battle") {
         Some(path) => named_entries(&*game.read(&path)?, &path, (point.name, list, "name")),
         None => Vec::new(),
      });
   }

   let found = match point.name {
      "project" => vec![whole(game.project_path().to_path_buf(), "project")],
      "world" => game
         .path_of("maps")
         .map(|path| whole(path, "world"))
         .into_iter()
         .collect(),
      "map" | CELL => game
         .maps()?
         .into_iter()
         .map(|(name, path)| whole(path, &name))
         .collect(),
      "layer" => {
         let mut layers = Vec::new();

         for (name, path) in game.maps()? {
            layers.extend(game.map_file(&path)?.layers().map(|(number, at)| Target {
               entry: Some(("layers", at)),
               ..whole(path.clone(), &format!("{name}/{}", plain(number)))
            }));
         }

         layers
      }
      "asset" => match game.path_of("assets") {
         Some(path) => named_entries(&*game.read(&path)?, &path, (point.name, "assets", "key")),
         None => Vec::new(),
      },
      "area" => match game.path_of("bestiary") {
         Some(path) => named_entries(&*game.read(&path)?, &path, (point.name, "areas", "name")),
         None => Vec::new(),
      },
      // The battle data and the bestiary as a whole.
      name => game
         .path_of(name)
         .map(|path| whole(path, name))
         .into_iter()
         .collect(),
   };
   Ok(found)
}

/// One record.
pub fn find_target(game: &Game<'_>, attach: &str, name: &str) -> Outcome<Target> {
   if attach == CELL {
      let (map, cell) = parse_cell(name)?;
      let file = game.maps()?.into_iter().find(|(own, _)| *own == map);
      return match file {
         Some((_, path)) => Ok(Target {
            point: CELL,
            name: name.to_string(),
            path,
            entry: None,
            cell: Some(cell),
         }),
         None => refuse!("there is no map {}", repr_text(&map)),
      };
   }

   let found = targets(game, attach)?
      .into_iter()
      .find(|target| target.name == name);
   found.ok_or_else(|| {
      StudioError::new(format!(
         "there is no {attach} {} (a block goes on a record of the file itself)",
         repr_text(name)
      ))
   })
}

/// The cell a cell block is on.
pub fn cell_of(entry: &Json) -> Option<Cell> {
   match entry.entries(CELL_AT_KEY) {
      [x, y] => {
         let number = |value: &Json| i32::try_from(value.as_integer()?).ok();
         Some(Cell::new(number(x)?, number(y)?))
      }
      _ => None,
   }
}

impl Target {
   fn moved(&self) -> StudioError {
      StudioError::new(format!(
         "{}: {} {} has moved; read the file again",
         self.path.display(),
         self.point,
         repr_text(&self.name)
      ))
   }

   fn holder<'a>(&self, data: &'a Json) -> Outcome<&'a Json> {
      let holder = match self.entry {
         Some((list, at)) => data.entries(list).get(at),
         None => Some(data),
      };
      holder
         .filter(|own| own.as_object().is_some())
         .ok_or_else(|| self.moved())
   }

   /// A plugin's block on the record, as written; nothing when there is none.
   pub fn block(&self, data: &Json, plugin: &str) -> Outcome<Option<Json>> {
      let holder = self.holder(data)?;
      let Some(cell) = self.cell else {
         let blocks = holder.get(BLOCKS_KEY);
         return Ok(blocks.and_then(|own| own.given(plugin)).cloned());
      };
      let blocks = holder
         .get(CELL_BLOCKS_KEY)
         .map_or(&[][..], |own| own.entries(plugin));
      let own = blocks.iter().find(|entry| cell_of(entry) == Some(cell));
      Ok(own.map(|entry| {
         let mut block = entry.clone();
         block.remove(CELL_AT_KEY);
         block
      }))
   }

   /// Sets a plugin's block on the record, or removes it. What is empty then is removed too.
   pub fn set_block(&self, data: &mut Json, plugin: &str, block: Option<Json>) -> Outcome<()> {
      self.holder(data)?;
      let holder = match self.entry {
         Some((list, at)) => data.list_mut(list).and_then(|own| own.get_mut(at)),
         None => Some(data),
      };
      let holder = holder.ok_or_else(|| self.moved())?;
      let key = if self.cell.is_some() {
         CELL_BLOCKS_KEY
      } else {
         BLOCKS_KEY
      };
      let blocks = holder.object_or_new(key);

      match (self.cell, block) {
         (None, Some(block)) => blocks.set(plugin, block),
         (None, None) => {
            blocks.remove(plugin);
         }
         (Some(cell), block) => {
            let mut kept: Vec<Json> = blocks
               .entries(plugin)
               .iter()
               .filter(|entry| cell_of(entry) != Some(cell))
               .cloned()
               .collect();

            if let Some(block) = block {
               let mut entry = Json::object([(CELL_AT_KEY, Json::array([cell.x, cell.y]))]);

               for (key, value) in block.as_object().into_iter().flatten() {
                  entry.set(key, value.clone());
               }

               kept.push(entry);
               kept.sort_by_key(|entry| cell_of(entry).map(|at| (at.x, at.y)));
            }

            if kept.is_empty() {
               blocks.remove(plugin);
            } else {
               blocks.set(plugin, Json::Array(kept));
            }
         }
      }

      if blocks.as_object().is_none_or(|own| own.is_empty()) {
         holder.remove(key);
      }

      Ok(())
   }
}

/// The cells of a map with a plugin's block, as written.
pub fn cells_of(map: &Json, plugin: &str) -> Vec<Cell> {
   let blocks = map
      .get(CELL_BLOCKS_KEY)
      .map_or(&[][..], |own| own.entries(plugin));
   blocks.iter().filter_map(cell_of).collect()
}
