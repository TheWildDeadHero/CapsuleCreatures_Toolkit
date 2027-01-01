//! A map's override sets: named lists of cells that show something else on a tile layer while a script applies them.
//! A set lasts until the map is left, or through a flag or a variable's value. Names are unique in the world. What is
//! allowed is decided by the map compiler, which [`check`] runs on the open documents.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use indexmap::IndexMap;

use super::{shown_plainly, statements};
use crate::compilers::event_compiler::is_identifier;
use crate::compilers::map_compiler::{MAX_OVERRIDE_SETS, OVERRIDE_VALUES};
use crate::compilers::script_names::ScriptNames;
use crate::compilers::tileset_compiler::MAX_ENTRY;
use crate::compilers::{PixelImage, manifest_paths};
use crate::drawing::{CellLooks, MapLook, render_with};
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, repr, repr_text};
use crate::python_text::{lines as lines_of, plain_line_ends};
use crate::refuse;
use crate::worlds::format::METATILE_TILES;
use crate::worlds::importer::ImportContext;
use crate::worlds::{Cell, CellArea, Diagnostic, Severity, World, script_names};

/// The key of a map's sets.
const SETS: &str = "override_sets";

/// A set lasts until the map is left.
pub const UNTIL_LEFT: &str = "map";

/// A set lasts through a flag.
pub const BY_FLAG: &str = "flag";

/// A set lasts through a variable's value.
pub const BY_VARIABLE: &str = "var";

/// The ways a set lasts.
pub const LASTING: [&str; 3] = [UNTIL_LEFT, BY_FLAG, BY_VARIABLE];

/// The value of a variable that a set waits for at first; clearing the set writes 0.
pub const FIRST_VALUE: i64 = 1;

/// The number a taken name gets first: "name_2".
const FIRST_COPY: usize = 2;

/// How long a set lasts.
#[derive(Clone, Debug, PartialEq)]
pub struct Lasting {
   /// One of [`LASTING`].
   pub kind: &'static str,
   /// The flag or variable.
   pub name: Option<Json>,
   /// The variable's value.
   pub value: Option<Json>,
}

/// A cell a set changes, by its layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Place {
   /// The column.
   pub x: i64,
   /// The row.
   pub y: i64,
   /// The tile layer.
   pub layer: i64,
}

/// What a painted cell shows.
#[derive(Clone, Copy, Debug)]
pub enum Look<'a> {
   /// A metatile of the map's dictionary, or nothing.
   Metatile(Option<&'a str>),
   /// Raw map entries.
   Entries(&'a [i64]),
}

// -- reading ----------------------------------------------------------------------------------------------------------

/// A map's sets.
pub fn sets(map: &Json) -> &[Json] {
   map.entries(SETS)
}

/// The names of a map's sets.
pub fn names(map: &Json) -> Vec<String> {
   let sets = sets(map).iter().filter(|set| set.as_object().is_some());
   sets.map(|set| shown_plainly(set.get("name"))).collect()
}

/// The names of all sets of the world, with their maps.
pub fn world_names(world: &World) -> IndexMap<String, String> {
   let mut names = IndexMap::new();

   for map in world.map_names() {
      for name in world.map_head(&map).override_sets {
         names.entry(name).or_insert_with(|| map.clone());
      }
   }

   names
}

fn place_of_set(map: &Json, name: &str) -> Outcome<usize> {
   let found = sets(map).iter().position(|set| set.text("name") == Some(name));

   if let Some(place) = found {
      return Ok(place);
   }

   let names = names(map);
   let names = match names.is_empty() {
      true => "none".to_string(),
      false => names.join(", "),
   };
   refuse!("the map has no override set {} (sets: {names})", repr_text(name))
}

/// A set by its name.
pub fn find<'a>(map: &'a Json, name: &str) -> Outcome<&'a Json> {
   Ok(&sets(map)[place_of_set(map, name)?])
}

fn find_mut<'a>(map: &'a mut Json, name: &str) -> Outcome<&'a mut Json> {
   let place = place_of_set(map, name)?;
   Ok(&mut map.list_or_new(SETS)[place])
}

