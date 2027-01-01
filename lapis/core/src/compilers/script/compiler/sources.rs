//! Reads the sources and collects what they declare.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use super::Compiler;
use crate::compilers::script::declarations::{Declared, Table, Variable};
use crate::compilers::script::diagnostics::{Diagnostic, Place, Severity};
use crate::compilers::script::language::TYPES;
use crate::compilers::script::parser::{ParsedSource, parse_source};
use crate::compilers::script::tree::{Declaration, DeclarationKind, Variant};
use crate::compilers::text_encoder::system_reason;
use crate::json::{repr, repr_text};
use crate::python_text;

/// Most goods of a mart.
const MAX_GOODS: usize = 0xFFFF;

/// Most route steps a game declares.
const MAX_STEPS: usize = 256;

/// The values of a constant.
const CONSTANTS: std::ops::RangeInclusive<i64> = i32::MIN as i64..=i32::MAX as i64;

fn add<T>(table: &mut Table<T>, name: String, place: Place, value: T) {
   table.insert(name, Rc::new(Declared { place, value }));
}

impl Compiler<'_> {
   /// Parses every source; what is wrong with one ends only that one.
   pub(super) fn parse_all(&mut self, folder: &Path, texts: &HashMap<String, String>) -> Vec<ParsedSource> {
      let mut parsed = Vec::new();

      for name in &self.inputs.settings.sources {
         let text = match texts.get(name) {
            Some(text) => text.clone(),
            None => match read_source(&folder.join(name), name) {
               Ok(text) => text,
               Err(message) => {
                  let place = Place {
                     file: name.as_str().into(),
                     ..Place::default()
                  };
                  self.error(&place, message);
                  continue;
               }
            },
         };

         match parse_source(&text, name, self.language) {
            Ok(source) => parsed.push(source),
            Err(e) => self.diagnostics.push(Diagnostic {
               severity: Severity::Error,
               message: e.message,
               place: e.place,
            }),
         }
      }

      parsed
   }

   /// Whether this build has the body of a `when`; without it, it has the other part.
   pub(super) fn is_selected(&mut self, variant: &Variant) -> bool {
      let settings = &self.inputs.settings;

      if let Some(glitch) = &variant.glitch {
         if let Some(is_on) = settings.glitches.get(glitch) {
            return *is_on != variant.is_negated;
         }

         let shown = repr_text(glitch);
         self.error(
            &variant.place,
            format!("unknown glitch {shown} (the manifest's glitches list each glitch the sources name)"),
         );
         return !variant.is_negated;
      }

      let is_game = |game: &String| settings.game.as_text() == Some(game);

      if let Some(games) = &settings.games {
         let known: Vec<String> = games
            .iter()
            .map(|game| game.as_text().map_or_else(|| repr(game), str::to_string))
            .collect();

         for game in variant.games.iter().filter(|game| !known.contains(game)) {
            let message = format!("unknown game {} (games: {})", repr_text(game), known.join(", "));
            self.error(&variant.place, message);
         }
      }

      variant.games.iter().any(is_game) != variant.is_negated
   }

   /// Collects declarations.
   pub(super) fn declare(&mut self, declarations: Vec<Declaration>) {
      for Declaration { place, name, kind } in declarations {
         match kind {
            DeclarationKind::When(variant, body, other) => {
               let chosen = if self.is_selected(&variant) { body } else { other };
               self.declare(chosen);
            }
            DeclarationKind::MapScripts(entries) => {
               let shown = repr_text(&name);

               if self.declarations.maps.contains_key(&name) {
                  self.error(&place, format!("map_scripts {shown} appears twice"));
                  continue;
               }

               if self
                  .around
                  .maps
                  .as_ref()
                  .is_some_and(|maps| !maps.contains(&name))
               {
                  self.error(&place, format!("map {shown} is not in the world"));
               }

               add(&mut self.declarations.maps, name, place, entries);
            }
            kind => {
               if self.is_new_name(&name, &place) {
                  self.declare_named(name, place, kind);
               }
            }
         }
      }
   }

   /// Checks that nothing else has a name, whatever its capitals.
   fn is_new_name(&mut self, name: &str, place: &Place) -> bool {
      let shown = repr_text(name);

      if let Some(other) = self.declarations.places.get(name) {
         let message = format!("{shown} is already declared at {}:{}", other.file, other.line);
         self.error(place, message);
         return false;
      }

      let capitals = name.to_uppercase();

      if let Some((other, at)) = self.folded.get(&capitals) {
         let message = format!(
            "{shown} differs from {} ({}:{}) only in case; the IDs header names both {capitals}",
            repr_text(other),
            at.file,
            at.line
         );
         self.error(place, message);
         return false;
      }

      self.folded.insert(capitals, (name.to_string(), place.clone()));
      self.declarations.places.insert(name.to_string(), place.clone());
      true
   }

   fn declare_named(&mut self, name: String, place: Place, kind: DeclarationKind) {
      match kind {
         DeclarationKind::Flag(lifetime) => add(&mut self.declarations.flags, name, place, lifetime),
         DeclarationKind::Variable(variable) => {
            let (lowest, highest) = TYPES
               .iter()
               .find(|(word, ..)| *word == variable.type_name)
               .map_or((0, 0), |(_, _, lowest, highest)| (*lowest, *highest));
            let (first, last) = variable.range.unwrap_or((lowest, highest));

            if !(lowest <= first && first <= last && last <= highest) {
               let type_name = &variable.type_name;
               self.error(
                  &place,
                  format!("range {first}..{last} does not fit {type_name} ({lowest}..{highest})"),
               );
            }

            let variable = Variable {
               type_name: variable.type_name,
               lifetime: variable.lifetime,
               width: variable.width,
               lowest: first,
               highest: last,
            };
            add(&mut self.declarations.variables, name, place, variable);
         }
         DeclarationKind::Constant(value) => {
            if !CONSTANTS.contains(&value) {
               self.error(&place, "constants must fit 32 bits");
            }

            add(&mut self.declarations.constants, name, place, value);
         }
         DeclarationKind::Native(native) => {
            let most = self.constant("kMaxNativeArgs");

            if native.parameters.len() as i64 > most {
               self.error(&place, format!("a native takes at most {most} arguments"));
            }

            add(&mut self.declarations.natives, name, place, native);
         }
         DeclarationKind::Script(body) => add(&mut self.declarations.scripts, name, place, body),
         DeclarationKind::Movement(steps) => add(&mut self.declarations.movements, name, place, steps),
         DeclarationKind::Mart(goods) => {
            if goods.len() > MAX_GOODS {
               self.error(&place, format!("a mart lists at most {MAX_GOODS} items"));
            }

            add(&mut self.declarations.marts, name, place, goods);
         }
         DeclarationKind::Step => {
            if self.declarations.steps.len() == MAX_STEPS {
               self.error(&place, format!("at most {MAX_STEPS} game route steps"));
            }

            add(&mut self.declarations.steps, name, place, ());
         }
         DeclarationKind::MapScripts(_) | DeclarationKind::When(..) => {}
      }
   }
}

/// Reads a source; line ends of other systems become plain ones.
fn read_source(path: &Path, name: &str) -> Result<String, String> {
   let bytes = fs::read(path).map_err(|e| format!("cannot read {name}: {}", system_reason(&e)))?;

   match String::from_utf8(bytes) {
      Ok(text) => Ok(python_text::plain_line_ends(&text)),
      Err(e) => {
         let at = e.utf8_error().valid_up_to();
         let byte = e.as_bytes()[at];
         Err(format!(
            "{name} is not UTF-8 text (byte 0x{byte:02X} at offset {at})"
         ))
      }
   }
}
