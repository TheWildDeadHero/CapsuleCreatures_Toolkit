//! The build's checks of plugins' blocks: each block against its fields, the names it holds, and the checks a
//! connector brings along.

use std::path::PathBuf;
use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};

use super::attach::CELL;
use super::game::{BLOCKS_KEY, Blocks, Game};
use super::schema::Field;
use super::targets::CELL_AT_KEY;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::worlds::Severity;
use crate::worlds::format::CHUNK;

/// The name problems of the blocks themselves have in a plugin's place.
const BUILD: &str = "build";

/// A plugin's connector: what it declares.
#[derive(Clone, Debug)]
pub struct Connector {
   /// The plugin.
   pub id: String,
   /// The plugin's title.
   pub title: String,
   /// The plugin's folder.
   pub folder: PathBuf,
   /// The blocks' fields by attach point.
   pub points: IndexMap<String, Field>,
   /// Whether it has checks or steps of its own, in Python.
   pub has_hooks: bool,
   /// Its files.
   pub files: Vec<PathBuf>,
}

/// Something wrong with a block, or worth a look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
   /// How bad it is.
   pub severity: Severity,
   /// The plugin.
   pub plugin: String,
   /// What and where.
   pub message: String,
   /// The record: its attach point and its name.
   pub record: Option<(String, String)>,
}

impl Problem {
   fn error(plugin: &str, message: String, record: Option<(&str, &str)>) -> Self {
      Self {
         severity: Severity::Error,
         plugin: plugin.to_string(),
         message,
         record: record.map(|(point, name)| (point.to_string(), name.to_string())),
      }
   }

   /// The problem as the build prints it.
   pub fn text(&self) -> String {
      format!("{}: [{}] {}", self.severity.text(), self.plugin, self.message)
   }
}

/// A record with a block that fits its fields.
#[derive(Clone, Debug)]
pub struct Record {
   /// The attach point.
   pub point: String,
   /// The record's name.
   pub name: String,
   /// Where it is.
   pub place: String,
   /// The block as written.
   pub block: Json,
   /// The record's number in the compiled data.
   pub number: Option<i64>,
   /// The block with every field, and numbers instead of names.
   pub values: Json,
}

/// What the checks found.
#[derive(Debug, Default)]
pub struct Checked {
   /// The connectors.
   pub connectors: Vec<Rc<Connector>>,
   /// How many blocks fit their fields.
   pub blocks: usize,
   /// What is wrong.
   pub problems: Vec<Problem>,
   /// The files that were read.
   pub read: Vec<PathBuf>,
}

impl Checked {
   /// The errors.
   pub fn errors(&self) -> impl Iterator<Item = &Problem> {
      self.problems.iter().filter(|own| own.severity == Severity::Error)
   }
}