/// How long a set lasts.
pub fn lasting(set: &Json) -> Lasting {
   let persist = set.get("persist").filter(|persist| persist.as_object().is_some());
   let Some(persist) = persist else {
      return Lasting {
         kind: UNTIL_LEFT,
         name: None,
         value: None,
      };
   };
   let kind = if persist.has("flag") { BY_FLAG } else { BY_VARIABLE };
   Lasting {
      kind,
      name: persist.given(kind).cloned(),
      value: persist.given("value").filter(|_| kind == BY_VARIABLE).cloned(),
   }
}

/// Where a set's cell is; nothing when it is malformed.
pub fn place_of(cell: &Json) -> Option<Place> {
   let [x, y] = cell.entries("cell") else {
      return None;
   };
   let layer = match cell.get("layer") {
      Some(layer) => layer.as_integer()?,
      None => 0,
   };
   Some(Place {
      x: x.as_integer()?,
      y: y.as_integer()?,
      layer,
   })
}

// -- changes ----------------------------------------------------------------------------------------------------------

/// Refuses a name that scripts cannot use or that another set of the world has. A set that is renamed may keep its own.
fn check_name(world: &World, name: &str, own: Option<&str>) -> Outcome<()> {
   if !is_identifier(name) {
      refuse!(
         "an override set's name is letters, digits and '_' (not starting with a digit): {}",
         repr_text(name)
      );
   }

   match world_names(world).get(name) {
      Some(map) if own != Some(name) => refuse!(
         "map {} already has an override set {} (names are unique in the world)",
         repr_text(map),
         repr_text(name)
      ),
      _ => Ok(()),
   }
}

fn cell_with(x: i64, y: i64, layer: i64, look: Look) -> Outcome<Json> {
   let mut cell = Json::object([("cell", Json::array([x, y])), ("layer", layer.into())]);

   match look {
      Look::Metatile(metatile) => cell.set("metatile", metatile.map_or(Json::Null, Json::from)),
      Look::Entries(entries) => {
         let are_sound = entries.iter().all(|entry| (0..=MAX_ENTRY).contains(entry));

         if entries.len() != METATILE_TILES || !are_sound {
            refuse!("entries are {METATILE_TILES} map entries 0-{MAX_ENTRY}");
         }

         cell.set("entries", Json::array(entries.iter().copied()));
      }
   }

   Ok(cell)
}

/// Adds a set to a map with its first cell, as a step.
pub fn add(
   world: &World,
   map: &str,
   name: &str,
   (x, y): (i64, i64),
   layer: i64,
   metatile: Option<&str>,
) -> Outcome<()> {
   check_name(world, name, None)?;
   world.map(map)?.edit("Add override set", |map| {
      if sets(map).len() >= MAX_OVERRIDE_SETS {
         refuse!("a map has at most {MAX_OVERRIDE_SETS} override sets");
      }

      let cell = cell_with(x, y, layer, Look::Metatile(metatile))?;
      let set = Json::object([("name", name.into()), ("cells", Json::array([cell]))]);
      map.list_or_new(SETS).push(set);
      Ok(())
   })
}

/// Removes a set, as a step. One that scripts name stays unless it is forced: they would not compile any more.
pub fn remove(world: &World, map: &str, name: &str, is_forced: bool) -> Outcome<()> {
   let document = world.map(map)?;
   find(&document.data(), name)?;
   let uses = script_uses(world, name)?;

   if !uses.is_empty() && !is_forced {
      let place = |(file, line): &(PathBuf, usize)| {
         let name = file.file_name().unwrap_or_default().display();
         format!("{name}:{line}")
      };
      let places: Vec<String> = uses.iter().map(place).collect();
      refuse!(
         "scripts name override set {} ({}); change them first",
         repr_text(name),
         places.join(", ")
      );
   }

   document.edit("Remove override set", |map| {
      let place = place_of_set(map, name)?;
      let sets = map.list_or_new(SETS);
      sets.remove(place);

      if sets.is_empty() {
         map.remove(SETS);
      }

      Ok(())
   })
}

