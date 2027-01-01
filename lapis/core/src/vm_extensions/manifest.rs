//! Reads extension manifests and checks them against each other.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use indexmap::IndexMap;

use super::steps::{ANIMATION_PLAYER, ANY_LENGTH, OperandType, check_reference, check_steps, operand_type};
use crate::error::Outcome;
use crate::json::{self, Json, plain, repr, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// The schema of a manifest.
const SCHEMA: &str = "capsule.vm-ext/1";

/// The virtual machines a manifest can extend.
const MACHINES: [&str; 6] = ["script", "battle", "anim", "effect", "seq", "screen-task"];

/// The machine that runs field scripts.
const SCRIPT_MACHINE: &str = "script";

/// The table of a machine with a single one.
pub const MAIN_TABLE: &str = "main";

/// The script machine's table of a game's natives.
const NATIVE_TABLE: &str = "native";

/// The largest number of a command.
const MAX_COMMAND: i64 = 0xFF;

/// The largest number of a script native.
const MAX_NATIVE: i64 = 0xFFFF;

/// The animation player's first command that is a game's own.
const FIRST_GAME_COMMAND: i64 = 0x40;

/// What a command is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandKind {
   /// The machine's own.
   Generic,
   /// A fixed sequence of the engine's steps.
   Alias,
   /// A C++ function of the game.
   Native,
}

impl CommandKind {
   /// Every kind.
   pub const ALL: [Self; 3] = [Self::Generic, Self::Alias, Self::Native];

   /// Its word in a manifest.
   pub fn word(self) -> &'static str {
      match self {
         Self::Generic => "generic",
         Self::Alias => "alias",
         Self::Native => "native",
      }
   }
}

/// An operand of a command.
pub struct Operand {
   /// Its name.
   pub name: String,
   /// The word of its type.
   pub type_name: String,
   /// Its type.
   pub kind: &'static OperandType,
   /// Whether it always stands at the same place: not after a list of any length.
   pub has_place: bool,
}

/// A command of a manifest.
pub struct Command {
   /// Its number.
   pub id: i64,
   /// Its name.
   pub name: String,
   /// What it is.
   pub kind: CommandKind,
   /// Its operands.
   pub operands: Vec<Operand>,
   /// Bytes it takes; nothing when that varies.
   pub size: Option<i64>,
   /// A native's C++ function; empty for the others.
   pub symbol: String,
   /// Why a native is one.
   pub reason: String,
   /// An alias's steps, or those that could replace a native.
   pub steps: Vec<Json>,
   /// Whether it may wait.
   pub waits: bool,
   /// Who owns it.
   pub owner: String,
   /// Its tier.
   pub tier: i64,
   /// The glitches it takes part in.
   pub glitches: Vec<String>,
   /// How far the check of a native's steps against it is: "pending", "proven", or empty without any.
   pub parity: String,
   /// Whether the game runs a script native.
   pub is_implemented: bool,
   /// A script native's milestone.
   pub milestone: String,
   /// The uses the manifest itself counts.
   pub counted_uses: Option<i64>,
   is_override: bool,
}

/// A manifest.
pub struct Manifest {
   /// Its file.
   pub path: PathBuf,
   /// The virtual machine it extends.
   pub machine: String,
   /// Its name.
   pub name: String,
   /// The machine's command table it extends, as "battle" or "battle:ai".
   pub key: String,
   /// The first and the last command number it may use.
   space: (i64, i64),
   /// Its commands by number, in its order.
   pub commands: IndexMap<i64, Command>,
   /// C++ functions of the natives below other commands.
   pub inner_symbols: HashSet<String>,
   /// Names of its references.
   pub references: HashSet<String>,
   /// Where and how its natives are written.
   pub dispatch: Json,
}

/// The name of a machine's command table.
pub fn table_key(machine: &str, table: &str) -> String {
   if table == MAIN_TABLE {
      machine.to_string()
   } else {
      format!("{machine}:{table}")
   }
}

fn is_function_name(text: &str) -> bool {
   let mut letters = text.chars();
   letters
      .next()
      .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
      && letters.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':')
}

