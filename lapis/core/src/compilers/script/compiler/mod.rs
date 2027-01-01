//! Compiles the sources a scripts manifest lists: every problem is collected, and without errors the bank is made.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::bank::Bank;
use super::battle_data::{BattleData, load_layout_file};
use super::bestiary_names::BestiaryNames;
use super::declarations::Declarations;
use super::diagnostics::{Diagnostic, Place, ScriptError, Severity};
use super::language::Language;
use super::save_shape;
use super::settings::{HISTORY_KEY, RECORD_LAYOUT_KEY, Settings};
use super::surroundings::Surroundings;
use super::world_data::StateName;
use crate::compilers::field_placeholders::FieldPlaceholders;
use crate::compilers::text_encoder::CodePage;
use crate::error::{Outcome, StudioError};
use crate::json::Json;
use crate::refuse;

mod call_graph;
mod operands;
mod ports;
mod program;
mod records;
mod scene;
mod sources;
mod statements;
mod systems;

/// What a compile gives.
#[derive(Clone, Debug)]
pub struct CompiledScripts {
   /// The errors and warnings, in the order they were found.
   pub diagnostics: Vec<Diagnostic>,
   /// What the sources that could be read declare.
   pub declarations: Declarations,
   /// The placeholders and terms, once the manifest could be read.
   pub field: Option<FieldPlaceholders>,
   /// The override sets of the manifest's world.
   pub override_sets: Vec<String>,
   /// The bank; also made with errors, as far as the sources go. Without it the manifest could not be read.
   pub bank: Option<Bank>,
   /// The recorded save shapes.
   pub history: Vec<save_shape::Shape>,
}

impl CompiledScripts {
   /// A compile that ended before the manifest was read.
   pub fn failed(message: impl Into<String>) -> Self {
      Self {
         diagnostics: vec![problem(ScriptError::of_manifest(message))],
         declarations: Declarations::default(),
         field: None,
         override_sets: Vec::new(),
         bank: None,
         history: Vec::new(),
      }
   }

   /// The errors.
   pub fn errors(&self) -> impl Iterator<Item = &Diagnostic> {
      self
         .diagnostics
         .iter()
         .filter(|found| found.severity == Severity::Error)
   }
}

/// Compiles a manifest whose paths start in a folder. The texts stand in for the files of the same names.
pub fn compile(
   manifest: &Json,
   folder: &Path,
   texts: &HashMap<String, String>,
   surroundings: &Surroundings,
   page: Rc<CodePage>,
) -> Outcome<CompiledScripts> {
   let language = Language::current()?;
   let mut diagnostics: Vec<Diagnostic> = Vec::new();
   let noted = surroundings.errors.iter().cloned().map(ScriptError::of_manifest);
   diagnostics.extend(noted.map(problem));
   let override_sets = surroundings
      .world
      .as_ref()
      .map_or(Vec::new(), |world| world.override_sets.clone());

   match Inputs::read(manifest, folder, surroundings, page, &language) {
      Err(e) => {
         diagnostics.push(problem(ScriptError::of_manifest(e.message())));
         Ok(CompiledScripts {
            diagnostics,
            declarations: Declarations::default(),
            field: None,
            override_sets,
            bank: None,
            history: Vec::new(),
         })
      }
      Ok(inputs) => {
         let mut compiler = Compiler {
            language: &language,
            around: surroundings,
            inputs: &inputs,
            diagnostics,
            declarations: Declarations::default(),
            folded: HashMap::new(),
            flag_ids: HashMap::new(),
            used: surroundings.world_uses.clone(),
            texts: TextPool::default(),
            jumps: HashMap::new(),
            uses_self: false,
         };
         let bank = compiler.run(folder, texts)?;
         Ok(CompiledScripts {
            diagnostics: compiler.diagnostics,
            declarations: compiler.declarations,
            field: Some(inputs.field),
            override_sets,
            bank: Some(bank),
            history: inputs.history,
         })
      }
   }
}

fn problem(error: ScriptError) -> Diagnostic {
   Diagnostic {
      severity: Severity::Error,
      message: error.message,
      place: error.place,
   }
}

/// What the manifest says and names.
struct Inputs {
   settings: Settings,
   battle: Option<BattleData>,
   /// Whether the game's record layout is known: its battle's, or one the manifest names.
   has_layout: bool,
   bestiary: Option<BestiaryNames>,
   field: FieldPlaceholders,
   history: Vec<save_shape::Shape>,
   /// The battle manifest as the manifest names it.
   battle_name: String,
   /// Where the declarations of field actions and flight points come from.
   action_file: String,
}

/// A path of the manifest, without a slash at its end.
fn joined(folder: &Path, name: &str) -> PathBuf {
   folder.join(name).components().collect()
}

