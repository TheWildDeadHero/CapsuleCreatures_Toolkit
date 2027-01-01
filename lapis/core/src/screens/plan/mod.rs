//! Screen plans: what each layer, palette, window and sprite of a full-screen scene is, the order of a frame's steps,
//! and how the scene opens and leaves. A plan is a file beside the asset manifest whose graphics it shows.

use std::path::{Path, PathBuf};

use crate::assets::palette_png::file_problem;
use crate::compilers::manifest_paths::resolved;
use crate::documents::{Document, DocumentRef};
use crate::error::Outcome;
use crate::json::{self, Json, format_flat, plain, repr, repr_text};
use crate::refuse;

pub mod display;
pub mod engine_words;
pub mod export;
pub mod fades;
pub mod fields;
pub mod memory;
pub mod problems;

use engine_words::{EngineList, default_steps, max_steps};
use fades::{TRANSITIONS, exit_frames, exit_of, new_transitions, read_fade, transition};
pub use fields::{Field, FieldKind, Item, Section, items};
pub use problems::{Problem, Severity, check};

/// The schema of plans.
pub const PLAN_SCHEMA: &str = "capsule.screen-plan/1";

/// The end of a plan's file name.
pub const PLAN_SUFFIX: &str = ".screen.json";

/// The folder beside a manifest that new plans are written to.
const PLAN_FOLDER: &str = "screens";

/// The manifest of a plan that names none.
const DEFAULT_ASSETS: &str = "../assets.json";

/// Background layers.
pub const LAYERS: i64 = 4;

/// Display modes.
pub const MODES: i64 = 3;

/// Priorities.
pub const PRIORITIES: i64 = 4;

/// Blocks of tiles in background memory.
pub const CHAR_BLOCKS: i64 = 4;

/// Blocks of map entries in background memory.
pub const SCREEN_BLOCKS: i64 = 32;

/// Highest entry a map has.
pub const MAX_MAP_OFFSET: i64 = 4096;

/// Tiles of sprite memory.
pub const OBJECT_TILES: i64 = 1024;

/// Palette banks of sprites.
pub const OBJECT_BANKS: i64 = 16;

/// Whether a text is a name plans use: small letters, digits and "_", a letter first.
pub fn is_name(text: &str) -> bool {
   let is_rest = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
   text.starts_with(|c: char| c.is_ascii_lowercase()) && text.chars().all(is_rest)
}

/// Checks a plan's name.
pub fn check_name(name: &str) -> Outcome<()> {
   if !is_name(name) {
      refuse!(
         "a plan's name is snake_case (letters, digits, _), got {}",
         repr_text(name)
      );
   }

   Ok(())
}

/// A new plan.
pub fn empty(name: &str, assets: &str) -> Outcome<Json> {
   let list = || Json::Array(Vec::new());
   Ok(Json::object([
      ("schema", PLAN_SCHEMA.into()),
      ("name", name.into()),
      ("assets", assets.into()),
      ("mode", 0.into()),
      ("layers", list()),
      ("palettes", list()),
      ("windows", list()),
      ("sheets", list()),
      ("sprites", list()),
      ("steps", Json::array(default_steps()?)),
      ("transitions", new_transitions()),
   ]))
}

/// The plans of an asset manifest: those beside it and in its folder of plans.
pub fn plan_files(manifest: &Document) -> Vec<PathBuf> {
   let own = resolved(manifest.path());
   let mut found = Vec::new();

   for folder in [
      manifest.folder().to_path_buf(),
      manifest.folder().join(PLAN_FOLDER),
   ] {
      let files = std::fs::read_dir(&folder).into_iter().flatten().flatten();
      let mut files: Vec<PathBuf> = files
         .map(|file| file.path())
         .filter(|path| path.to_string_lossy().ends_with(PLAN_SUFFIX))
         .collect();
      files.sort();

      for path in files {
         let Ok(plan) = json::load(&path) else {
            continue;
         };
         let assets = plan.get("assets").map(plain).unwrap_or_default();

         if plan.text("schema") == Some(PLAN_SCHEMA) && resolved(&folder.join(assets)) == own {
            found.push(resolved(&path));
         }
      }
   }

   found
}