/// Renames a set as a step of its map. The scripts that name it are written again at once when they follow; gives
/// their files.
pub fn rename(world: &World, map: &str, old: &str, new: &str, scripts_follow: bool) -> Outcome<Vec<PathBuf>> {
   let document = world.map(map)?;
   find(&document.data(), old)?;
   check_name(world, new, Some(old))?;

   if new == old {
      return Ok(Vec::new());
   }

   document.edit("Rename override set", |map| {
      find_mut(map, old)?.set("name", new);
      Ok(())
   })?;

   if !scripts_follow {
      return Ok(Vec::new());
   }

   let mut written = Vec::new();

   for file in script_sources(world) {
      let text = source_text(&file)?;
      let mut renamed = text.clone();

      // The last ones first: the places of the others stay.
      for place in statements::names_in(&text, old).into_iter().rev() {
         renamed.replace_range(place, new);
      }

      if renamed != text {
         fs::write(&file, renamed)
            .map_err(|problem| StudioError::new(format!("cannot write {}: {problem}", file.display())))?;
         written.push(file);
      }
   }

   Ok(written)
}

/// Sets how long a set lasts: until the map is left, through a flag, or through a variable's value.
pub fn set_lasting(
   map: &mut Json,
   name: &str,
   kind: &str,
   which: Option<&str>,
   value: Option<i64>,
) -> Outcome<()> {
   let set = find_mut(map, name)?;

   if !LASTING.contains(&kind) {
      refuse!("a set lasts {}", LASTING.join(", "));
   }

   if kind == UNTIL_LEFT {
      set.remove("persist");
      return Ok(());
   }

   let Some(which) = which.filter(|which| !which.is_empty()) else {
      refuse!("a set persisting through a {kind} names it");
   };

   if kind == BY_FLAG {
      set.set("persist", Json::object([(BY_FLAG, which.into())]));
      return Ok(());
   }

   let (lowest, highest) = OVERRIDE_VALUES;
   let value = value.unwrap_or(FIRST_VALUE);

   if !(lowest..=highest).contains(&value) || value == 0 {
      refuse!("the variable's value is {lowest} to {highest}, not 0 (clearing the set writes 0)");
   }

   set.set(
      "persist",
      Json::object([(BY_VARIABLE, which.into()), ("value", value.into())]),
   );
   Ok(())
}

/// Lets cells of a set show something on a layer; cells it changes there already show the new look.
pub fn paint(map: &mut Json, name: &str, cells: &[(i64, i64)], layer: i64, look: Look) -> Outcome<()> {
   let listed = find_mut(map, name)?.list_or_new("cells");

   for &(x, y) in cells {
      let cell = cell_with(x, y, layer, look)?;
      let place = Some(Place { x, y, layer });

      // Of cells listed twice, the last one is changed.
      match listed.iter().rposition(|known| place_of(known) == place) {
         Some(known) => listed[known] = cell,
         None => listed.push(cell),
      }
   }

   Ok(())
}

/// Takes cells of a layer out of a set, and gives how many it had. A set keeps at least one cell.
pub fn erase(map: &mut Json, name: &str, cells: &[(i64, i64)], layer: i64) -> Outcome<usize> {
   let set = find_mut(map, name)?;
   let dropped: HashSet<Place> = cells.iter().map(|&(x, y)| Place { x, y, layer }).collect();
   let listed = set.entries("cells");
   let is_kept = |cell: &&Json| place_of(cell).is_none_or(|place| !dropped.contains(&place));
   let kept: Vec<Json> = listed.iter().filter(is_kept).cloned().collect();
   let gone = listed.len() - kept.len();

   if kept.is_empty() && gone > 0 {
      refuse!("a set keeps at least one cell (remove the set instead)");
   }

   set.set("cells", Json::Array(kept));
   Ok(gone)
}

// -- scripts ----------------------------------------------------------------------------------------------------------

/// The files the world's scripts are written in.
fn script_sources(world: &World) -> Vec<PathBuf> {
   let Some(manifest) = script_names::manifest(world) else {
      return Vec::new();
   };
   let Ok(data) = json::load(&manifest) else {
      return Vec::new();
   };
   let folder = manifest.parent().unwrap_or(&manifest);
   let sources = data.entries("sources").iter().filter_map(Json::as_text);
   let files = sources.map(|source| folder.join(source));
   files
      .filter(|file| file.is_file())
      .map(|file| manifest_paths::resolved(&file))
      .collect()
}

