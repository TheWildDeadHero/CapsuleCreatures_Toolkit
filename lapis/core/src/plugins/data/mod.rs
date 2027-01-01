//! Plugins' data in a game: the blocks of its connectors, read, changed and checked. The panel "Plugin data" and the
//! `ext` commands both work on it.

mod renames;
mod store;

use std::path::{Path, PathBuf};
use std::rc::Rc;

pub use renames::follow_battle_rename;
pub use store::{FileStore, OpenerStore, Store, WorldStore};

use super::connectors::attach::{CELL, point};
use super::connectors::targets::{cells_of, find_target, parse_cell, targets};
use super::connectors::{Checked, Connector, Field, GameConnectors, Problem, Target};
use super::project;
use super::python;
use super::registry::{Format, Preview, Registry};
use crate::documents::{DocumentRef, group};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain};
use crate::refuse;
use crate::worlds::{Cell, Diagnostic, Severity, World};

/// The validator's name for problems that belong to no plugin.
const CONNECTORS: &str = "connectors";

/// Attach points whose problems concern every map.
const WORLD_POINTS: [&str; 2] = ["project", "world"];

/// A change of a block.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
   /// The attach point.
   pub point: String,
   /// The record.
   pub name: String,
   /// The block; nothing removes it.
   pub block: Option<Json>,
}

/// A game's blocks, with the documents they are changed in.
pub struct PluginData<S: Store> {
   connectors: Rc<GameConnectors>,
   project: PathBuf,
   store: S,
}

/// The map a record is on.
fn map_of(point: &str, name: &str) -> Option<String> {
   let end = match point {
      "map" => None,
      "layer" => name.find('/'),
      CELL => name.find('@'),
      _ => return None,
   };
   Some(end.map_or(name, |end| &name[..end]).to_string())
}

impl<S: Store> PluginData<S> {
   /// The blocks of a game.
   pub fn new(project: &Path, store: S) -> Self {
      Self {
         connectors: GameConnectors::of(project),
         project: project.to_path_buf(),
         store,
      }
   }

   /// Where the documents come from.
   pub fn store(&self) -> &S {
      &self.store
   }

