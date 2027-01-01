//! The field script VM's table: opcodes, the words its statements take and the operand constants, read from the
//! engine's src/script/script_vm.json so the editors follow the engine. Words only the compiler spells stand beside
//! it.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::engine;
use crate::error::Outcome;
use crate::json::{self, Json};
use crate::python_text::{BY_PREFIX, whole_number};
use crate::refuse;

/// The table, relative to the engine.
pub const VM_MANIFEST: &str = "src/script/script_vm.json";

/// Variable types: the word, the bytes, the lowest and the highest value.
pub const TYPES: [(&str, i64, i64, i64); 3] = [
   ("u8", 1, 0, 0xFF),
   ("u16", 2, 0, 0xFFFF),
   ("u32", 4, 0, 0x7FFF_FFFF),
];

/// The lifetime a declaration has when it names none.
pub const DEFAULT_LIFETIME: &str = "permanent";

/// The lifetime kept in RAM only; every lifetime before it is saved.
pub const SESSION_LIFETIME: &str = "session";

/// Trigger kinds whose entries have a condition.
pub const CONDITION_KINDS: [&str; 2] = ["on_frame", "on_warp_into"];

/// The trigger kind whose script may wait; the others run to their end at once.
pub const FRAME_TRIGGER: &str = "on_frame";

/// Directions in the engine's order.
pub const DIRECTIONS: [&str; 4] = ["down", "up", "left", "right"];

/// Text box positions in order.
pub const MESSAGE_POSITIONS: [&str; 3] = ["bottom", "middle", "top"];

/// Self switch letters.
pub const SELF_LETTERS: [&str; 4] = ["A", "B", "C", "D"];

/// Object words besides `self` and `player`, with their constants (no keywords: scripts may still name things so).
pub const OBJECT_WORDS: [(&str, &str); 4] = [
   ("camera", "kObjectCamera"),
   ("last", "kObjectLast"),
   ("selected", "kObjectSelected"),
   ("encounter", "kObjectEncounter"),
];

/// What an object may face besides the directions, with the constants.
pub const FACE_WORDS: [(&str, &str); 4] = [
   ("player", "kFacePlayer"),
   ("self", "kFaceSelf"),
   ("opposite_player", "kFaceOppositePlayer"),
   ("encounter", "kFaceEncounter"),
];

/// `msg` modifiers with their flags' constants.
pub const MESSAGE_FLAGS: [(&str, &str); 3] = [
   ("nowait", "kMessageNoWait"),
   ("instant", "kMessageInstant"),
   ("autoscroll", "kMessageAutoScroll"),
];

/// `msgbox` kinds; the compiler writes them out as several opcodes.
pub const MESSAGE_BOX_KINDS: [&str; 4] = ["npc", "sign", "yesno", "autoclose"];

/// The override statement's kinds, in the order of their byte.
pub const OVERRIDE_KINDS: [&str; 2] = ["clear", "apply"];

/// The manifest's "vm" switches: the switch, its values (the engine's own behavior first) and their bits.
pub const VM_OPTIONS: [(&str, [(&str, u32); 2]); 3] = [
   ("resume", [("same_frame", 0), ("next_frame", 1)]),
   ("random", [("scaled", 0), ("modulo", 2)]),
   ("vars", [("saturate", 0), ("wrap", 4)]),
];

/// Statement words that are no keywords: a word starts such a statement only where the next token fits.
pub const PORT_WORDS: [&str; 25] = [
   "lock",
   "release",
   "wait_msg",
   "remove",
   "visible",
   "set_template",
   "door",
   "weather",
   "fade",
   "set_metatile",
   "respawn",
   "set_warp",
   "sound",
   "wait_sound",
   "mart",
   "wait_state",
   "override",
   "prop",
   "order",
   "menu",
   "name",
   "counter",
   "stat",
   "set_metatiles",
   "flicker_metatile",
];

/// The operands naming a level of the worlds tree.
pub const LEVEL_WORDS: [&str; 3] = ["world", "region", "subregion"];

/// The contact kinds about a call method; the others name a contact list.
pub const CONTACT_METHOD_KINDS: [&str; 7] = ["status", "odds", "fee", "call", "ringing", "answer", "ignore"];

/// The nursery kinds that wait (the party menu, the nickname prompt).
pub const NURSERY_WAITING: [&str; 2] = ["pick", "name"];

/// The word before the nursery a statement names.
pub const NURSERY_IN_WORD: &str = "in";

/// The words that cannot name anything, besides the lifetimes and the types.
const KEYWORDS: [&str; 64] = [
   "flag",
   "var",
   "const",
   "native",
   "script",
   "map_scripts",
   "when",
   "game",
   "not",
   "goto",
   "call",
   "of",
   "return",
   "end",
   "if",
   "else",
   "while",
   "switch",
   "case",
   "default",
   "set",
   "clear",
   "random",
   "msg",
   "msgbox",
   "wait_button",
   "close_msg",
   "yesno",
   "choice",
   "cancel",
   "delay",
   "yes",
   "no",
   "true",
   "false",
   "waits",
   "value",
   "move",
   "face",
   "hide",
   "show",
   "self",
   "player",
   "route",
   "wait_moves",
   "input_number",
   "wait_key",
   "msg_pos",
   "warp",
   "place",
   "scroll",
   "tint",
   "flash",
   "shake",
   "timer",
   "encounters",
   "pos_x",
   "pos_y",
   "facing",
   "map_index",
   "steps",
   "vehicle",
   "role_get",
   "role_set",
];

