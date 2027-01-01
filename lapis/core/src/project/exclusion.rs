//! What a game's build does not need: the exclusion manifest (capsule.exclude/1) a game keeps, and what its last
//! build says could be in it.
//!
//! A build folder holds, for each game it built (by the project's "name"), a usage report, a suggested manifest, what
//! the last check of the game's own manifest found, and for a GBA build the program's symbol listing.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;

use super::game_folder;
use super::usage::{self, REPORT_ENDING, USAGE_FOLDER};
use crate::compilers::manifest_paths::{joined, resolved};
use crate::compilers::script::language::VM_MANIFEST;
use crate::documents::DocumentRef;
use crate::engine;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, Layout};
use crate::python_text::lines;
use crate::refuse;

/// The manifest's schema.
pub const SCHEMA: &str = "capsule.exclude/1";

/// The suggested manifest's ending, after the game's name.
const SUGGESTION_ENDING: &str = "exclude.json";

/// The ending of what the last check found.
const FINDINGS_ENDING: &str = "exclude-check.txt";

/// The key of the project that names the manifest.
pub const EXCLUDE_KEY: &str = "exclude";

/// The manifest made when the project names none, from the game folder.
pub const DEFAULT_MANIFEST: &str = "reference/exclude.json";

/// The reason of an item the build did not suggest.
const OWN_REASON: &str = "chosen in the studio";

/// The manifest's list of engine modules.
pub const MODULES: &str = "modules";

/// The manifest's list of script commands.
pub const SCRIPT_OPS: &str = "script_ops";

/// The usage of script commands in a report.
const SCRIPT_OP_CATEGORY: &str = "script.op";

/// The kind of the script machine's own commands.
const GENERIC_KIND: &str = "generic";

/// The engine modules a game can leave out.
const EXCLUDABLE_MODULES: [&str; 5] = ["combine", "growth", "monster", "seq", "storage"];

/// The manifest's layout, which the engine's tool writes too.
pub const LAYOUT: Layout = Layout {
   indent: Some(1),
   ascii: false,
};

/// Keys of a manifest besides its lists.
const OTHER_KEYS: [&str; 4] = ["schema", "game", "generated_from", "about"];

/// The engine's header whose enums are the effect machine's items.
const EFFECT_HEADER: &str = "include/capsule/battle/effect.h";

/// The effect commands nearly every effect program needs: only a game without effect logic can leave them out.
const CORE_EFFECT_OPS: [&str; 8] = ["End", "Push8", "Push16", "Load", "Store", "Jmp", "Jz", "Get"];

/// A list of effect items a game can leave out: every entry of one of the effect machine's enums.
#[derive(Clone, Copy, Debug)]
pub struct EffectList {
   /// Its key in the manifest.
   pub key: &'static str,
   /// What one item is called.
   pub word: &'static str,
   /// Their usage in a report.
   category: &'static str,
   /// The enum that lists them.
   enum_name: &'static str,
   /// Whether the effect compiler writes them as the enum does, and not in snake case.
   is_camel_case: bool,
}

/// The effect lists, in the manifest's order.
pub const EFFECT_LISTS: [EffectList; 3] = [
   EffectList {
      key: "effect_ops",
      word: "op",
      category: "effect.op",
      enum_name: "Op",
      is_camel_case: true,
   },
   EffectList {
      key: "effect_refs",
      word: "read",
      category: "effect.ref",
      enum_name: "Ref",
      is_camel_case: false,
   },
   EffectList {
      key: "effect_hooks",
      word: "hook",
      category: "effect.hook",
      enum_name: "Hook",
      is_camel_case: false,
   },
];

impl EffectList {
   /// The items in the engine's order.
   fn items(&self, header: &str) -> Vec<String> {
      let entries = enum_entries(header, self.enum_name);
      let spelled = |name: &str| {
         if self.is_camel_case {
            name.to_string()
         } else {
            snake_case(name)
         }
      };
      entries.into_iter().map(spelled).collect()
   }
}