   /// Runs something on the game with its open documents.
   fn on_game<T>(&self, work: impl FnOnce(&super::connectors::Game<'_>) -> Outcome<T>) -> Outcome<T> {
      work(&self.connectors.game(&self.store.opened())?)
   }

   /// The game's connectors.
   pub fn plugins(&self) -> Outcome<Vec<Rc<Connector>>> {
      self.on_game(|game| self.connectors.list(game))
   }

   /// How often the connectors were loaded: another number means other fields.
   pub fn loads(&self) -> u64 {
      self.connectors.loads()
   }

   /// One connector.
   pub fn plugin(&self, plugin: &str) -> Outcome<Rc<Connector>> {
      self.on_game(|game| self.connectors.connector(game, plugin))
   }

   /// The attach points of a plugin, in the order it declares them.
   pub fn points(&self, plugin: &str) -> Outcome<Vec<String>> {
      Ok(self.plugin(plugin)?.points.keys().cloned().collect())
   }

   /// The fields of a plugin's blocks at an attach point.
   pub fn schema(&self, plugin: &str, at: &str) -> Outcome<Field> {
      let connector = self.plugin(plugin)?;

      match connector.points.get(at) {
         Some(field) => Ok(field.clone()),
         None => {
            let points: Vec<&str> = connector.points.keys().map(String::as_str).collect();
            Err(StudioError::new(format!(
               "{plugin} does not attach at {at} (it attaches at {})",
               points.join(", ")
            )))
         }
      }
   }

   // -- records ------------------------------------------------------------------------------------------------------

   /// The records a block can be on; for cells, one per map.
   pub fn targets(&self, at: &str) -> Outcome<Vec<Target>> {
      self.on_game(|game| targets(game, at))
   }

   /// One record.
   pub fn target(&self, at: &str, name: &str) -> Outcome<Target> {
      self.on_game(|game| find_target(game, at, name))
   }

   /// The names a field that refers to a kind of record can have.
   pub fn names(&self, kind: &str) -> Outcome<Vec<String>> {
      if kind == "asset" {
         return Ok(self.targets(kind)?.into_iter().map(|own| own.name).collect());
      }

      self.on_game(|game| Ok(game.numbers(kind)?.keys().cloned().collect()))
   }

   /// A plugin's block on a record, as written.
   pub fn get(&self, plugin: &str, at: &str, name: &str) -> Outcome<Option<Json>> {
      let target = self.target(at, name)?;
      let document = self.store.document(&target.path)?;
      target.block(&document.data(), plugin)
   }

   /// The records at a point that have a plugin's block.
   pub fn records(&self, plugin: &str, at: &str) -> Outcome<Vec<String>> {
      let mut found = Vec::new();

      for target in self.targets(at)? {
         let document = self.store.document(&target.path)?;
         let data = document.data();

         if at == CELL {
            let cells = cells_of(&data, plugin).into_iter();
            found.extend(cells.map(|cell| format!("{}@{},{}", target.name, cell.x, cell.y)));
         } else if target.block(&data, plugin)?.is_some() {
            found.push(target.name);
         }
      }

      Ok(found)
   }

   /// A block for a record that has none.
   pub fn new_block(&self, plugin: &str, at: &str) -> Outcome<Json> {
      Ok(self.schema(plugin, at)?.new_block())
   }

   /// A block with the defaults of what it leaves out.
   pub fn complete(&self, plugin: &str, at: &str, block: &Json) -> Outcome<Json> {
      Ok(self.schema(plugin, at)?.complete(block))
   }

   /// What is wrong with a block, by its fields alone.
   pub fn problems(&self, plugin: &str, at: &str, block: &Json) -> Outcome<Vec<String>> {
      Ok(self.schema(plugin, at)?.check(block, &format!("{at} {plugin}")))
   }

   /// Sets a plugin's block on a record, or removes it, as one undo step.
   pub fn set(&self, plugin: &str, at: &str, name: &str, block: Option<Json>) -> Outcome<()> {
      self.schema(plugin, at)?;
      let target = self.target(at, name)?;
      let document = self.store.document(&target.path)?;
      let title = &self.plugin(plugin)?.title;
      let title = if title.is_empty() { plugin } else { title };
      let action = if block.is_none() { "Remove" } else { "Set" };
      let label = format!("{action} {title} on {at} {name}");
      document.edit(&label, |data| target.set_block(data, plugin, block))
   }

   /// Makes several changes as one undo step. Gives the number of records that changed.
   pub fn apply(&self, plugin: &str, changes: &[Change], label: &str) -> Outcome<usize> {
      let mut planned = Vec::new();

      for change in changes {
         self.schema(plugin, &change.point)?;
         planned.push((self.target(&change.point, &change.name)?, &change.block));
      }

      let mut changed = 0;
      group(|| {
         for (target, block) in planned {
            let document = self.store.document(&target.path)?;
            let before = target.block(&document.data(), plugin)?;

            if before != *block {
               document.edit(label, |data| target.set_block(data, plugin, block.clone()))?;
               changed += 1;
            }
         }

         Ok(())
      })?;
      Ok(changed)
   }

   // -- checks and files ---------------------------------------------------------------------------------------------

   /// The build's checks with the open documents' changes.
   pub fn check(&self) -> Outcome<Rc<Checked>> {
      self.connectors.check(&self.store.opened())
   }

   /// The checks as findings; with a map, only those about it, the world and the project.
   pub fn diagnostics(&self, map: Option<&str>) -> Vec<Diagnostic> {
      let checked = match self.check() {
         Ok(checked) => checked,
         Err(problem) => {
            let mut failed = Diagnostic::new(Severity::Error, problem.message());
            failed.source = CONNECTORS.to_string();
            return vec![failed];
         }
      };
      let finding = |problem: &Problem| {
         let record = problem.record.as_ref();
         let on_map = record.and_then(|(point, name)| map_of(point, name));
         let is_everywhere = record.is_some_and(|(point, _)| WORLD_POINTS.contains(&point.as_str()));

         if map.is_some() && on_map.as_deref() != map && !is_everywhere {
            return None;
         }

         let cell = record.filter(|(point, _)| point == CELL);
         Some(Diagnostic {
            severity: problem.severity,
            message: problem.message.clone(),
            map: on_map,
            at: cell.and_then(|(_, name)| parse_cell(name).ok()).map(|(_, at)| at),
            source: problem.plugin.clone(),
         })
      };
      checked.problems.iter().filter_map(finding).collect()
   }

   fn question(&self, registry: &Registry, given: &[(&str, Json)]) -> Json {
      let sources = super::connectors::loading::sources_of(&self.store.opened());
      registry.question(&[("sources", sources)]).with(given)
   }

   /// A plugin's blocks as a file of a format.
   pub fn export(&self, registry: &Registry, format: &Format) -> Outcome<String> {
      if !format.exports {
         refuse!("format {} does not export", format.id);
      }

      let question = self.question(registry, &[("format", format.id.as_str().into())]);
      let text = python::ask("export", question).map_err(python::Failure::problem)?;
      Ok(text.as_text().unwrap_or_default().to_string())
   }

   /// The changes a format's file makes. Each block fits its fields.
   pub fn import_changes(&self, registry: &Registry, format: &Format, text: &str) -> Outcome<Vec<Change>> {
      if !format.imports {
         refuse!("format {} does not import", format.id);
      }

      let given = [("format", format.id.as_str().into()), ("text", text.into())];
      let answer =
         python::ask("changes", self.question(registry, &given)).map_err(python::Failure::problem)?;
      let changes = answer.as_array().into_iter().flatten().filter_map(|own| {
         let [point, name, block] = own.as_array()?.as_slice() else {
            return None;
         };
         Some(Change {
            point: point.as_text()?.to_string(),
            name: name.as_text()?.to_string(),
            block: (!block.is_null()).then(|| block.clone()),
         })
      });
      Ok(changes.collect())
   }

   /// What a preview says about a record's block, which has every field.
   pub fn preview(
      &self,
      registry: &Registry,
      preview: &Preview,
      (at, name): (&str, &str),
      block: &Json,
   ) -> Result<String, python::Failure> {
      let given = [
         ("preview", preview.id.as_str().into()),
         ("point", at.into()),
         ("name", name.into()),
         ("block", block.clone()),
      ];
      let text = python::ask("preview", self.question(registry, &given))?;
      Ok(plain(&text))
   }

   /// The game's project manifest.
   pub fn project(&self) -> &Path {
      &self.project
   }

   /// The document a record is in.
   pub fn document_of(&self, at: &str, name: &str) -> Outcome<DocumentRef> {
      self.store.document(&self.target(at, name)?.path)
   }
}

/// The blocks of the game a world belongs to; nothing when it is in no game, or no plugin of the game has a
/// connector.
pub fn of_world(world: &World) -> Option<PluginData<WorldStore<'_>>> {
   let path = world.file().path();
   let (_, folder) = crate::worlds::game_file::game_of(path)?;
   let project = folder.join("reference").join("project.json");
   project::lists_connectors(&project).then(|| PluginData::new(&project, WorldStore::new(world)))
}

/// The findings of the connectors' checks in a world.
pub fn diagnostics(world: &World, map: Option<&str>) -> Vec<Diagnostic> {
   let Some(data) = of_world(world) else {
      return Vec::new();
   };

   match data.plugins() {
      Ok(plugins) if plugins.is_empty() => Vec::new(),
      _ => data.diagnostics(map),
   }
}

/// A cell record's name.
pub fn cell_name(map: &str, at: Cell) -> String {
   format!("{map}@{},{}", at.x, at.y)
}

/// Every attach point and where its blocks are.
pub fn attach_points() -> impl Iterator<Item = (&'static str, &'static str)> {
   super::connectors::attach::POINTS
      .iter()
      .map(|own| (own.name, own.place))
}

/// Whether a name is an attach point's.
pub fn is_point(name: &str) -> bool {
   point(name).is_some()
}