thread_local! {
   /// The table read last, with the engine it came from.
   static CURRENT: RefCell<Option<(PathBuf, Rc<Language>)>> = const { RefCell::new(None) };
}

/// A word of a list, with its place there (the value the bytecode holds).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
   /// Its place in the list.
   pub index: u8,
   /// The word.
   pub text: String,
}

/// The language's words and the VM's numbers.
#[derive(Debug)]
pub struct Language {
   opcodes: HashMap<String, u8>,
   op_names: Vec<String>,
   enums: HashMap<String, Vec<Json>>,
   words: HashMap<String, Vec<String>>,
   constants: HashMap<String, i64>,
   keywords: HashSet<String>,
}

impl Language {
   /// The language of the engine in use.
   pub fn current() -> Outcome<Rc<Self>> {
      let root = engine::root()?;

      if let Some((from, language)) = CURRENT.with_borrow(Clone::clone)
         && from == root
      {
         return Ok(language);
      }

      let language = Rc::new(Self::read(&root.join(VM_MANIFEST))?);
      CURRENT.replace(Some((root, language.clone())));
      Ok(language)
   }

   fn read(path: &Path) -> Outcome<Self> {
      let raw = json::load(path)?;
      let mut ops: Vec<(i64, &str)> = Vec::new();

      for op in raw.entries("ops") {
         match (op.integer("id"), op.text("name")) {
            (Some(id), Some(name)) => ops.push((id, name)),
            _ => refuse!("{}: an opcode needs an id and a name", path.display()),
         }
      }

      ops.sort_unstable();

      if ops.iter().enumerate().any(|(at, (id, _))| at as i64 != *id) {
         refuse!("the script VM's opcodes must be numbered 0 to n - 1 without gaps");
      }

      let op_names: Vec<String> = ops.iter().map(|(_, name)| name.to_string()).collect();
      let enums: HashMap<String, Vec<Json>> = raw
         .entries("enums")
         .iter()
         .filter_map(|entry| Some((entry.text("name")?.to_string(), entry.list("values")?.clone())))
         .collect();
      let words: HashMap<String, Vec<String>> = enums
         .iter()
         .map(|(name, values)| (name.clone(), values.iter().map(word_of).collect()))
         .collect();
      let constants = raw
         .entries("constants")
         .iter()
         .flat_map(|group| group.entries("items"))
         .filter_map(|item| {
            Some((
               item.text("name")?.to_string(),
               i64::try_from(whole_number(item.text("value")?, BY_PREFIX)?).ok()?,
            ))
         })
         .collect();
      let mut keywords: HashSet<String> = KEYWORDS.iter().map(ToString::to_string).collect();
      keywords.extend(TYPES.iter().map(|(name, ..)| name.to_string()));
      keywords.extend(words.get("Lifetime").into_iter().flatten().cloned());

      Ok(Self {
         opcodes: op_names
            .iter()
            .enumerate()
            .map(|(id, name)| (name.clone(), id as u8))
            .collect(),
         op_names,
         enums,
         words,
         constants,
         keywords,
      })
   }

   /// An opcode's number.
   pub fn opcode(&self, name: &str) -> u8 {
      let found = self.opcodes.get(name).copied();
      debug_assert!(found.is_some(), "the VM has no opcode {name}");
      found.unwrap_or_default()
   }

   /// The name of an opcode.
   pub fn op_name(&self, opcode: u8) -> &str {
      self.op_names.get(usize::from(opcode)).map_or("", String::as_str)
   }

   /// The words of a kind enum, in the order of their values.
   pub fn words(&self, kind: &str) -> &[String] {
      self.words.get(kind).map_or(&[], Vec::as_slice)
   }

   /// The place of a word in a kind enum.
   pub fn index(&self, kind: &str, word: &str) -> Option<u8> {
      let at = self.words(kind).iter().position(|known| known == word)?;
      u8::try_from(at).ok()
   }

   /// An operand constant.
   pub fn constant(&self, name: &str) -> i64 {
      let found = self.constants.get(name).copied();
      debug_assert!(found.is_some(), "the VM has no constant {name}");
      found.unwrap_or_default()
   }

   /// Whether a query takes an object; nothing for a word that is no query.
   pub fn query_takes_object(&self, word: &str) -> Option<bool> {
      let query = self.value_of("Query", word)?;
      Some(query.get("object").and_then(Json::as_bool) == Some(true))
   }

   /// The operands a sound statement of a kind takes.
   pub fn sound_operands(&self, word: &str) -> usize {
      self
         .value_of("SoundOp", word)
         .and_then(|value| value.integer("operands"))
         .and_then(|count| usize::try_from(count).ok())
         .unwrap_or(0)
   }

   fn value_of(&self, kind: &str, word: &str) -> Option<&Json> {
      self
         .enums
         .get(kind)?
         .iter()
         .find(|value| value.text("word") == Some(word))
   }

   /// Whether a word cannot name anything.
   pub fn is_keyword(&self, word: &str) -> bool {
      self.keywords.contains(word)
   }

   /// The words that cannot name anything, sorted.
   pub fn keywords(&self) -> Vec<&str> {
      let mut sorted: Vec<&str> = self.keywords.iter().map(String::as_str).collect();
      sorted.sort_unstable();
      sorted
   }

   /// The lifetimes a flag or variable may have, the default first.
   pub fn lifetimes(&self) -> &[String] {
      self.words("Lifetime")
   }
}

fn word_of(value: &Json) -> String {
   value.text("word").unwrap_or_default().to_string()
}

/// The place of a word in a fixed list.
pub fn index_in(words: &[&str], word: &str) -> Option<usize> {
   words.iter().position(|known| *known == word)
}