/// The entries of one of the header's enums, in order: each on a line of its own. The count at the end is none.
fn enum_entries<'a>(header: &'a str, name: &str) -> Vec<&'a str> {
   let start = format!("enum class {name} : uint8_t\n{{\n");
   let Some(body) = header.split_once(&start).map(|(_, rest)| rest) else {
      return Vec::new();
   };
   let Some((body, _)) = body.split_once("\n};") else {
      return Vec::new();
   };
   let entry = |line: &'a str| {
      let (name, _) = line.strip_prefix("   ")?.split_once(',')?;
      let is_name = name.starts_with(|c: char| c.is_ascii_uppercase())
         && name.chars().all(|c| c.is_ascii_alphanumeric());
      is_name.then_some(name)
   };
   body.lines().filter_map(entry).collect()
}

/// An enum's entry as the effect compiler writes reads and hooks: `MapKind` is `map_kind`.
fn snake_case(name: &str) -> String {
   let mut text = String::new();

   for (place, c) in name.char_indices() {
      if c.is_ascii_uppercase() && place > 0 {
         text.push('_');
      }

      text.push(c.to_ascii_lowercase());
   }

   text
}

/// What the game does with an effect item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectState {
   /// The game's logic uses it.
   Used,
   /// The logic does not use it, and the manifest does not exclude it.
   Unused,
   /// The manifest excludes it.
   Excluded,
   /// The build offers it, and the manifest does not exclude it yet.
   Suggested,
}

impl EffectState {
   /// Every state, in the order they are offered.
   pub const ALL: [Self; 4] = [Self::Used, Self::Unused, Self::Excluded, Self::Suggested];

   /// Its word on the command line.
   pub fn word(self) -> &'static str {
      match self {
         Self::Used => "used",
         Self::Unused => "unused",
         Self::Excluded => "excluded",
         Self::Suggested => "suggested",
      }
   }

   /// The state with a word.
   pub fn named(word: &str) -> Option<Self> {
      Self::ALL.into_iter().find(|state| state.word() == word)
   }

   /// Whether an item is in the state.
   fn holds(self, row: &ItemRow) -> bool {
      let is_kept = !row.is_excluded;

      match self {
         Self::Used => is_kept && row.uses != 0,
         Self::Unused => is_kept && row.uses == 0,
         Self::Excluded => row.is_excluded,
         Self::Suggested => is_kept && row.uses == 0 && row.is_suggested,
      }
   }
}

/// Which effect items are shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EffectFilter {
   /// A part of the name, in any case.
   pub text: String,
   /// What the items are called: an [`EffectList`]'s word.
   pub kind: Option<&'static str>,
   /// What the game does with them.
   pub state: Option<EffectState>,
}

impl EffectFilter {
   /// Whether an item is shown.
   pub fn keeps(&self, row: &ItemRow) -> bool {
      row.name.to_lowercase().contains(&self.text.trim().to_lowercase())
         && self.kind.is_none_or(|kind| row.word() == kind)
         && self.state.is_none_or(|state| state.holds(row))
   }
}

/// How bad something a check found is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
   /// The build fails.
   Error,
   /// Something to look at.
   Warning,
   /// Something that could be left out.
   Note,
}

impl Level {
   /// Its word.
   pub fn word(self) -> &'static str {
      match self {
         Self::Error => "error",
         Self::Warning => "warning",
         Self::Note => "note",
      }
   }
}

/// What a build folder says about a game.
#[derive(Debug)]
pub struct BuildUsage {
   /// The game's name.
   pub game: String,
   /// The usage report.
   pub report: Json,
   /// The manifest the build suggests.
   pub suggestion: Option<Json>,
   /// What the last check of the game's manifest found.
   pub findings: Vec<(Level, String)>,
   /// The report against the GBA program's symbols.
   pub linked: Option<Json>,
   /// The symbol listing.
   pub listing: Option<PathBuf>,
}

/// An engine module in the table of what a build uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleRow {
   /// The module.
   pub name: String,
   /// The categories of the report that use it.
   pub used_by: Vec<String>,
   /// Whether a game can leave it out.
   pub is_excludable: bool,
   /// Whether the build suggests it.
   pub is_suggested: bool,
   /// Whether no record names it but the game's own code calls it.
   pub is_called: bool,
   /// Whether the game's manifest leaves it out.
   pub is_excluded: bool,
   /// Bytes in the GBA program; nothing without a listing.
   pub gba_bytes: Option<i64>,
}