/// Writes a new plan of a manifest.
pub fn create(manifest: &Document, name: &str) -> Outcome<DocumentRef> {
   check_name(name)?;
   let folder = manifest.folder().join(PLAN_FOLDER);
   let file = format!("{name}{PLAN_SUFFIX}");
   let path = folder.join(&file);

   if path.exists() {
      refuse!("{file} exists");
   }

   std::fs::create_dir_all(&folder).map_err(|problem| file_problem(&problem, &folder))?;
   let assets = manifest.path().file_name().unwrap_or_default().to_string_lossy();
   let plan = Document::new(empty(name, &format!("../{assets}"))?, &path, PLAN_SCHEMA)?;
   plan.save()?;
   Ok(plan)
}

/// Opens a plan.
pub fn open(path: &Path) -> Outcome<DocumentRef> {
   Document::open_named(path, PLAN_SCHEMA)
}

/// The asset manifest a plan names.
pub fn manifest_path(plan: &Document) -> PathBuf {
   let data = plan.data();
   let assets = data.get("assets").map_or(DEFAULT_ASSETS.to_string(), plain);
   resolved(&plan.folder().join(assets))
}

/// The items of a list to change.
fn list_mut(plan: &mut Json, section: Section) -> Outcome<&mut Vec<Json>> {
   let key = section.key();

   if plan.get(key).is_some_and(|items| items.as_array().is_none()) {
      refuse!("{key} is not a list; fix the file by hand");
   }

   Ok(plan.list_or_new(key))
}

/// Adds an item with some fields set, and gives its place. A new layer takes a free background, and a new sheet a
/// free tag.
pub fn add_item(
   plan: &mut Json,
   section: Section,
   place: Option<usize>,
   mut fields: Vec<(String, Json)>,
) -> Outcome<usize> {
   list_mut(plan, section)?;
   let has = |fields: &[(String, Json)], key: &str| fields.iter().any(|(known, _)| known == key);

   if section == Section::Layers && !has(&fields, "bg") {
      let first = items(plan, section).filter(|item| !item.is_on("later"));
      let taken: Vec<i64> = first.map(|item| item.number("bg")).collect();
      let free = (0..LAYERS).find(|layer| !taken.contains(layer)).unwrap_or(0);
      fields.push(("bg".into(), free.into()));

      if !has(&fields, "screen_block") {
         fields.push(("screen_block".into(), (SCREEN_BLOCKS - 1 - free).into()));
      }
   }

   if section == Section::Sheets && !has(&fields, "tag") {
      let highest = items(plan, section).map(|item| item.number("tag")).max();
      fields.push(("tag".into(), (highest.unwrap_or(0).max(0) + 1).into()));
   }

   let mut item = Json::object([]);

   for field in section.fields() {
      item.set(field.key, field.default());
   }

   for (key, value) in &fields {
      item.set(key, section.field(key)?.checked(value)?);
   }

   let list = list_mut(plan, section)?;
   let place = place.unwrap_or(list.len()).min(list.len());
   list.insert(place, item);
   Ok(place)
}

/// Sets fields of an item.
pub fn set_item(plan: &mut Json, section: Section, index: i64, fields: &[(String, Json)]) -> Outcome<()> {
   let key = section.key();
   let list = list_mut(plan, section)?;
   let count = list.len();
   let Some(item) = usize::try_from(index).ok().and_then(|index| list.get_mut(index)) else {
      refuse!("{key} has no item {index} (it has {count})");
   };
   let mut checked = Vec::new();

   for (key, value) in fields {
      checked.push((key, section.field(key)?.checked(value)?));
   }

   for (key, value) in checked {
      item.set(key, value);
   }

   Ok(())
}

/// Takes an item out.
pub fn remove_item(plan: &mut Json, section: Section, index: i64) -> Outcome<()> {
   let list = list_mut(plan, section)?;

   match usize::try_from(index).ok().filter(|&index| index < list.len()) {
      Some(index) => list.remove(index),
      None => refuse!("{} has no item {index}", section.key()),
   };

   Ok(())
}

/// Moves an item up (-1) or down (1) its list, and gives its new place.
pub fn move_item(plan: &mut Json, section: Section, index: i64, by: i64) -> Outcome<i64> {
   let list = list_mut(plan, section)?;
   let places = 0..list.len() as i64;
   let to = index.saturating_add(by);

   if !places.contains(&index) || !places.contains(&to) {
      return Ok(index);
   }

   list.swap(index as usize, to as usize);
   Ok(to)
}

