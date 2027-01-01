//! The engine's own C++ headers, read for what the text editors show and check: the settings of a text window and a
//! menu with their defaults and descriptions, and the limits the engine was built with.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::SystemTime;

use crate::engine;
use crate::python_text::{BY_PREFIX, whole_number};

/// The text window's header.
pub const WINDOW_HEADER: &str = "include/capsule/text/window.h";

/// The header with the screen's and the layers' sizes.
pub const VIDEO_HEADER: &str = "include/capsule/hal/video.h";

/// The header with the text codes and the controls.
pub const ENCODE_HEADER: &str = "include/capsule/text/encode.h";

/// The menus' header.
pub const MENU_HEADER: &str = "include/capsule/ui/menu.h";

/// The header with the sine table.
pub const TRIG_HEADER: &str = "include/capsule/core/trig.h";

/// Begins a constant.
const CONSTANT_WORD: &str = "constexpr";

/// Begins a member's description.
const DESCRIPTION_MARK: &str = "///<";

/// The constants of a header, by name.
pub type Constants = HashMap<String, i64>;

/// A member of a struct as its header writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
   /// Its name.
   pub name: String,
   /// Its default as written; empty for "{}".
   pub default: String,
   /// What it is.
   pub description: String,
}

/// A header read before: what it was changed at, and its text.
type Known = HashMap<String, (Option<SystemTime>, Rc<str>)>;

thread_local! {
   static KNOWN: RefCell<Known> = RefCell::default();
}

/// The text of a file of the engine; empty when it cannot be read. Read again only when the file changes.
pub fn text(path: &str) -> Rc<str> {
   let Ok(root) = engine::root() else {
      return "".into();
   };
   let file = root.join(path);
   let changed = file.metadata().and_then(|data| data.modified()).ok();
   let key = file.to_string_lossy().into_owned();
   let known = KNOWN.with_borrow(|known| known.get(&key).cloned());

   if let Some((_, text)) = known.filter(|(time, _)| *time == changed) {
      return text;
   }

   let text: Rc<str> = std::fs::read_to_string(&file).unwrap_or_default().into();
   KNOWN.with_borrow_mut(|known| known.insert(key, (changed, text.clone())));
   text
}

fn is_word(c: char) -> bool {
   c.is_alphanumeric() || c == '_'
}

/// The part of a text its first characters of a kind make, and the rest.
fn take_while(text: &str, fits: impl Fn(char) -> bool) -> (&str, &str) {
   text.split_at(text.find(|c| !fits(c)).unwrap_or(text.len()))
}

/// Every "constexpr TYPE NAME = VALUE", as the name, the value's first word and what follows it.
fn written_constants(text: &str) -> impl Iterator<Item = (&str, &str, &str)> {
   text.match_indices(CONSTANT_WORD).filter_map(|(at, _)| {
      if text[..at].chars().next_back().is_some_and(is_word) {
         return None;
      }

      let (space, rest) = take_while(&text[at + CONSTANT_WORD.len()..], char::is_whitespace);
      let (type_name, rest) = take_while(rest, |c| is_word(c) || c == ':');
      let (gap, rest) = take_while(rest, char::is_whitespace);
      let (name, rest) = take_while(rest, is_word);

      if space.is_empty() || type_name.is_empty() || gap.is_empty() || name.is_empty() {
         return None;
      }

      let value = rest.trim_start().strip_prefix('=')?.trim_start();
      let (value, rest) = take_while(value, is_word);
      Some((name, value, rest))
   })
}

/// The names of the constants of a header, in its order.
pub fn constant_names(text: &str) -> impl Iterator<Item = &str> {
   written_constants(text).map(|(name, ..)| name)
}

/// Where a name stands in a header as a word of its own.
pub fn word_places<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = usize> + 'a {
   let places = text.match_indices(name).map(|(at, _)| at);
   places.filter(move |&at| {
      let before = text[..at].chars().next_back();
      let after = text[at + name.len()..].chars().next();
      !before.is_some_and(is_word) && !after.is_some_and(is_word)
   })
}

/// The whole numbers among the constants of some headers. A constant that is another's name has its value.
pub fn constants(paths: &[&str]) -> Constants {
   let texts: Vec<Rc<str>> = paths.iter().map(|path| text(path)).collect();
   let mut found = Constants::new();

   for text in &texts {
      for (name, value, _) in written_constants(text) {
         if let Some(number) = number(value) {
            found.insert(name.to_string(), number);
         }
      }
   }

   for text in &texts {
      for (name, value, rest) in written_constants(text) {
         let known = found
            .get(value)
            .copied()
            .filter(|_| rest.trim_start().starts_with(';'));

         if let Some(number) = known {
            found.entry(name.to_string()).or_insert(number);
         }
      }
   }

   found
}

/// A plain or a "0x" number.
pub fn number(text: &str) -> Option<i64> {
   if !text.starts_with(|c: char| c.is_ascii_digit()) {
      return None;
   }

   whole_number(text, BY_PREFIX).and_then(|number| i64::try_from(number).ok())
}

/// The described members of a struct, in their order.
pub fn members(text: &str, struct_name: &str) -> Vec<Member> {
   let head = format!("struct {struct_name}\n");
   let Some(start) = text.find(&head) else {
      return Vec::new();
   };
   let body = &text[start..];
   let body = &body[..body.find("\n};").unwrap_or(body.len())];
   body.lines().filter_map(read_member).collect()
}

/// "TYPE NAME = DEFAULT;   ///< DESCRIPTION", or with "{}" for the default.
fn read_member(line: &str) -> Option<Member> {
   let (code, description) = line.split_once(DESCRIPTION_MARK)?;
   let code = code.trim().strip_suffix(';')?.trim_end();
   let (declared, default) = match code.split_once('=') {
      Some((declared, default)) => (declared.trim_end(), default.trim()),
      None => (code.strip_suffix("{}")?, ""),
   };
   let (type_name, name) = declared.split_once(char::is_whitespace)?;
   let name = name.trim_start();

   if type_name.is_empty() || name.is_empty() || !name.chars().all(is_word) {
      return None;
   }

   Some(Member {
      name: name.to_string(),
      default: default.to_string(),
      description: description.trim().to_string(),
   })
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_constants_and_members() {
      let text = "inline constexpr int kA = 0x10;\nconstexpr Code kB = kA;\nconstexpr int kC = 5u;\nstruct S\n{\n   \
                  uint8_t x = 3;   ///< Where.\n   Key y{};  ///< What.\n   const int* z = nullptr;  ///< No.\n};";
      let found: Vec<(&str, &str)> = written_constants(text)
         .map(|(name, value, _)| (name, value))
         .collect();
      assert_eq!(found, [("kA", "0x10"), ("kB", "kA"), ("kC", "5u")]);
      assert_eq!(number("5u"), None);
      let members = members(text, "S");
      assert_eq!(members.len(), 2);
      assert_eq!(
         (members[0].name.as_str(), members[0].default.as_str()),
         ("x", "3")
      );
      assert_eq!(members[1].description, "What.");
   }
}