fn number_or(value: Option<&Json>, missing: i64, at: &str) -> Outcome<i64> {
   match value {
      None => Ok(missing),
      Some(value) => match value.as_integer().or(value.as_bool().map(i64::from)) {
         Some(number) => Ok(number),
         None => refuse!("{at}: {} is not a whole number", repr(value)),
      },
   }
}

fn flag_or(value: Option<&Json>, missing: bool) -> bool {
   value.map_or(missing, Json::is_true)
}

/// Refuses entries that are neither missing nor of the kind they have to be.
fn check_kinds(entry: &Json, objects: &[&str], lists: &[&str], at: &str) -> Outcome<()> {
   for key in objects {
      if entry.get(key).is_some_and(|value| value.as_object().is_none()) {
         refuse!("{at}: {key} must be an object");
      }
   }

   for key in lists {
      if entry.get(key).is_some_and(|value| value.as_array().is_none()) {
         refuse!("{at}: {key} must be a list");
      }
   }

   Ok(())
}

impl Manifest {
   /// Reads and checks a manifest.
   pub fn load(path: &Path) -> Outcome<Self> {
      let data = json::load(path)?;
      let mut manifest = Self::header(path, &data)?;
      let file = manifest.file_name();

      for entry in data.entries("ops") {
         manifest.add(entry, &data, &file)?;
      }

      for command in manifest.commands.values() {
         check_steps(command, &manifest)?;
      }

      Ok(manifest)
   }

   fn header(path: &Path, data: &Json) -> Outcome<Self> {
      let file = path
         .file_name()
         .unwrap_or_default()
         .to_string_lossy()
         .into_owned();

      if data.text("schema") != Some(SCHEMA) {
         refuse!("{file}: schema must be {SCHEMA}");
      }

      let Some(machine) = data.text("vm").filter(|machine| MACHINES.contains(machine)) else {
         refuse!("{file}: vm must be one of {}", MACHINES.join(", "));
      };
      check_kinds(data, &["space", "refs", "dispatch"], &["ops"], &file)?;
      let table = data.get("table").map_or(MAIN_TABLE.to_string(), plain);
      let key = table_key(machine, &table);
      let most = most_commands(&key);
      let space = data.get("space");
      let edge = |key: &str| space.and_then(|space| space.get(key));
      let (first, last) = (
         number_or(edge("first"), 0, &file)?,
         number_or(edge("last"), most, &file)?,
      );

      if !(0 <= first && first <= last && last <= most) {
         refuse!("{file}: opcode space {first}-{last} out of range");
      }

      let mut references = HashSet::new();

      for (name, value) in data.get("refs").and_then(Json::as_object).into_iter().flatten() {
         if value.as_object().is_some() {
            check_reference(value)?;
         } else {
            number_or(Some(value), 0, &file)?;
         }

         references.insert(name.clone());
      }

      let stem = path
         .file_stem()
         .unwrap_or_default()
         .to_string_lossy()
         .into_owned();
      Ok(Self {
         path: path.to_path_buf(),
         machine: machine.to_string(),
         name: data.get("name").map_or(stem, plain),
         key,
         space: (first, last),
         commands: IndexMap::new(),
         inner_symbols: HashSet::new(),
         references,
         dispatch: data.get("dispatch").cloned().unwrap_or(Json::Null),
      })
   }

   /// Its file's name, for messages.
   pub fn file_name(&self) -> String {
      self
         .path
         .file_name()
         .unwrap_or_default()
         .to_string_lossy()
         .into_owned()
   }

   /// Whether it lists a game's script natives: they are parts of the game's packages, not functions of their own.
   pub fn is_script_natives(&self) -> bool {
      self.key == table_key(SCRIPT_MACHINE, NATIVE_TABLE)
   }

   fn add(&mut self, entry: &Json, data: &Json, file: &str) -> Outcome<()> {
      let command = self.command(entry, data, file)?;
      let at = format!("{file}: op {} ({:#04x})", command.name, command.id);
      let is_known = self.commands.values().any(|known| known.name == command.name);

      if is_known || self.commands.contains_key(&command.id) {
         refuse!("{at} is a duplicate id or name");
      }

      let is_generic = self.machine == ANIMATION_PLAYER && command.id < FIRST_GAME_COMMAND;

      if is_generic && !command.is_override {
         refuse!("{at} is a generic opcode: mark it override");
      }

      let (first, last) = self.space;

      if !(first..=last).contains(&command.id) && !is_generic {
         refuse!("{at} lies outside the space {first:#04x}-{last:#04x}");
      }

      if let Some(inner) = entry.given("sub_ops") {
         self.add_inner(&command, inner, data, file)?;
      }

      self.commands.insert(command.id, command);
      Ok(())
   }