/// Sets the display mode.
pub fn set_mode(plan: &mut Json, mode: i64) -> Outcome<()> {
   if !(0..MODES).contains(&mode) {
      refuse!("mode is 0-{}", MODES - 1);
   }

   plan.set("mode", mode);
   Ok(())
}

/// Sets the plan's name.
pub fn set_name(plan: &mut Json, name: &str) -> Outcome<()> {
   check_name(name)?;
   plan.set("name", name);
   Ok(())
}

/// Sets the order of a frame's steps.
pub fn set_steps(plan: &mut Json, steps: &[String]) -> Outcome<()> {
   let known = EngineList::Steps.words()?;
   let unknown: Vec<&str> = steps
      .iter()
      .map(String::as_str)
      .filter(|step| !known.has(step))
      .collect();

   if !unknown.is_empty() {
      refuse!(
         "unknown steps {} (known: {})",
         unknown.join(", "),
         known.joined(", ")
      );
   }

   if steps.len() as i64 > max_steps() {
      refuse!(
         "{} steps; a screen's frame has at most {}",
         steps.len(),
         max_steps()
      );
   }

   plan.set("steps", Json::array(steps.iter().map(String::as_str)));
   Ok(())
}

/// The steps of a plan's frames.
pub fn steps_of(plan: &Json) -> Outcome<Vec<String>> {
   match plan.get("steps") {
      Some(steps) => Ok(steps.as_array().into_iter().flatten().map(plain).collect()),
      None => default_steps(),
   }
}

/// Whether two values are the same to Python, for which a switch is a number too.
fn is_same(one: &Json, other: &Json) -> bool {
   let number = crate::compilers::manifests::loose_integer;
   one == other || number(one).is_some_and(|value| number(other) == Some(value))
}

/// The plan on some lines.
pub fn describe(plan: &Json) -> Outcome<Vec<String>> {
   let own = |key: &str| plain(plan.get(key).unwrap_or(&Json::Null));
   let mode = plan.get("mode").map_or("0".to_string(), plain);
   let mut lines = vec![format!(
      "plan {}: mode {mode}, assets {}",
      own("name"),
      own("assets")
   )];

   for section in Section::ALL {
      for (i, item) in items(plan, section).enumerate() {
         let shown = section.fields().iter().filter_map(|field| {
            let value = item.value(field.key);
            let is_shown = !is_same(&value, &field.default()) || ["bg", "tag", "name"].contains(&field.key);
            is_shown.then(|| format!("{}={}", field.key, plain(&value)))
         });
         lines.push(format!(
            "{} {i}: {}",
            section.key(),
            shown.collect::<Vec<_>>().join(", ")
         ));
      }
   }

   lines.push(format!("steps: {}", steps_of(plan)?.join(", ")));

   for moment in TRANSITIONS {
      let value = transition(plan, moment);
      let text = value
         .as_text()
         .map_or_else(|| format_flat(&value), str::to_string);
      lines.push(format!("transition {moment}: {text}"));
   }

   for (i, window) in items(plan, Section::Windows).enumerate() {
      lines.push(format!(
         "window {i} {} storage: {}",
         window.text("name"),
         memory::window_storage(window).text()
      ));
   }

   let (tiles, bytes) = memory::windows_storage(plan);
   lines.push(format!("window buffers: {tiles} tiles, {bytes} bytes"));
   let exit = exit_of(plan);
   lines.push(format!("exit: {}", exit.text()));

   match exit_frames(plan) {
      Ok(frames) => lines.extend(
         frames
            .iter()
            .map(|(frame, what)| format!("  frame {frame}: {what}")),
      ),
      // What is wrong with the fade itself is said here; a wrong color ends the whole text.
      Err(problem) if exit.is_at_once() || read_fade(&transition(plan, "out")).is_err() => {
         lines.push(format!("  {problem}"));
      }
      Err(problem) => return Err(problem),
   }

   Ok(lines)
}

/// A plan's mode as a number; what else stands there is refused.
fn mode_of(plan: &Json) -> Outcome<i64> {
   let mode = plan.get("mode").cloned().unwrap_or(0.into());
   match crate::compilers::manifests::loose_integer(&mode).filter(|mode| (0..MODES).contains(mode)) {
      Some(mode) => Ok(mode),
      None => refuse!("mode {}: 0-{}", repr(&mode), MODES - 1),
   }
}