fn source_text(file: &PathBuf) -> Outcome<String> {
   match fs::read_to_string(file) {
      Ok(text) => Ok(plain_line_ends(&text)),
      Err(problem) => refuse!("cannot read {}: {problem}", file.display()),
   }
}

/// Where the world's scripts apply or clear a set: the files and lines.
pub fn script_uses(world: &World, name: &str) -> Outcome<Vec<(PathBuf, usize)>> {
   let mut uses = Vec::new();

   for file in script_sources(world) {
      let text = source_text(&file)?;
      let lines = lines_of(&text).into_iter().enumerate();
      let naming = lines.filter(|(_, line)| !statements::names_in(line, name).is_empty());
      uses.extend(naming.map(|(index, _)| (file.clone(), index + 1)));
   }

   Ok(uses)
}

// -- checks -----------------------------------------------------------------------------------------------------------

/// Checks a map with its sets.
pub fn check(world: &World, map: &str) -> Outcome<()> {
   world.compiled_map(map).map(|_| ())
}

/// The sets that last through a flag or a variable the scripts do not have.
pub fn lasting_problems(world: &World, map: &str) -> Outcome<Vec<String>> {
   let document = world.map(map)?;
   let data = document.data();
   let mut problems = Vec::new();

   for set in sets(&data) {
      let lasting = lasting(set);

      if lasting.kind == UNTIL_LEFT {
         continue;
      }

      let kind = lasting.kind;
      let which = repr(lasting.name.as_ref().unwrap_or(&Json::Null));
      let name = repr(set.get("name").unwrap_or(&Json::Null));

      match script_names::of(world) {
         Err(problem) => problems.push(format!(
            "override set {name} persists through {kind} {which}, but {}",
            problem.message()
         )),
         Ok(names) if !is_known(&lasting, &names) => problems.push(format!(
            "override set {name}: the scripts manifest declares no {kind} {which}"
         )),
         Ok(_) => {}
      }
   }

   Ok(problems)
}

/// Whether the scripts have the flag or variable a set lasts through.
fn is_known(lasting: &Lasting, names: &ScriptNames) -> bool {
   let name = lasting.name.as_ref().and_then(Json::as_text);
   name.is_some_and(|name| match lasting.kind {
      BY_FLAG => names.flags.contains_key(name),
      _ => names.variables.contains_key(name),
   })
}

/// What is wrong with a map's sets, or with all maps'.
pub fn diagnostics(world: &World, map: Option<&str>) -> Outcome<Vec<Diagnostic>> {
   let mut maps = map.map_or_else(|| world.map_names(), |map| vec![map.to_string()]);

   if map.is_none() {
      maps.retain(|map| !world.map_head(map).override_sets.is_empty());
   }

   let mut found = Vec::new();

   for map in maps {
      if sets(&world.map(&map)?.data()).is_empty() {
         continue;
      }

      let mut tell = |severity, message: &str| found.push(Diagnostic::on_map(severity, message, &map, None));

      if let Err(refused) = check(world, &map)
         && refused.message().contains("override set")
      {
         tell(Severity::Error, refused.message());
      }

      for problem in lasting_problems(world, &map)? {
         tell(Severity::Warning, &problem);
      }
   }

   Ok(found)
}

// -- showing ----------------------------------------------------------------------------------------------------------

/// The rectangle of a set's cells with a margin around it; nothing without cells.
fn area_of(set: &Json, margin: i64) -> Option<CellArea> {
   let places: Vec<Place> = set.entries("cells").iter().filter_map(place_of).collect();
   let (left, right) = (
      places.iter().map(|place| place.x).min()?,
      places.iter().map(|place| place.x).max()?,
   );
   let (top, bottom) = (
      places.iter().map(|place| place.y).min()?,
      places.iter().map(|place| place.y).max()?,
   );
   let start = Cell::new((left - margin) as i32, (top - margin) as i32);
   let size = |first: i64, last: i64| (last - first + 1 + margin + margin).max(0) as i32;
   Some(CellArea::new(
      start.x,
      start.y,
      size(left, right),
      size(top, bottom),
   ))
}

