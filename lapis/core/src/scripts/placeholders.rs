//! The placeholders and terms of a scripts manifest: the names its texts may use, each bound to a name the game
//! fills in, a variable, a term or a role of a party member's record, and the fixed words those texts expand. A
//! manifest that declares placeholders, even none, makes its texts markup.

use super::game_files::code_page_of;
use super::project::ScriptProject;
use super::renames::{Replacement, replaced};
use crate::compilers::field_placeholders::{BindingKind, FieldPlaceholders};
use crate::compilers::script::Language;
use crate::compilers::script::battle_data::load_record_roles;
use crate::compilers::script::lexer::{TokenKind, tokenize};
use crate::compilers::text_encoder::{MAX_PLACEHOLDER_CODES, TERM_FORMS};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonObject, plain, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// The manifest's bindings.
const PLACEHOLDERS_KEY: &str = "placeholders";

/// The manifest's terms.
const TERMS_KEY: &str = "terms";

/// The longest name a name placeholder has room for.
pub const LONGEST_NAME: usize = MAX_PLACEHOLDER_CODES;

/// A placeholder as the editors show it.
#[derive(Clone, Debug)]
pub struct PlaceholderRow {
   /// Its name.
   pub name: String,
   /// What it is bound to; nothing for a binding of no kind.
   pub kind: Option<BindingKind>,
   /// What the kind's key holds.
   pub value: Json,
   /// The binding's other keys.
   pub extra: JsonObject,
   /// Most characters it prints; nothing while the placeholders do not compile.
   pub cells: Option<usize>,
   /// How many of the sources' texts use it.
   pub uses: usize,
}

/// A term as the editors show it.
#[derive(Clone, Debug)]
pub struct TermRow {
   /// The concept.
   pub concept: String,
   /// Its word.
   pub one: Json,
   /// Its plural, if it has one.
   pub many: Json,
   /// The placeholders bound to it.
   pub bindings: Vec<String>,
   /// How many of the sources' texts use it.
   pub uses: usize,
}

/// The other keys a binding of a kind may have.
fn extra_keys(kind: BindingKind) -> Vec<&'static str> {
   kind.extra_key().into_iter().collect()
}

/// Whether a text is a lower-case identifier.
fn is_concept(text: &str) -> bool {
   let is_letter = |c: char| c.is_ascii_lowercase() || c == '_';
   text.starts_with(is_letter) && text.chars().all(|c| is_letter(c) || c.is_ascii_digit())
}

/// The texts in quotes of a source, as the characters they span; none when the source cannot be read.
fn quoted_texts(text: &str, language: &Language) -> Vec<(usize, usize)> {
   let tokens = tokenize(text, &"".into(), language).unwrap_or_default();
   let quoted = tokens.iter().filter(|token| token.kind == TokenKind::Text);
   quoted
      .map(|token| (token.start, token.start + token.length))
      .collect()
}

/// The concepts a text names as `{@concept}` or `{@concept:form}`.
fn named_terms(text: &str) -> Vec<&str> {
   let term = |part: &'_ str| -> Option<usize> {
      let inside = &part[..part.find('}')?];
      let (concept, form) = inside.split_once(':').unwrap_or((inside, "x"));
      let is_form = !form.is_empty() && form.bytes().all(|byte| byte.is_ascii_lowercase());
      (is_concept(concept) && is_form).then_some(concept.len())
   };
   text
      .split("{@")
      .skip(1)
      .filter_map(|part| Some(&part[..term(part)?]))
      .collect()
}

/// Adds a prefix the script compiler gives errors of the manifest.
fn of_manifest(error: StudioError) -> StudioError {
   StudioError::new(format!("manifest: {}", error.message()))
}

impl ScriptProject {
   /// The placeholders as the script compiler reads them.
   pub fn compiled_placeholders(&self) -> Outcome<FieldPlaceholders> {
      let battle = self
         .manifest
         .text("battle")
         .map(|battle| self.folder().join(battle));
      let roles = battle
         .map(|battle| load_record_roles(&battle))
         .transpose()
         .map_err(of_manifest)?;
      FieldPlaceholders::new(&self.manifest, code_page_of(&self.path)?, roles).map_err(of_manifest)
   }