/// A script command or an effect item in the table of what a build uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemRow {
   /// The manifest's list it belongs to.
   pub list: &'static str,
   /// The item.
   pub name: String,
   /// How often the game uses it.
   pub uses: i64,
   /// Whether the build suggests it.
   pub is_suggested: bool,
   /// Whether the game's manifest leaves it out.
   pub is_excluded: bool,
   /// Whether nearly every effect program needs it.
   pub is_core: bool,
}

impl ItemRow {
   /// What an effect item is called.
   pub fn word(&self) -> &'static str {
      let list = EFFECT_LISTS.iter().find(|list| list.key == self.list);
      list.map_or(self.list, |list| list.word)
   }
}

/// The lists of a manifest, in order.
fn lists() -> impl Iterator<Item = &'static str> {
   [MODULES, SCRIPT_OPS]
      .into_iter()
      .chain(EFFECT_LISTS.iter().map(|list| list.key))
}

/// The name a build gives a game's files.
pub fn game_name(project: &DocumentRef) -> Outcome<String> {
   match project.data().text("name").filter(|name| !name.is_empty()) {
      Some(name) => Ok(name.to_string()),
      None => refuse!("the project has no \"name\" (the build names its usage report after it)"),
   }
}

/// Checks a manifest's shape. What it is called stands before each message.
fn check(manifest: &Json, place: &str) -> Outcome<()> {
   let place = if place.is_empty() {
      String::new()
   } else {
      format!("{place}: ")
   };

   if manifest.text("schema") != Some(SCHEMA) {
      refuse!("{place}schema must be {SCHEMA}");
   }

   let keys = manifest
      .as_object()
      .into_iter()
      .flatten()
      .map(|(key, _)| key.as_str());
   let mut unknown: Vec<&str> = keys
      .filter(|key| !OTHER_KEYS.contains(key) && !lists().any(|list| list == *key))
      .collect();
   unknown.sort_unstable();

   if !unknown.is_empty() {
      refuse!("{place}unknown key(s) {}", unknown.join(", "));
   }

   for key in lists() {
      let Some(items) = manifest.get(key) else {
         continue;
      };
      let Some(items) = items.as_array() else {
         refuse!("{place}{key} must be a list");
      };
      let is_item = |item: &Json| {
         let knows = |key: &String| key == "name" || key == "reason";
         item.text("name").is_some() && item.as_object().is_some_and(|item| item.keys().all(knows))
      };

      if !items.iter().all(is_item) {
         refuse!("{place}{key}: each item is {{\"name\": ..., \"reason\": ...}}");
      }
   }

   Ok(())
}

/// Reads a manifest.
pub fn load(path: &Path) -> Outcome<Json> {
   let shown = path.display().to_string();
   let manifest = json::load_any(path).map_err(|problem| StudioError::new(format!("{shown}: {problem}")))?;
   check(&manifest, &shown)?;
   Ok(manifest)
}

/// What a check's output says, without its summary line.
fn findings_in(text: &str) -> Vec<(Level, String)> {
   let finding = |line: &str| {
      [Level::Error, Level::Warning, Level::Note]
         .into_iter()
         .find_map(|level| {
            let text = line.strip_prefix(level.word())?.strip_prefix(": ")?;
            Some((level, text.to_string()))
         })
   };
   lines(text).into_iter().filter_map(finding).collect()
}

/// The first file with a name in a folder or below it.
fn find_below(folder: &Path, name: &str) -> Option<PathBuf> {
   let here = folder.join(name);

   if here.exists() {
      return Some(here);
   }

   let below = fs::read_dir(folder).ok()?.flatten();
   below
      .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
      .find_map(|entry| find_below(&entry.path(), name))
}