   /// Commands that a selector operand of another chooses between.
   fn add_inner(&mut self, command: &Command, inner: &Json, data: &Json, file: &str) -> Outcome<()> {
      let selector = inner.get("selector").unwrap_or(&Json::Null);
      let is_operand = |name: &str| command.operands.iter().any(|operand| operand.name == name);

      if !selector.as_text().is_some_and(is_operand) {
         refuse!(
            "{file}: op {}: sub_ops selector {} is not one of its operands",
            command.name,
            repr(selector)
         );
      }

      let mut numbers = HashSet::new();

      for entry in inner.entries("ops") {
         let at = format!("{file}: {}", command.name);
         let child = self.command(entry, data, &at)?;

         if !numbers.insert(child.id) {
            refuse!("{at}: sub-op id {} twice", child.id);
         }

         if child.kind == CommandKind::Native {
            self.inner_symbols.insert(child.symbol);
         }
      }

      Ok(())
   }

   fn command(&self, entry: &Json, data: &Json, file: &str) -> Outcome<Command> {
      let most = most_commands(&self.key);
      let name = entry.text("name").filter(|name| !name.is_empty());
      let id = entry.integer("id").filter(|id| (0..=most).contains(id));
      let (Some(name), Some(id)) = (name, id) else {
         refuse!("{file}: an op needs a name and an id 0-{most} ({})", repr(entry));
      };
      let at = format!("{file}: op {name} ({id:#04x})");
      let word = entry.text("kind").unwrap_or_default();
      let Some(kind) = CommandKind::ALL.into_iter().find(|kind| kind.word() == word) else {
         refuse!("{at}: kind must be one of generic, alias, native");
      };
      check_kinds(entry, &[], &["operands", "glitch", "expands"], &at)?;
      let (operands, size) = operands_of(entry.entries("operands"), &at)?;
      let own = |key: &str| entry.get(key).or_else(|| data.get(key));
      let mut command = Command {
         id,
         name: name.to_string(),
         kind,
         operands,
         size,
         symbol: String::new(),
         reason: String::new(),
         steps: Vec::new(),
         waits: flag_or(entry.get("waits"), false),
         owner: own("owner").map(plain).unwrap_or_default(),
         tier: number_or(own("tier"), 0, &at)?,
         glitches: entry.entries("glitch").iter().map(plain).collect(),
         parity: String::new(),
         is_implemented: true,
         milestone: entry
            .get("milestone")
            .filter(|milestone| milestone.is_true())
            .map(plain)
            .unwrap_or_default(),
         counted_uses: entry.integer("uses"),
         is_override: flag_or(entry.get("override"), false),
      };

      match kind {
         CommandKind::Generic if self.machine != SCRIPT_MACHINE => {
            refuse!("{at}: only the {SCRIPT_MACHINE} VM's manifests declare generic ops");
         }
         CommandKind::Generic => {}
         CommandKind::Native => self.complete_native(&mut command, entry, &at)?,
         CommandKind::Alias => {
            command.steps = entry.entries("expands").to_vec();

            if command.steps.is_empty() {
               refuse!("{at}: an alias needs its steps (expands)");
            }

            if command.size.is_none() {
               refuse!("{at}: an alias needs a fixed operand layout (no args list)");
            }
         }
      }

      Ok(command)
   }