   /// Makes a change; everything is as before when it is refused.
   pub fn change<T>(&mut self, change: impl FnOnce(&mut Self) -> Outcome<T>) -> Outcome<T> {
      let (manifest, texts) = (self.manifest.clone(), self.texts.clone());
      let result = change(self);

      if result.is_err() {
         self.manifest = manifest;
         self.texts = texts;
      } else {
         let order = |manifest: &Json| crate::json::format_flat(manifest);
         self.manifest_is_dirty |= order(&manifest) != order(&self.manifest);
      }

      result
   }

   /// Makes a change to the placeholders or terms; one that breaks them is refused with the compiler's message.
   fn guarded<T>(&mut self, change: impl FnOnce(&mut Self) -> T) -> Outcome<T> {
      let was_sound = self.compiled_placeholders().is_ok();
      self.change(|project| {
         let result = change(project);

         if was_sound {
            project.compiled_placeholders()?;
         }

         Ok(result)
      })
   }

   /// How many texts of the sources use a placeholder, or a term, with where each is.
   fn text_uses(&self, is_use: impl Fn(&str) -> bool) -> Vec<String> {
      let Ok(language) = Language::current() else {
         return Vec::new();
      };
      let mut found = Vec::new();

      for source in self.sources() {
         let text = self.text(&source);
         let characters: Vec<char> = text.chars().collect();
         let (mut line, mut counted) = (1, 0);

         for (from, to) in quoted_texts(text, &language) {
            line += characters[counted..from].iter().filter(|c| **c == '\n').count();
            counted = from;

            if is_use(&characters[from..to].iter().collect::<String>()) {
               found.push(format!("{source} line {line}"));
            }
         }
      }

      found
   }

   /// Where the sources' texts use a placeholder.
   pub fn placeholder_uses(&self, name: &str) -> Vec<String> {
      let markup = format!("{{{name}}}");
      self.text_uses(|text| text.contains(&markup))
   }

   /// Where the sources' texts use a term.
   pub fn term_uses(&self, concept: &str) -> Vec<String> {
      self.text_uses(|text| named_terms(text).contains(&concept))
   }

   /// Whether the texts are markup.
   pub fn has_markup(&self) -> bool {
      self.manifest.has(PLACEHOLDERS_KEY)
   }

   fn bindings(&self) -> impl Iterator<Item = (&String, &Json)> {
      let declared = self.manifest.get(PLACEHOLDERS_KEY).and_then(Json::as_object);
      declared.into_iter().flatten()
   }

   fn has_placeholder(&self, name: &str) -> bool {
      self.bindings().any(|(known, _)| known == name)
   }

   /// The placeholders, in their order.
   pub fn placeholder_rows(&self) -> Vec<PlaceholderRow> {
      let compiled = self.compiled_placeholders().ok();
      let row = |(name, binding): (&String, &Json)| {
         let kind = BindingKind::ALL.into_iter().find(|kind| binding.has(kind.key()));
         let mut extra = binding.as_object().cloned().unwrap_or_default();
         let value = kind.and_then(|kind| extra.shift_remove(kind.key()));
         PlaceholderRow {
            name: name.clone(),
            kind,
            value: value.unwrap_or(Json::Null),
            extra,
            cells: compiled
               .as_ref()
               .and_then(|compiled| compiled.bindings.get(name))
               .map(|binding| binding.width),
            uses: self.placeholder_uses(name).len(),
         }
      };
      self.bindings().map(row).collect()
   }

   /// Turns markup in the texts on or off; it stays on while there are placeholders.
   pub fn set_markup(&mut self, on: bool) -> Outcome<()> {
      if on {
         if self
            .manifest
            .get(PLACEHOLDERS_KEY)
            .is_none_or(|declared| declared.as_object().is_none())
         {
            self.manifest.set(PLACEHOLDERS_KEY, Json::object([]));
            self.manifest_is_dirty = true;
         }

         return Ok(());
      }

      if self.manifest.get(PLACEHOLDERS_KEY).is_some_and(Json::is_true) {
         refuse!("remove the placeholders first (field texts use markup while they exist)");
      }

      self.manifest_is_dirty |= self.manifest.remove(PLACEHOLDERS_KEY).is_some();
      Ok(())
   }

