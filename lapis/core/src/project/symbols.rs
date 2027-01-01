//! The engine module of a linked symbol, by its mangled name's namespaces (the Itanium C++ ABI's names).

use crate::python_text::lines;

/// Where a mangled name begins, also in a section's name.
const MANGLED: &str = "_Z";

/// What comes before the entity in special names: guard variables, vtables, typeinfo, thunks.
const SPECIAL_NAMES: [&str; 7] = ["GV", "TV", "TI", "TS", "TT", "TH", "TW"];

/// The name of a namespace without one.
const ANONYMOUS: &str = "_GLOBAL__N_1";

/// Letters a nested name may begin with: const, volatile, references.
const QUALIFIERS: [char; 5] = ['r', 'V', 'K', 'R', 'O'];

/// Short for `std::`.
const STANDARD: &str = "St";

/// Ends of the names of the linker's veneers between ARM and Thumb code.
const VENEER_ENDS: [&str; 2] = ["_from_arm", "_from_thumb"];

/// The engine's outermost namespace.
const ENGINE_SCOPE: &str = "capsule";

/// Namespaces that are in a module with another name.
const NAMESPACE_MODULES: [(&str, &str); 4] = [
   ("rng", "core"),
   ("clock", "core"),
   ("rules", "battle"),
   ("video", "gfx"),
];

/// Kinds of `nm` that take no room themselves.
const KINDS_WITHOUT_ROOM: &str = "aANnUwv-";

const HEX: u32 = 16;

/// Reads the scopes of a mangled name.
struct Scopes<'a> {
   rest: &'a str,
   found: Vec<&'a str>,
}

impl<'a> Scopes<'a> {
   fn skip(&mut self, text: &str) -> bool {
      match self.rest.strip_prefix(text) {
         Some(rest) => {
            self.rest = rest;
            true
         }
         None => false,
      }
   }

   /// Reads one name with its length before it. Tells whether there was one.
   fn name(&mut self) -> bool {
      // A mark of internal linkage.
      self.skip("L");
      let digits = self.rest.chars().take_while(char::is_ascii_digit).count();

      if digits == 0 {
         return false;
      }

      let (length, rest) = self.rest.split_at(digits);
      let length = length.parse().unwrap_or(usize::MAX);
      let end = rest.char_indices().nth(length).map_or(rest.len(), |(at, _)| at);
      let (name, rest) = rest.split_at(end);
      self.rest = rest;

      if name != ANONYMOUS {
         self.found.push(name);
      }

      true
   }
}

/// The scopes of a mangled name: namespaces, classes, the entity. Nothing for a name that is not mangled.
fn scopes(name: &str) -> Vec<&str> {
   let Some(rest) = name.strip_prefix(MANGLED) else {
      return Vec::new();
   };
   let mut scopes = Scopes {
      rest,
      found: Vec::new(),
   };

   // One round takes every prefix it finds, then goes on while there was one.
   while (SPECIAL_NAMES.iter().filter(|prefix| scopes.skip(prefix)).count() > 0) | scopes.skip("Z") {}

   if scopes.skip(STANDARD) {
      scopes.found.push("std");
      scopes.name();
      return scopes.found;
   }

   if !scopes.skip("N") {
      scopes.name();
      return scopes.found;
   }

   scopes.rest = scopes.rest.trim_start_matches(QUALIFIERS);

   if scopes.skip(STANDARD) {
      scopes.found.push("std");
   }

   while !scopes.rest.is_empty() && scopes.name() {}

   scopes.found
}

/// The symbol a linker's veneer leads to, or the symbol itself.
fn target(name: &str) -> &str {
   let inner = |end: &str| {
      let inner = name.strip_prefix("__")?.strip_suffix(end)?;
      (!inner.is_empty()).then_some(inner)
   };
   VENEER_ENDS.iter().find_map(|end| inner(end)).unwrap_or(name)
}

/// The engine module of a symbol, or of a section named after one.
pub(super) fn module_of(name: &str, modules: &[String]) -> Option<String> {
   let mangled = &name[name.find(MANGLED)?..];
   let scopes = scopes(target(mangled));
   let [ENGINE_SCOPE, namespace, ..] = scopes[..] else {
      return None;
   };
   let renamed = NAMESPACE_MODULES.iter().find(|(own, _)| *own == namespace);
   let module = renamed.map_or(namespace, |(_, module)| module);
   modules.iter().find(|known| *known == module).cloned()
}

/// A number in base 16, digits only.
pub(super) fn hex(text: &str) -> Option<u64> {
   let is_hex = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_hexdigit());
   is_hex.then(|| u64::from_str_radix(text, HEX).ok())?
}

/// The symbols of a listing (`nm -S --defined-only`) that take room, with their bytes.
pub(super) fn sized_symbols(listing: &str) -> Vec<(String, u64)> {
   let symbol = |line: &str| {
      let mut words = line.split_whitespace();
      let (address, size, kind, name) = (words.next()?, words.next()?, words.next()?, words.next()?);
      hex(address)?;
      let is_line = words.next().is_none()
         && kind.chars().count() == 1
         && !line.starts_with(char::is_whitespace)
         && line.ends_with(name);
      let takes_room = !KINDS_WITHOUT_ROOM.contains(kind);
      let size = hex(size)?;
      (is_line && takes_room).then(|| (name.to_string(), size))
   };
   lines(listing).into_iter().filter_map(symbol).collect()
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_the_scopes_of_mangled_names() {
      assert_eq!(
         scopes("_ZN7capsule5audio6g_ringE"),
         ["capsule", "audio", "g_ring"]
      );
      assert_eq!(scopes("_ZGVZN7capsule3seq4tickEvE1s"), ["capsule", "seq", "tick"]);
      assert_eq!(scopes("_ZN12_GLOBAL__N_13fooEv"), ["foo"]);
      assert_eq!(scopes("_ZSt4moveIRiE"), ["std", "move"]);
      assert_eq!(scopes("_ZL5g_foo"), ["g_foo"]);
      assert!(scopes("main").is_empty());
   }

   #[test]
   fn finds_the_module_of_a_symbol() {
      let modules = ["core".to_string(), "seq".to_string()];
      let module = |name: &str| module_of(name, &modules);
      assert_eq!(module(".text._ZN7capsule3seq4tickEv").as_deref(), Some("seq"));
      assert_eq!(module("_ZNK7capsule3rng4nextEv").as_deref(), Some("core"));
      assert_eq!(
         module("___ZN7capsule3seq4tickEv_from_arm").as_deref(),
         Some("seq")
      );
      assert_eq!(module("_ZN4game4tickERN7capsule3seq5StateE"), None);
      assert_eq!(module("_ZN7capsule7unknown4tickEv"), None);
   }
}
