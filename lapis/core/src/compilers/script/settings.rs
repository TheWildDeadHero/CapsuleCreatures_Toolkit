//! The settings of a scripts manifest: what the build is and which boxes, statistics and switches it has.

use indexmap::IndexMap;

use super::super::manifests::asset_key;
use super::language::{Language, VM_OPTIONS};
use crate::error::Outcome;
use crate::json::{Json, JsonObject, repr, repr_text};
use crate::refuse;

/// What a scripts manifest says it is.
pub const SCHEMA: &str = "capsule.scripts/1";

/// The key that names the file of the recorded save shapes.
pub const HISTORY_KEY: &str = "save_history";

/// The key that names the record layout of a game without battle data.
pub const RECORD_LAYOUT_KEY: &str = "record_layout";

/// The game a manifest builds when it names none.
pub const DEFAULT_GAME: &str = "base";

/// The call stack's depth when a manifest names none.
pub const DEFAULT_STACK_DEPTH: i64 = 20;

/// The highest first local ID of a game's numbering.
pub const MAX_OBJECT_BASE: i64 = 1;

/// The namespace of a statistic's key in saves.
const STAT_NAMESPACE: &str = "stat";

/// A statistic's highest value when it names none.
const MAX_STAT: i64 = 0xFFFF_FFFF;

/// The keys of a scripts manifest besides the editor's own.
const KEYS: [&str; 21] = [
   "schema",
   "sources",
   "game",
   "games",
   "stack_depth",
   "assets",
   "world",
   "placeholders",
   "terms",
   "battle",
   HISTORY_KEY,
   "object_base",
   "warn_unused",
   "glitches",
   "vm",
   "name_kinds",
   "counters",
   "stats",
   "stats_port",
   "bestiary",
   RECORD_LAYOUT_KEY,
];

/// A box on screen that shows a variable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CounterBox {
   /// The variable.
   pub variable: String,
   /// What stands beside the number.
   pub label: String,
}

/// A statistic of the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statistic {
   /// The variable that holds it; without one the engine holds it under the key.
   pub variable: Option<String>,
   /// Its key in saves.
   pub key: u32,
   /// Its highest value.
   pub highest: i64,
}

/// The settings of a scripts manifest.
#[derive(Clone, Debug, Default)]
pub struct Settings {
   /// The sources, relative to the manifest.
   pub sources: Vec<String>,
   /// The game this builds.
   pub game: Json,
   /// The games there are, when the manifest lists them.
   pub games: Option<Vec<Json>>,
   /// The call stack's depth.
   pub stack_depth: i64,
   /// The first local ID of the game's numbering.
   pub object_base: i64,
   /// The game's own kinds of names.
   pub name_kinds: Vec<String>,
   /// The counter boxes.
   pub counters: IndexMap<String, CounterBox>,
   /// The statistics.
   pub statistics: IndexMap<String, Statistic>,
   /// The switches of the VM, as bits.
   pub vm_flags: u32,
   /// Whether flags and variables nothing uses are reported.
   pub warns_unused: bool,
   /// The glitches, and whether each is on.
   pub glitches: IndexMap<String, bool>,
}

impl Settings {
   /// Reads the settings, in the order their problems are reported.
   pub fn read(manifest: &Json, language: &Language) -> Outcome<Self> {
      let empty = Json::Object(JsonObject::new());

      for key in manifest.as_object().into_iter().flat_map(JsonObject::keys) {
         if key != "editor" && !KEYS.contains(&key.as_str()) {
            refuse!("unknown manifest key {}", repr_text(key));
         }
      }

      if manifest.text("schema") != Some(SCHEMA) {
         refuse!("schema must be '{SCHEMA}'");
      }

      let sources = match manifest.get("sources") {
         None => Some(Vec::new()),
         Some(sources) => sources.as_array().and_then(|sources| {
            sources
               .iter()
               .map(|path| path.as_text().map(str::to_string))
               .collect()
         }),
      };
      let Some(sources) = sources else {
         refuse!("sources must be a list of file paths");
      };
      let game = manifest.get("game").cloned().unwrap_or(DEFAULT_GAME.into());
      let games = match manifest.given("games") {
         None => None,
         Some(Json::Array(games)) if games.contains(&game) => Some(games.clone()),
         Some(_) => refuse!("game {} is not in games", repr(&game)),
      };
      let deepest = language.constant("kMaxStack");
      let stack_depth = match manifest.get("stack_depth") {
         None => Some(DEFAULT_STACK_DEPTH),
         Some(depth) => counted(depth).filter(|depth| (1..=deepest).contains(depth)),
      };
      let Some(stack_depth) = stack_depth else {
         refuse!("stack_depth must be 1-{deepest}");
      };
      let object_base = manifest.get("object_base").map_or(Some(0), Json::as_integer);
      let Some(object_base) = object_base.filter(|base| (0..=MAX_OBJECT_BASE).contains(base)) else {
         refuse!("object_base must be 0-{MAX_OBJECT_BASE}");
      };
      let name_kinds = name_kinds(manifest.get("name_kinds"), language)?;
      let counters = counters(manifest.get("counters").unwrap_or(&empty), language)?;
      let statistics = statistics(
         manifest.get("stats").unwrap_or(&empty),
         manifest.get("stats_port"),
         language,
      )?;
      let vm_flags = vm_flags(manifest.get("vm").unwrap_or(&empty))?;
      let Some(warns_unused) = manifest.get("warn_unused").map_or(Some(true), Json::as_bool) else {
         refuse!("warn_unused must be true or false");
      };
      let glitches = manifest
         .get("glitches")
         .unwrap_or(&empty)
         .as_object()
         .and_then(|glitches| {
            glitches
               .iter()
               .map(|(name, on)| Some((name.clone(), on.as_bool()?)))
               .collect()
         });
      let Some(glitches) = glitches else {
         refuse!("glitches must map each glitch id to true (on) or false (off)");
      };

      Ok(Self {
         sources,
         game,
         games,
         stack_depth,
         object_base,
         name_kinds,
         counters,
         statistics,
         vm_flags,
         warns_unused,
         glitches,
      })
   }
}