/// Reads what a build folder says about a game.
pub fn read_build(build: &Path, game: &str) -> Outcome<BuildUsage> {
   let folder = joined(build, USAGE_FOLDER);
   let report_path = folder.join(format!("{game}.{REPORT_ENDING}"));

   if !report_path.is_file() {
      refuse!(
         "no usage report at {} (build the game: its target capsule_{game}_usage)",
         report_path.display()
      );
   }

   let report = usage::read_report(&report_path)?;
   let suggested = folder.join(format!("{game}.{SUGGESTION_ENDING}"));
   let found = folder.join(format!("{game}.{FINDINGS_ENDING}"));
   let suggestion = suggested.is_file().then(|| load(&suggested)).transpose()?;
   let findings = if found.is_file() {
      findings_in(&usage::read_any_text(&found)?)
   } else {
      Vec::new()
   };
   let listing = find_below(build, &format!("capsule_{game}.nm"));
   let linked = match &listing {
      Some(listing) => Some(usage::compare(
         &report,
         &usage::linked(&usage::read_any_text(listing)?)?,
      )),
      None => None,
   };
   Ok(BuildUsage {
      game: game.to_string(),
      report,
      suggestion,
      findings,
      linked,
      listing,
   })
}

/// The manifest a project names.
pub fn manifest_path(project: &DocumentRef) -> Outcome<Option<PathBuf>> {
   let data = project.data();
   let Some(path) = data.given(EXCLUDE_KEY) else {
      return Ok(None);
   };

   match path.as_text().filter(|path| !path.is_empty()) {
      Some(path) => Ok(Some(resolved(&game_folder(project).join(path)))),
      None => refuse!("'{EXCLUDE_KEY}' must be a path relative to the game folder"),
   }
}

/// The game's own manifest; nothing when the project names none or its file is not there yet.
pub fn read_manifest(project: &DocumentRef) -> Outcome<Option<Json>> {
   match manifest_path(project)?.filter(|path| path.is_file()) {
      Some(path) => load(&path).map(Some),
      None => Ok(None),
   }
}

/// The names in one of a manifest's lists.
pub fn names(manifest: Option<&Json>, list: &str) -> Vec<String> {
   let items = manifest.map_or(&[][..], |manifest| manifest.entries(list));
   items
      .iter()
      .filter_map(|item| item.text("name"))
      .map(str::to_string)
      .collect()
}

/// The script machine's own commands, by their numbers.
fn script_ops() -> Outcome<Vec<String>> {
   let path = engine::root()?.join(VM_MANIFEST);
   let table =
      json::load(&path).map_err(|problem| StudioError::new(format!("{}: {problem}", path.display())))?;
   let mut ops: Vec<&Json> = table
      .entries("ops")
      .iter()
      .filter(|op| op.text("kind") == Some(GENERIC_KIND))
      .collect();
   ops.sort_by_key(|op| op.integer("id"));
   Ok(ops
      .iter()
      .filter_map(|op| op.text("name"))
      .map(str::to_string)
      .collect())
}

/// Every module of the report.
pub fn module_rows(usage: &BuildUsage, manifest: Option<&Json>) -> Vec<ModuleRow> {
   let suggested = names(usage.suggestion.as_ref(), MODULES);
   let excluded = names(manifest, MODULES);
   let bytes_of = |name: &str| {
      let linked = usage.linked.as_ref()?.get("modules")?;
      Some(
         linked
            .get(name)
            .and_then(|module| module.integer("bytes"))
            .unwrap_or(0),
      )
   };
   let mut rows: Vec<ModuleRow> = usage::modules(&usage.report)
      .map(|(name, module)| {
         let is_excludable = EXCLUDABLE_MODULES.contains(&name.as_str());
         let is_suggested = suggested.contains(name);
         ModuleRow {
            name: name.clone(),
            used_by: module.entries("by").iter().map(json::plain).collect(),
            is_excludable,
            is_suggested,
            is_called: is_excludable
               && !usage::is_used(module)
               && usage.suggestion.is_some()
               && !is_suggested,
            is_excluded: excluded.contains(name),
            gba_bytes: bytes_of(name),
         }
      })
      .collect();
   rows.sort_by(|a, b| a.name.cmp(&b.name));
   rows
}

/// The rows of one of the manifest's lists.
fn item_rows(
   usage: &BuildUsage,
   manifest: Option<&Json>,
   list: &'static str,
   category: &str,
   items: impl IntoIterator<Item = String>,
) -> Vec<ItemRow> {
   let known = |manifest: Option<&Json>| names(manifest, list).into_iter().collect::<HashSet<_>>();
   let (suggested, excluded) = (known(usage.suggestion.as_ref()), known(manifest));
   items
      .into_iter()
      .map(|name| ItemRow {
         list,
         uses: usage::uses(&usage.report, category, &name),
         is_suggested: suggested.contains(&name),
         is_excluded: excluded.contains(&name),
         is_core: false,
         name,
      })
      .collect()
}