   /// Declares a placeholder.
   pub fn add_placeholder(
      &mut self,
      name: &str,
      kind: &str,
      value: Json,
      extra: &[(&str, Json)],
   ) -> Outcome<()> {
      let name = stripped(name);

      if name.is_empty() {
         refuse!("placeholder names can't be empty");
      }

      if self.has_placeholder(name) {
         refuse!("there is already a placeholder {{{name}}}");
      }

      self.bind(name, kind, value, extra)
   }

   /// Changes what a placeholder is bound to.
   pub fn set_placeholder(
      &mut self,
      name: &str,
      kind: &str,
      value: Json,
      extra: &[(&str, Json)],
   ) -> Outcome<()> {
      if !self.has_placeholder(name) {
         refuse!("no placeholder {{{name}}}");
      }

      self.bind(name, kind, value, extra)
   }

   fn bind(&mut self, name: &str, kind: &str, value: Json, extra: &[(&str, Json)]) -> Outcome<()> {
      let Some(kind) = BindingKind::ALL.into_iter().find(|known| known.key() == kind) else {
         refuse!(
            "a placeholder binds to one of {}, got {}",
            BindingKind::ALL.map(BindingKind::key).join(", "),
            repr_text(kind)
         );
      };
      let mut binding = Json::object([(kind.key(), value)]);

      for (key, value) in extra {
         let allowed = extra_keys(kind);

         if !allowed.contains(key) {
            let allowed = if allowed.is_empty() {
               "no other keys".to_string()
            } else {
               allowed.join(", ")
            };
            refuse!("a {} binding takes {allowed}, got {}", kind.key(), repr_text(key));
         }

         binding.set(key, value.clone());
      }

      self.guarded(|project| {
         project
            .manifest
            .object_or_new(PLACEHOLDERS_KEY)
            .set(name, binding)
      })
   }

   /// Removes a placeholder no text uses; the texts stay markup.
   pub fn remove_placeholder(&mut self, name: &str) -> Outcome<()> {
      if !self.has_placeholder(name) {
         refuse!("no placeholder {{{name}}}");
      }

      let used = self.placeholder_uses(name);

      if !used.is_empty() {
         refuse!("{{{name}}} is still used: {}", used.join(", "));
      }

      self.manifest.object_or_new(PLACEHOLDERS_KEY).remove(name);
      self.manifest_is_dirty = true;
      Ok(())
   }

   /// Moves a placeholder up (-1) or down (1). Tells whether it moved.
   pub fn move_placeholder(&mut self, name: &str, by: isize) -> Outcome<bool> {
      let declared = self.manifest.object_or_new(PLACEHOLDERS_KEY).as_object_mut();
      let Some((declared, from)) = declared.and_then(|declared| {
         let from = declared.get_index_of(name)?;
         Some((declared, from))
      }) else {
         refuse!("no placeholder {{{name}}}");
      };
      let to = from.checked_add_signed(by).filter(|to| *to < declared.len());

      if let Some(to) = to {
         declared.move_index(from, to);
         self.manifest_is_dirty = true;
      }

      Ok(to.is_some())
   }

   /// Renames a placeholder, and `{old}` in the sources' texts with it. Gives how many texts changed.
   pub fn rename_placeholder(&mut self, old: &str, new: &str) -> Outcome<usize> {
      if !self.has_placeholder(old) {
         refuse!("no placeholder {{{old}}}");
      }

      let new = stripped(new);

      if new.is_empty() {
         refuse!("placeholder names can't be empty");
      }

      if self.has_placeholder(new) {
         refuse!("there is already a placeholder {{{new}}}");
      }

      let language = Language::current()?;
      self.guarded(|project| {
         let declared = std::mem::replace(project.manifest.object_or_new(PLACEHOLDERS_KEY), Json::Null);
         let renamed: JsonObject = match declared {
            Json::Object(declared) => declared
               .into_iter()
               .map(|(name, binding)| (if name == old { new.to_string() } else { name }, binding))
               .collect(),
            _ => JsonObject::new(),
         };
         project.manifest.set(PLACEHOLDERS_KEY, Json::Object(renamed));
         project.rename_in_texts(&language, &format!("{{{old}}}"), &format!("{{{new}}}"))
      })
   }