impl Inputs {
   fn read(
      manifest: &Json,
      folder: &Path,
      surroundings: &Surroundings,
      page: Rc<CodePage>,
      language: &Language,
   ) -> Outcome<Self> {
      let settings = Settings::read(manifest, language)?;
      let battle_name = match manifest.given("battle") {
         None => None,
         Some(Json::Text(name)) => Some(name.clone()),
         Some(_) => refuse!("battle must name the game's battle manifest"),
      };
      let battle = match &battle_name {
         Some(_) if manifest.given(RECORD_LAYOUT_KEY).is_some() => {
            refuse!("a record layout is for a game without battle data: this manifest names \"battle\"")
         }
         Some(name) => Some(BattleData::load(&joined(folder, name))?),
         None => None,
      };
      let own_bestiary = match manifest.given("bestiary") {
         None => None,
         Some(Json::Text(name)) if name.is_empty() => None,
         Some(Json::Text(name)) => Some(joined(folder, name)),
         Some(_) => refuse!("bestiary must name the game's bestiary manifest"),
      };
      let bestiary = match surroundings.bestiary.as_ref().or(own_bestiary.as_ref()) {
         Some(path) => Some(
            BestiaryNames::load(path).map_err(|e| StudioError::new(format!("bestiary: {}", e.message())))?,
         ),
         None => None,
      };
      let roles = match (&battle, manifest.given(RECORD_LAYOUT_KEY)) {
         (Some(battle), _) => Some(battle.roles.clone()),
         (None, None) => None,
         (None, Some(Json::Text(name))) => Some(load_layout_file(&joined(folder, name))?),
         (None, Some(_)) => refuse!("record_layout must name the game's record layout file"),
      };
      let has_layout = roles.is_some();
      let field = FieldPlaceholders::new(manifest, page, roles)?;
      let history = match manifest.given(HISTORY_KEY) {
         None => joined(folder, save_shape::DEFAULT_HISTORY),
         Some(Json::Text(name)) => joined(folder, name),
         Some(_) => refuse!("{HISTORY_KEY} must name the save history file"),
      };
      let named = battle_name.as_deref().filter(|name| !name.is_empty());
      let named = named.or(manifest.text("world")).unwrap_or("None");

      Ok(Self {
         settings,
         battle,
         has_layout,
         bestiary,
         field,
         history: save_shape::load_history(&history)?,
         action_file: format!("{named}: field_actions / flight_points"),
         battle_name: battle_name.unwrap_or("None".to_string()),
      })
   }

   /// The part of the battle manifest a declaration or a problem comes from.
   fn battle_file(&self, part: &str) -> String {
      format!("{}: {part}", self.battle_name)
   }
}

/// The inline texts of a bank; each stands there once.
#[derive(Default)]
struct TextPool {
   codes: Vec<u8>,
   places: HashMap<Vec<u8>, usize>,
}

impl TextPool {
   /// Adds a text and gives its place.
   fn add(&mut self, codes: Vec<u8>) -> usize {
      if let Some(&at) = self.places.get(&codes) {
         return at;
      }

      let at = self.codes.len();
      self.codes.extend_from_slice(&codes);
      self.places.insert(codes, at);
      at
   }
}

/// What is known of the script being compiled.
#[derive(Default)]
struct Script {
   /// The scripts it calls.
   calls: HashSet<String>,
   /// The scripts it goes on in, so its frame is free: they add no depth.
   follows: HashSet<String>,
   /// Whether it waits.
   waits: bool,
}

struct Compiler<'a> {
   language: &'a Language,
   around: &'a Surroundings,
   inputs: &'a Inputs,
   diagnostics: Vec<Diagnostic>,
   declarations: Declarations,
   /// The names in capitals, each with the name and its place: the generated header names them so.
   folded: HashMap<String, (String, Place)>,
   flag_ids: HashMap<String, i64>,
   /// The flags and variables something uses.
   used: HashSet<StateName>,
   texts: TextPool,
   /// The scripts each script goes on in.
   jumps: HashMap<String, HashSet<String>>,
   /// Whether the script being compiled uses self switches.
   uses_self: bool,
}

impl Compiler<'_> {
   fn error(&mut self, place: &Place, message: impl Into<String>) {
      self.diagnostics.push(problem(ScriptError::at(place, message)));
   }

   /// An error of the manifest.
   fn manifest_error(&mut self, message: impl Into<String>) {
      self.error(&Place::default(), message);
   }

   fn warn(&mut self, place: &Place, message: impl Into<String>) {
      self.diagnostics.push(Diagnostic {
         severity: Severity::Warning,
         message: message.into(),
         place: place.clone(),
      });
   }

   fn constant(&self, name: &str) -> i64 {
      self.language.constant(name)
   }

   fn uses_flag(&mut self, name: impl Into<String>) {
      self.used.insert((true, name.into()));
   }

   fn uses_variable(&mut self, name: impl Into<String>) {
      self.used.insert((false, name.into()));
   }
}

/// The first of a list's known names, for messages; another text when there are none.
fn names_or(names: &[impl AsRef<str>], none: &str) -> String {
   if names.is_empty() {
      return none.to_string();
   }

   names.iter().map(AsRef::as_ref).collect::<Vec<_>>().join(", ")
}
