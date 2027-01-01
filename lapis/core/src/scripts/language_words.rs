//! The words of the script language, for colors, completion and the templates of statements. They come from the
//! compiler and the engine's table, so the editor follows both.

use std::collections::HashSet;

use indexmap::{IndexMap, IndexSet};

use super::route_words::STEPS;
use crate::compilers::script::Language;
use crate::compilers::script::language::{
   DIRECTIONS, FACE_WORDS, MESSAGE_BOX_KINDS, MESSAGE_FLAGS, OBJECT_WORDS, OVERRIDE_KINDS, PORT_WORDS, TYPES,
};

/// Words the parser takes after some statements: the word, and the statements.
const MODIFIERS: [(&str, &[&str]); 8] = [
   ("all", &["lock", "release"]),
   ("on", &["visible"]),
   ("off", &["visible"]),
   ("speed", &["fade"]),
   ("swap", &["fade"]),
   ("repeat", &["route"]),
   ("skip", &["route"]),
   ("nowait", &["route"]),
];

/// Statements to insert as an example: their first word, and the statement.
pub const STATEMENT_TEMPLATES: [(&str, &str); 24] = [
   ("lock", "lock all;"),
   ("release", "release all;"),
   ("wait_msg", "wait_msg;"),
   ("wait_state", "wait_state;"),
   ("remove", "remove 1;"),
   ("visible", "visible 1 off;"),
   ("set_template", "set_template 1 pos 3 4;"),
   ("door", "door open 1 2;"),
   ("weather", "weather set 3;"),
   ("fade", "fade to_black speed 2;"),
   ("set_metatile", "set_metatile 1 2 5 1;"),
   ("respawn", "respawn 1;"),
   ("set_warp", "set_warp dynamic town 1 2;"),
   ("sound", "sound se 9;"),
   ("wait_sound", "wait_sound se;"),
   ("mart", "mart shop_list;"),
   ("msg", "msg \"Hello\" nowait;"),
   ("msgbox", "msgbox npc \"Hello\";"),
   ("call", "call other loose;"),
   ("warp", "warp town 1 2 nowait;"),
   ("wait_moves", "wait_moves last;"),
   ("route", "route 1 walk_up nowait;"),
   ("override", "override apply SET_NAME;"),
   ("face", "face selected opposite_player;"),
];

/// Statements about the systems of the battle data: their first word, and what the engine calls their kinds.
const SYSTEM_STATEMENTS: [(&str, Option<&str>); 5] = [
   ("field_effect", Some("FieldEffectOp")),
   ("field_action", Some("FieldActionOp")),
   ("flight", Some("FlightOp")),
   ("darkness", None),
   ("escape", None),
];

/// Keywords that start no statement.
const NO_STATEMENTS: [&str; 21] = [
   "flag",
   "var",
   "const",
   "native",
   "script",
   "map_scripts",
   "of",
   "else",
   "case",
   "default",
   "not",
   "game",
   "cancel",
   "waits",
   "value",
   "yes",
   "no",
   "true",
   "false",
   "self",
   "player",
];

/// The words that start a declaration.
pub const DECLARATION_WORDS: [&str; 10] = [
   "flag",
   "var",
   "const",
   "native",
   "script",
   "map_scripts",
   "when",
   "movement",
   "mart",
   "step",
];

/// The switch of a glitch variant.
pub const GLITCH_WORD: &str = "glitch";

/// The kinds of each statement: the words after it, or after its object.
pub fn statement_kinds(language: &Language) -> IndexMap<String, IndexSet<String>> {
   let mut kinds: IndexMap<String, IndexSet<String>> = IndexMap::new();
   let mut add = |statement: &str, words: &mut dyn Iterator<Item = &str>| {
      kinds
         .entry(statement.to_string())
         .or_default()
         .extend(words.map(str::to_string));
   };
   let of = |kind| language.words(kind).iter().map(String::as_str);

   for (statement, kind) in [
      ("door", "DoorOp"),
      ("weather", "WeatherOp"),
      ("fade", "FadeOp"),
      ("set_warp", "WarpSlot"),
      ("sound", "SoundOp"),
      ("wait_sound", "SoundWait"),
      ("set_template", "TemplateOp"),
   ] {
      add(statement, &mut of(kind));
   }

   add("msgbox", &mut MESSAGE_BOX_KINDS.into_iter());
   add("msg", &mut MESSAGE_FLAGS.iter().map(|(word, _)| *word));
   add("warp", &mut of("Transition").chain(["nowait"]));
   add("override", &mut OVERRIDE_KINDS.into_iter().rev());
   add(
      "face",
      &mut DIRECTIONS
         .into_iter()
         .chain(FACE_WORDS.iter().map(|(word, _)| *word)),
   );
   add("call", &mut ["loose"].into_iter());

   for (word, statements) in MODIFIERS {
      for statement in statements {
         add(statement, &mut [word].into_iter());
      }
   }

   for (statement, kind) in SYSTEM_STATEMENTS {
      if let Some(kind) = kind {
         add(statement, &mut of(kind));
      }
   }

   kinds
}

/// The words that start a statement.
pub fn statement_words(language: &Language) -> IndexSet<String> {
   let is_type = |word: &str| TYPES.iter().any(|(name, ..)| *name == word);
   let keywords = language
      .keywords()
      .into_iter()
      .filter(|word| !NO_STATEMENTS.contains(word) && !is_type(word))
      .filter(|word| !language.lifetimes().iter().any(|lifetime| lifetime == word));
   keywords
      .chain(PORT_WORDS)
      .chain(SYSTEM_STATEMENTS.map(|(word, _)| word))
      .map(str::to_string)
      .collect()
}

/// When the scripts of a map may run.
pub fn trigger_kinds(language: &Language) -> &[String] {
   language.words("TriggerKind")
}

/// Every word the editor colors as a keyword.
pub fn keywords(language: &Language) -> HashSet<String> {
   let mut words: HashSet<String> = language.keywords().into_iter().map(str::to_string).collect();
   words.extend(statement_words(language));
   words.extend(DECLARATION_WORDS.map(str::to_string));
   words.extend(trigger_kinds(language).iter().cloned());
   words.extend(statement_kinds(language).into_values().flatten());

   for (step, arguments) in STEPS {
      words.extend([step].iter().chain(arguments).map(ToString::to_string));
   }

   words.extend(OBJECT_WORDS.map(|(word, _)| word.to_string()));
   words.extend([GLITCH_WORD.to_string()]);
   words.extend(language.lifetimes().iter().cloned());
   words
}