/// Every command of the script machine.
pub fn op_rows(usage: &BuildUsage, manifest: Option<&Json>) -> Outcome<Vec<ItemRow>> {
   Ok(item_rows(
      usage,
      manifest,
      SCRIPT_OPS,
      SCRIPT_OP_CATEGORY,
      script_ops()?,
   ))
}

/// Every effect item a game can leave out; none when the engine's header cannot be read.
pub fn effect_rows(usage: &BuildUsage, manifest: Option<&Json>) -> Vec<ItemRow> {
   let header = engine::root().ok().map(|root| root.join(EFFECT_HEADER));
   let header = header.and_then(|path| fs::read_to_string(path).ok());
   let header = header.unwrap_or_default().replace("\r\n", "\n");
   let mut rows: Vec<ItemRow> = EFFECT_LISTS
      .iter()
      .flat_map(|list| item_rows(usage, manifest, list.key, list.category, list.items(&header)))
      .collect();

   for row in rows.iter_mut().filter(|row| row.list == EFFECT_LISTS[0].key) {
      row.is_core = CORE_EFFECT_OPS.contains(&row.name.as_str());
   }

   rows
}

/// What is chosen to be left out, by the manifest's lists. Effect lists without an entry stay as they are.
pub type Chosen = IndexMap<&'static str, Vec<String>>;

/// Everything a build suggests.
pub fn suggested(usage: &BuildUsage) -> Chosen {
   lists()
      .map(|list| (list, names(usage.suggestion.as_ref(), list)))
      .collect()
}

/// A manifest with the chosen items, each with a reason: the build's, else the old manifest's.
pub fn manifest_of(usage: &BuildUsage, chosen: &Chosen, old: Option<&Json>) -> Json {
   let suggestion = usage.suggestion.as_ref();
   let reason_in = |manifest: Option<&Json>, list: &str, name: &str| {
      let items = manifest?.entries(list);
      let item = items.iter().rev().find(|item| item.text("name") == Some(name))?;
      Some(item.get("reason").cloned().unwrap_or_else(|| "".into()))
   };
   let generated_from = suggestion
      .and_then(|suggestion| suggestion.get("generated_from").cloned())
      .unwrap_or_else(|| format!("{USAGE_FOLDER}/{}.{REPORT_ENDING}", usage.game).into());
   let mut manifest = Json::object([
      ("schema", SCHEMA.into()),
      ("game", usage.game.as_str().into()),
      ("generated_from", generated_from),
   ]);

   for list in lists() {
      let kept = || names(old, list);
      let items = chosen.get(list).cloned().unwrap_or_else(kept);
      let mut listed = HashSet::new();
      let items = items
         .into_iter()
         .filter(|name| listed.insert(name.clone()))
         .map(|name| {
            let reason = reason_in(suggestion, list, &name).or_else(|| reason_in(old, list, &name));
            let reason = reason.filter(Json::is_true).unwrap_or_else(|| OWN_REASON.into());
            Json::object([("name", name.into()), ("reason", reason)])
         });
      manifest.set(list, Json::array(items));
   }

   manifest
}

/// Writes the game's manifest. When the project names none it goes to [`DEFAULT_MANIFEST`], which the project then
/// names; saving the project is up to the caller. Gives the file, and whether the project was changed.
pub fn save(project: &DocumentRef, manifest: &Json) -> Outcome<(PathBuf, bool)> {
   check(manifest, "")?;
   let named = manifest_path(project)?;
   let is_new = named.is_none();
   let path = named.unwrap_or_else(|| resolved(&game_folder(project).join(DEFAULT_MANIFEST)));

   if let Err(problem) = json::save_as(&path, manifest, Some(LAYOUT)) {
      refuse!("cannot write {}: {problem}", path.display());
   }

   if is_new {
      project.edit("Name the exclusion manifest", |data| {
         data.set(EXCLUDE_KEY, DEFAULT_MANIFEST);
         Ok(())
      })?;
   }

   Ok((path, is_new))
}