/// A whole number, where true and false count as 1 and 0.
fn counted(value: &Json) -> Option<i64> {
   value.as_bool().map(i64::from).or_else(|| value.as_integer())
}

/// Whether a text is a lower-case name.
fn is_lower_name(text: &str) -> bool {
   text.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
      && text
         .chars()
         .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Whether an object has only some keys.
fn has_only(record: &Json, allowed: &[&str]) -> bool {
   record
      .as_object()
      .is_some_and(|record| record.keys().all(|key| allowed.contains(&key.as_str())))
}

/// Whether a key holds a text, or is missing.
fn is_text_or_missing(record: &Json, key: &str) -> bool {
   record.get(key).is_none_or(|value| value.as_text().is_some())
}

fn name_kinds(value: Option<&Json>, language: &Language) -> Outcome<Vec<String>> {
   let Some(value) = value else {
      return Ok(Vec::new());
   };
   let kinds: Option<Vec<String>> = value.as_array().and_then(|kinds| {
      kinds
         .iter()
         .map(|kind| {
            kind
               .as_text()
               .filter(|kind| is_lower_name(kind))
               .map(str::to_string)
         })
         .collect()
   });
   let Some(kinds) = kinds else {
      refuse!("name_kinds must be a list of lower-case names");
   };
   let own = language.words("NameKind");
   let is_new = |(at, kind): (usize, &String)| !kinds[..at].contains(kind) && !own.contains(kind);

   if !kinds.iter().enumerate().all(is_new) {
      refuse!(
         "name_kinds: each kind once, none of the engine's ({})",
         own.join(", ")
      );
   }

   let most = language.constant("kMaxGameNameKinds");

   if kinds.len() as i64 > most {
      refuse!("name_kinds: at most {most}");
   }

   Ok(kinds)
}

fn counters(value: &Json, language: &Language) -> Outcome<IndexMap<String, CounterBox>> {
   let Some(boxes) = value.as_object() else {
      refuse!("counters must be an object of name -> {{\"var\": ..., \"label\": ...}}");
   };
   let mut found = IndexMap::new();

   for (name, entry) in boxes {
      let is_sound =
         is_lower_name(name) && is_text_or_missing(entry, "label") && has_only(entry, &["var", "label"]);
      let Some(variable) = entry.text("var").filter(|_| is_sound) else {
         refuse!(
            "counters: {} needs a lower-case name and {{\"var\": NAME}} (and an optional label)",
            repr_text(name)
         );
      };
      let counter = CounterBox {
         variable: variable.to_string(),
         label: entry.text("label").unwrap_or(name).to_string(),
      };
      found.insert(name.clone(), counter);
   }

   let most = language.constant("kMaxCounters");

   if found.len() as i64 > most {
      refuse!("counters: at most {most}");
   }

   Ok(found)
}

fn statistics(
   value: &Json,
   port: Option<&Json>,
   language: &Language,
) -> Outcome<IndexMap<String, Statistic>> {
   let Some(entries) = value.as_object() else {
      refuse!("stats must be an object of name -> {{\"var\": ...}}, {{\"max\": ...}} or {{}}");
   };

   if port.is_some_and(|port| port.as_bool().is_none()) {
      refuse!("stats_port must be true or false");
   }

   let mut found = IndexMap::new();

   for (name, entry) in entries {
      let shown = repr_text(name);

      if !is_lower_name(name) || !has_only(entry, &["var", "max"]) || !is_text_or_missing(entry, "var") {
         refuse!("stats: {shown} needs a lower-case name and {{\"var\": NAME}}, {{\"max\": N}} or {{}}");
      }

      let highest = entry.get("max").map_or(Some(MAX_STAT), Json::as_integer);
      let clashes = entry.has("max") && entry.has("var");
      let Some(highest) = highest.filter(|highest| !clashes && (1..=MAX_STAT).contains(highest)) else {
         refuse!(
            "stats: {shown}'s max must be 1 to {MAX_STAT} on a stat without a variable (a variable keeps its own \
             range)"
         );
      };
      let statistic = Statistic {
         variable: entry.text("var").map(str::to_string),
         key: 0,
         highest,
      };
      found.insert(name.clone(), statistic);
   }

   let most = language.constant("kMaxStats");

   if found.len() as i64 > most {
      refuse!("stats: at most {most}");
   }

   for (name, statistic) in &mut found {
      if statistic.variable.is_none() {
         statistic.key = asset_key(STAT_NAMESPACE, name, STAT_NAMESPACE)?;
      }
   }

   Ok(found)
}

/// The bits of a manifest's "vm" switches; a switch left out keeps the engine's own behavior.
pub fn vm_flags(value: &Json) -> Outcome<u32> {
   let known = VM_OPTIONS.map(|(name, _)| name).join(", ");
   let Some(switches) = value.as_object() else {
      refuse!("vm must be an object ({known})");
   };
   let mut bits = 0;

   for (name, value) in switches {
      let Some((_, options)) = VM_OPTIONS.iter().find(|(known, _)| known == name) else {
         refuse!("unknown vm key {} ({known})", repr_text(name));
      };
      let Some((_, bit)) = options.iter().find(|(word, _)| Some(*word) == value.as_text()) else {
         refuse!("vm {name} must be {}", options.map(|(word, _)| word).join(" or "));
      };
      bits |= bit;
   }

   Ok(bits)
}