   fn complete_native(&self, command: &mut Command, entry: &Json, at: &str) -> Outcome<()> {
      // A script native is known by its name in the game's sources, unless the manifest says otherwise.
      let own_name = self.is_script_natives().then_some(command.name.as_str());
      let symbol = match entry.get("symbol") {
         Some(symbol) => symbol.as_text(),
         None => own_name,
      };
      let Some(symbol) = symbol.filter(|symbol| is_function_name(symbol)) else {
         refuse!("{at}: a native needs its C++ symbol");
      };
      let symbol = symbol.to_string();
      let reason = entry.get("reason").map(plain).unwrap_or_default();
      command.symbol = symbol;
      command.reason = stripped(&reason).to_string();
      command.is_implemented = flag_or(entry.get("implemented"), true);

      if command.reason.is_empty() {
         refuse!("{at}: a native needs a reason (why no generic op or alias works)");
      }

      if let Some(candidate) = entry.given("candidate") {
         check_kinds(candidate, &[], &["expands"], at)?;
         command.steps = candidate.entries("expands").to_vec();
         command.parity = candidate.get("parity").map_or("pending".to_string(), plain);

         if !["pending", "proven"].contains(&command.parity.as_str()) {
            refuse!("{at}: candidate parity must be one of pending, proven");
         }
      }

      Ok(())
   }
}

/// The largest number of a command in a table.
fn most_commands(key: &str) -> i64 {
   if key == table_key(SCRIPT_MACHINE, NATIVE_TABLE) {
      MAX_NATIVE
   } else {
      MAX_COMMAND
   }
}

/// A command's operands, and the bytes it takes with them.
fn operands_of(given: &[Json], at: &str) -> Outcome<(Vec<Operand>, Option<i64>)> {
   let mut operands: Vec<Operand> = Vec::new();
   let mut size = Some(1);

   for (index, entry) in given.iter().enumerate() {
      let numbered = || format!("op{}", index + 1);
      let (name, kind) = match entry {
         Json::Text(_) => (numbered(), Some(entry)),
         _ => (entry.get("name").map_or_else(numbered, plain), entry.get("type")),
      };
      let word = kind.and_then(Json::as_text).unwrap_or_default();
      let Some(kind_found) = operand_type(word) else {
         let shown = repr(kind.unwrap_or(&Json::Null));
         refuse!("{at}: operand {} has an unknown type {shown}", repr_text(&name));
      };

      if operands.iter().any(|operand| operand.name == name) {
         refuse!("{at}: two operands are named {}", repr_text(&name));
      }

      operands.push(Operand {
         name,
         type_name: word.to_string(),
         kind: kind_found,
         has_place: size.is_some(),
      });
      size = size
         .filter(|_| word != ANY_LENGTH)
         .map(|size| size + kind_found.bytes);
   }

   Ok((operands, size))
}

/// The animation player's commands that manifests declare, in the order of their numbers: number, name and the
/// letters of their operands.
pub fn animation_commands(paths: &[PathBuf]) -> Outcome<Vec<(i64, String, String)>> {
   let manifests = load_all(paths)?;
   let commands: BTreeMap<i64, &Command> = manifests
      .iter()
      .filter(|manifest| manifest.key == ANIMATION_PLAYER)
      .flat_map(|manifest| &manifest.commands)
      .filter(|(number, _)| **number >= FIRST_GAME_COMMAND)
      .map(|(number, command)| (*number, command))
      .collect();
   let named = commands.into_iter().map(|(number, command)| {
      let letters = command.operands.iter().map(|operand| operand.kind.letter);
      (number, command.name.clone(), letters.collect())
   });
   Ok(named.collect())
}

/// Reads manifests, which may not claim the same commands of a table.
pub fn load_all(paths: &[PathBuf]) -> Outcome<Vec<Manifest>> {
   let manifests = paths
      .iter()
      .map(|path| Manifest::load(path))
      .collect::<Outcome<Vec<_>>>()?;

   for (at, one) in manifests.iter().enumerate() {
      for other in manifests[at + 1..].iter().filter(|other| other.key == one.key) {
         let files = format!("{} and {}", one.file_name(), other.file_name());
         let machine = &one.machine;
         let first = one.space.0.max(other.space.0);
         let last = one.space.1.min(other.space.1);

         if first <= last {
            refuse!("{files} both claim {machine} opcodes {first:#04x}-{last:#04x}");
         }

         let shared = one.commands.keys().filter(|id| other.commands.contains_key(*id));

         if let Some(id) = shared.min() {
            refuse!("{files} both declare {machine} opcode {id:#04x}");
         }
      }
   }

   Ok(manifests)
}