/// What a module's row says.
fn module_state(row: &ModuleRow) -> String {
   if row.is_excluded {
      "excluded".to_string()
   } else if row.is_suggested {
      "can be excluded".to_string()
   } else if row.is_called {
      "called by the game's code".to_string()
   } else if row.used_by.is_empty() {
      "kept".to_string()
   } else {
      format!("used by {}", row.used_by.join(", "))
   }
}

/// The effect items as text: how many there are of each kind, then those a filter keeps.
fn effect_summary(rows: &[ItemRow], filter: &EffectFilter) -> Vec<String> {
   if rows.is_empty() {
      return Vec::new();
   }

   let mut text = vec!["Effect items (excludable):".to_string()];

   for word in EFFECT_LISTS.map(|list| list.word) {
      let items: Vec<&ItemRow> = rows.iter().filter(|row| row.word() == word).collect();
      let count = |counts: fn(&ItemRow) -> bool| items.iter().filter(|row| counts(row)).count();

      if !items.is_empty() {
         text.push(format!(
            "   {} {word}s: {} used, {} excluded, {} more can be",
            items.len(),
            count(|row| row.uses > 0),
            count(|row| row.is_excluded),
            count(|row| row.is_suggested && !row.is_excluded)
         ));
      }
   }

   let shown: Vec<&ItemRow> = rows.iter().filter(|row| filter.keeps(row)).collect();

   if shown.len() < rows.len() {
      text.push(format!("   ({} of {} shown)", shown.len(), rows.len()));
   }

   for row in shown {
      let state = if row.is_excluded {
         "excluded".to_string()
      } else if row.is_suggested {
         "can be excluded".to_string()
      } else if row.uses == 0 {
         "kept".to_string()
      } else {
         format!("used {} time(s)", row.uses)
      };
      let core = if row.is_core { " (core)" } else { "" };
      text.push(format!("   {} {}: {state}{core}", row.word(), row.name));
   }

   text
}

/// What a build uses, as text. The filter says which effect items are listed.
pub fn summary(usage: &BuildUsage, manifest: Option<&Json>, filter: &EffectFilter) -> Outcome<String> {
   let mut text = vec![format!("Build usage of {}", usage.game)];

   if usage.suggestion.is_none() {
      text.push(
         "   (the build wrote no suggestion: build with an engine that has the exclusion manifest)"
            .to_string(),
      );
   }

   text.push("Modules (excludable):".to_string());

   for row in module_rows(usage, manifest)
      .iter()
      .filter(|row| row.is_excludable)
   {
      let size = match row.gba_bytes {
         Some(bytes) if bytes != 0 => format!(", {bytes} B on the GBA"),
         _ => String::new(),
      };
      text.push(format!("   {}: {}{size}", row.name, module_state(row)));
   }

   let ops = op_rows(usage, manifest)?;
   let count = |counts: fn(&ItemRow) -> bool| ops.iter().filter(|op| counts(op)).count();
   text.push(format!(
      "Script ops: {} excluded, {} more can be, {} used by the scripts",
      count(|op| op.is_excluded),
      count(|op| op.is_suggested && !op.is_excluded),
      count(|op| op.uses > 0)
   ));
   text.extend(effect_summary(&effect_rows(usage, manifest), filter));

   if !usage.findings.is_empty() {
      text.push("The last build's check:".to_string());
      let found = usage.findings.iter();
      text.extend(found.map(|(level, text)| format!("   {}: {text}", level.word())));
   }

   Ok(text.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_the_items_of_an_enum() {
      let header = "enum class Op : uint8_t\n{\n   End,   ///< Stops, at once.\n   /// Note,\n   Push8,\n   NUM_OPS   \
                    ///< Count.\n};\nenum class Ref : uint8_t\n{\n   MapKind,\n   AiScore,\n};\n";
      assert_eq!(enum_entries(header, "Op"), ["End", "Push8"]);
      assert_eq!(EFFECT_LISTS[1].items(header), ["map_kind", "ai_score"]);
      assert!(enum_entries(header, "Hook").is_empty());
   }
}