   fn rename_in_texts(&mut self, language: &Language, old: &str, new: &str) -> usize {
      let mut changed = 0;

      for text in self.texts.values_mut() {
         let characters: Vec<char> = text.chars().collect();
         let fixed: Vec<Replacement> = quoted_texts(text, language)
            .into_iter()
            .filter_map(|(from, to)| {
               let quoted: String = characters[from..to].iter().collect();
               quoted.contains(old).then(|| (from, to, quoted.replace(old, new)))
            })
            .collect();

         if !fixed.is_empty() {
            changed += fixed.len();
            *text = replaced(text, &fixed).into();
         }
      }

      changed
   }

   /// The terms, in their order.
   pub fn term_rows(&self) -> Vec<TermRow> {
      let [one, many] = TERM_FORMS;
      let bound = |concept: &str| {
         let to_it = self
            .bindings()
            .filter(|(_, binding)| binding.text("term") == Some(concept));
         to_it.map(|(name, _)| name.clone()).collect()
      };
      let terms = self.manifest.get(TERMS_KEY).and_then(Json::as_object);
      let row = |(concept, term): (&String, &Json)| {
         let form = |form| term.get(form).cloned().unwrap_or(Json::Null);
         let is_text = term.as_text().is_some();
         TermRow {
            concept: concept.clone(),
            one: if is_text { term.clone() } else { form(one) },
            many: if is_text { Json::Null } else { form(many) },
            bindings: bound(concept),
            uses: self.term_uses(concept).len(),
         }
      };
      terms.into_iter().flatten().map(row).collect()
   }

   /// Sets a concept's word, and its plural if it has one.
   pub fn set_term(&mut self, concept: &str, word: &str, plural: Option<&str>) -> Outcome<()> {
      if !is_concept(stripped(concept)) {
         refuse!("a concept is a lower-case identifier, got {}", repr_text(concept));
      }

      if word.is_empty() {
         refuse!("a term needs its word");
      }

      let term = match plural.filter(|plural| !plural.is_empty()) {
         None => word.into(),
         Some(plural) => Json::object([(TERM_FORMS[0], word.into()), (TERM_FORMS[1], plural.into())]),
      };
      self.guarded(|project| {
         project
            .manifest
            .object_or_new(TERMS_KEY)
            .set(stripped(concept), term);
      })
   }

   /// Removes a term nothing uses.
   pub fn remove_term(&mut self, concept: &str) -> Outcome<()> {
      let Some(row) = self.term_rows().into_iter().find(|row| row.concept == concept) else {
         refuse!("no term {}", repr_text(concept));
      };
      let bound = row.bindings.iter().map(|name| format!("placeholder {{{name}}}"));
      let used: Vec<String> = bound.chain(self.term_uses(concept)).collect();

      if !used.is_empty() {
         refuse!("term {} is still used: {}", repr_text(concept), used.join(", "));
      }

      let terms = self.manifest.object_or_new(TERMS_KEY);
      terms.remove(concept);

      if terms.as_object().is_none_or(JsonObject::is_empty) {
         self.manifest.remove(TERMS_KEY);
      }

      self.manifest_is_dirty = true;
      Ok(())
   }

   /// The markup state, the placeholders and the terms, one per line.
   pub fn placeholder_lines(&self) -> Vec<String> {
      let state = if self.has_markup() {
         "on"
      } else {
         "off (braces are plain characters)"
      };
      let mut lines = vec![format!("markup: {state}")];

      for row in self.placeholder_rows() {
         let extra: String = row
            .extra
            .iter()
            .map(|(key, value)| format!(", {key} {}", plain(value)))
            .collect();
         let cells = row
            .cells
            .map_or("?".to_string(), |cells| format!("{cells} cells"));
         lines.push(format!(
            "{{{}}}: {} {}{extra}; prints up to {cells}; {} use(s)",
            row.name,
            row.kind.map_or("None", BindingKind::key),
            plain(&row.value),
            row.uses
         ));
      }

      for row in self.term_rows() {
         let plural = match &row.many {
            Json::Null => String::new(),
            many => format!(" / {}", plain(many)),
         };
         lines.push(format!(
            "term {}: {}{plural}; {} binding(s), {} use(s)",
            row.concept,
            plain(&row.one),
            row.bindings.len(),
            row.uses
         ));
      }

      if let Err(e) = self.compiled_placeholders() {
         lines.push(format!("error: {}", e.message()));
      }

      lines
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn terms_are_found_in_markup() {
      assert_eq!(
         named_terms("{@creature} {@item:many} {@Bad} {@x:} {y}"),
         ["creature", "item"]
      );
   }
}