/// Draws a set's cells with a margin around them, applied or as the map is without it.
pub fn picture(world: &World, map: &str, name: &str, is_applied: bool, margin: i64) -> Outcome<PixelImage> {
   let document = world.map(map)?;
   let area = area_of(find(&document.data(), name)?, margin);
   let compiled = world.compiled_map(map)?;
   let Some(area) = area else {
      refuse!("override set {name} has no cells");
   };
   let set = compiled.override_sets.iter().find(|set| set.name == name);
   let cells = set.filter(|_| is_applied).map_or(&[][..], |set| &set.cells);
   let looks: CellLooks = cells
      .iter()
      .map(|cell| ((cell.cell, cell.layer), cell.look.clone()))
      .collect();
   let look = MapLook {
      looks: Some(&looks),
      ..MapLook::default()
   };
   Ok(render_with(&compiled, area, &look))
}

/// A map's sets with their cells, as lines.
pub fn lines(map: &Json, name: &str) -> Vec<String> {
   let mut lines = Vec::new();

   for set in sets(map) {
      let lasting = lasting(set);
      let which = shown_plainly(lasting.name.as_ref());
      let cells = set.entries("cells");
      let lasts = match lasting.kind {
         UNTIL_LEFT => "until the map is left".to_string(),
         BY_FLAG => format!("while flag {which} is set"),
         _ => format!("while {which} == {}", shown_plainly(lasting.value.as_ref())),
      };
      lines.push(format!(
         "{name}: {}: {} cell(s), {lasts}",
         shown_plainly(set.get("name")),
         cells.len()
      ));

      for cell in cells {
         let look = match cell.get("entries") {
            Some(entries) => format!("entries {}", shown_plainly(Some(entries))),
            None => shown_plainly(cell.get("metatile")),
         };
         let layer = shown_plainly(Some(cell.get("layer").unwrap_or(&0.into())));
         lines.push(format!(
            "  {} layer {layer}: {look}",
            shown_plainly(cell.get("cell"))
         ));
      }
   }

   lines
}

// -- importing --------------------------------------------------------------------------------------------------------

/// Keeps the imported maps' sets that last through names the world's scripts have, under names no other set has.
pub fn import(context: &mut ImportContext) -> Outcome<Vec<String>> {
   let mut taken: HashSet<String> = world_names(context.world).into_keys().collect();
   let names = context.names.as_ref().ok();
   let mut left_out = 0;
   let mut lines = Vec::new();

   for map in context.new_maps.values_mut() {
      left_out += import_map(map, names, &mut taken, &mut lines);
   }

   if left_out > 0 {
      let why = match context.names {
         Ok(_) => "they persist through flags or variables this world's scripts manifest lacks",
         Err(problem) => problem.message(),
      };
      lines.push(format!("override sets: {left_out} left out ({why})"));
   }

   Ok(lines)
}

/// Imports a map's sets, and gives how many are left out.
fn import_map(
   map: &mut Json,
   names: Option<&ScriptNames>,
   taken: &mut HashSet<String>,
   lines: &mut Vec<String>,
) -> usize {
   let Some(Json::Array(given)) = map.get(SETS).cloned() else {
      return 0;
   };
   let given: Vec<Json> = given
      .into_iter()
      .filter(|set| set.as_object().is_some())
      .collect();
   let count = given.len();
   let mut kept = Vec::new();

   for mut set in given {
      let lasting = lasting(&set);

      if lasting.kind != UNTIL_LEFT && !names.is_some_and(|names| is_known(&lasting, names)) {
         continue;
      }

      let name = shown_plainly(set.get("name"));
      let mut new = name.clone();
      let mut number = FIRST_COPY;

      while taken.contains(&new) {
         new = format!("{name}_{number}");
         number += 1;
      }

      if new != name {
         lines.push(format!(
            "override set {name} is {new} here (another map has {name}); its scripts are not imported"
         ));
         set.set("name", new.as_str());
      }

      taken.insert(new);
      kept.push(set);
   }

   let left_out = count - kept.len();

   if kept.is_empty() {
      map.remove(SETS);
   } else {
      map.set(SETS, Json::Array(kept));
   }

   left_out
}