/// Runs a connector's own checks on its records.
pub type RunHooks<'a> = &'a dyn Fn(&Connector, &Game<'_>, &[Record]) -> Outcome<Vec<Problem>>;

/// The blocks of a map's cells, each with its own name and place.
fn cell_blocks(
   game: &Game<'_>,
   plugin: &str,
   own: &Blocks,
   given: &Json,
   problems: &mut Vec<Problem>,
) -> Outcome<Vec<(String, String, Json)>> {
   let mut refuse = |message: String| problems.push(Problem::error(plugin, message, None));
   let list = format!("{}.{plugin}", own.place);
   let Some(entries) = given.as_array() else {
      refuse(format!("{list}: a list of {{\"at\": [x, y], ...}} is needed"));
      return Ok(Vec::new());
   };
   let map = game.map_chunks(&own.name)?;
   let mut seen = IndexSet::new();
   let mut found = Vec::new();

   for (number, entry) in entries.iter().enumerate() {
      let place = format!("{list}[{number}]");
      let at = match entry.entries(CELL_AT_KEY) {
         [x, y] => x.as_integer().zip(y.as_integer()),
         _ => None,
      };
      let Some((x, y)) = at else {
         refuse(format!("{place}: \"at\" is [x, y], two whole numbers"));
         continue;
      };

      if !seen.insert((x, y)) {
         refuse(format!("{place}: cell {x},{y} is given twice"));
         continue;
      }

      let side = CHUNK as i64;

      if map
         .as_ref()
         .is_some_and(|map| !map.has_chunk((x.div_euclid(side), y.div_euclid(side))))
      {
         refuse(format!("{place}: cell {x},{y} is outside the map's chunks"));
         continue;
      }

      let mut block = entry.clone();
      block.remove(CELL_AT_KEY);
      found.push((format!("{}@{x},{y}", own.name), place, block));
   }

   Ok(found)
}

/// Every block that fits its fields, by plugin. The others are problems.
fn collect(
   game: &Game<'_>,
   connectors: &[Rc<Connector>],
   problems: &mut Vec<Problem>,
) -> Outcome<IndexMap<String, Vec<Record>>> {
   let mut records: IndexMap<String, Vec<Record>> = connectors
      .iter()
      .map(|own| (own.id.clone(), Vec::new()))
      .collect();

   for own in game.blocks()? {
      let point = own.point.name;
      let is_cell = point == CELL;
      let place = if is_cell {
         own.place.clone()
      } else {
         format!("{}: {BLOCKS_KEY}", own.place)
      };
      let Some(blocks) = own.blocks.as_object() else {
         let message = format!("{place}: an object of plugin id -> block is needed");
         problems.push(Problem::error(BUILD, message, None));
         continue;
      };

      for (plugin, block) in blocks {
         let Some(connector) = connectors.iter().find(|connector| connector.id == *plugin) else {
            let message = format!(
               "{place}.{plugin}: the game loads no plugin {} with a connector (project.json \"plugins\")",
               repr_text(plugin)
            );
            problems.push(Problem::error(plugin, message, None));
            continue;
         };
         let Some(field) = connector.points.get(point) else {
            let points: Vec<&str> = connector.points.keys().map(String::as_str).collect();
            let message = format!(
               "{place}.{plugin}: {plugin} does not attach at {point} (it attaches at {})",
               points.join(", ")
            );
            problems.push(Problem::error(plugin, message, None));
            continue;
         };
         let entries = if is_cell {
            cell_blocks(game, plugin, &own, block, problems)?
         } else {
            vec![(own.name.clone(), format!("{place}.{plugin}"), block.clone())]
         };

         for (name, place, block) in entries {
            let wrong = field.check(&block, &place);

            if wrong.is_empty() {
               records.entry(plugin.clone()).or_default().push(Record {
                  point: point.to_string(),
                  name,
                  place,
                  block,
                  number: own.number,
                  values: Json::Null,
               });
               continue;
            }

            let wrong = wrong
               .into_iter()
               .map(|message| Problem::error(plugin, message, Some((point, &name))));
            problems.extend(wrong);
         }
      }
   }

   Ok(records)
}

/// Checks every block of a game.
pub fn check(game: &Game<'_>, connectors: &[Rc<Connector>], hooks: RunHooks<'_>) -> Outcome<Checked> {
   let mut problems = Vec::new();
   let mut records = collect(game, connectors, &mut problems)?;
   let blocks = records.values().map(Vec::len).sum();

   if problems.is_empty() {
      for connector in connectors {
         let own = records
            .get_mut(&connector.id)
            .map_or(&mut [][..], Vec::as_mut_slice);
         let mut is_wrong = false;

         for record in own.iter_mut() {
            let Some(field) = connector.points.get(&record.point) else {
               continue;
            };
            let numbers = |kind: &str, name: &str, at: &str| game.resolve(kind, name, at);

            match field.resolve(&record.block, &numbers, &record.place) {
               Ok(values) => record.values = values,
               Err(problem) => {
                  is_wrong = true;
                  let record = Some((record.point.as_str(), record.name.as_str()));
                  problems.push(Problem::error(&connector.id, problem.to_string(), record));
               }
            }
         }

         if !is_wrong && connector.has_hooks && !own.is_empty() {
            problems.extend(hooks(connector, game, own)?);
         }
      }
   }

   Ok(Checked {
      connectors: connectors.to_vec(),
      blocks,
      problems,
      read: game.read_files(),
   })
}
