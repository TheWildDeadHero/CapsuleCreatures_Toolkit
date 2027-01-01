//! Declarations added to the sources, and renames that follow every use of a name.

use std::path::Path;
use std::rc::Rc;

use super::battle_names::follow_game_rename;
use super::outline::OutlineKind;
use super::project::ScriptProject;
use crate::compilers::script::Language;
use crate::compilers::script::language::{DEFAULT_LIFETIME, TYPES};
use crate::compilers::script::lexer::{Token, TokenKind, tokenize};
use crate::documents::{When, on_group};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;

/// Tokens from a "{" or "(" back to the word of a declaration ("script NAME {", "native NAME (").
const KEYWORD_OFFSET: usize = 2;

/// Tokens from a statement's first word to the name it takes ("field_action available NAME").
const NAME_AHEAD: usize = 2;

/// Characters of a source to replace: the first, the one after the last, and the new text.
pub(super) type Replacement = (usize, usize, String);

/// A flag or variable to declare.
#[derive(Clone, Debug)]
pub struct Declaration<'a> {
   /// [`OutlineKind::Flag`] or [`OutlineKind::Variable`].
   pub kind: OutlineKind,
   /// Its name.
   pub name: &'a str,
   /// Its lifetime.
   pub lifetime: &'a str,
   /// A variable's type.
   pub type_name: &'a str,
   /// A variable's lowest and highest value; without them the type's.
   pub range: Option<(i64, i64)>,
}

/// A name of the battle data that script statements take.
#[derive(Clone, Debug, Default)]
pub struct StatementName<'a> {
   /// The statement's first word.
   pub word: &'a str,
   /// The words after it that take the name.
   pub kinds: &'a [&'a str],
   /// The word right before the name, if it does not follow the kind.
   pub mark: Option<&'a str>,
   /// Names the compiler makes from it, with their new forms.
   pub implicit: Vec<(String, String)>,
}

/// Whether a text can name something.
fn is_name(text: &str) -> bool {
   let is_letter = |c: char| c.is_ascii_alphabetic() || c == '_';
   text.starts_with(is_letter) && text.chars().all(|c| is_letter(c) || c.is_ascii_digit())
}

/// A text with some of its characters replaced; the replacements stand in order.
pub(super) fn replaced(text: &str, replacements: &[Replacement]) -> String {
   let characters: Vec<char> = text.chars().collect();
   let mut out = String::with_capacity(text.len());
   let mut last = 0;

   for (from, to, new) in replacements {
      out.extend(&characters[last..*from]);
      out.push_str(new);
      last = *to;
   }

   out.extend(&characters[last..]);
   out
}

impl ScriptProject {
   /// Adds a flag or variable at the end of a source. Gives the line added.
   pub fn declare(&mut self, source: &str, declaration: &Declaration) -> Outcome<String> {
      let language = Language::current()?;
      let Declaration {
         kind,
         name,
         lifetime,
         type_name,
         range,
      } = declaration;

      if !self.sources().iter().any(|known| known == source) {
         refuse!("{source} is not a source");
      }

      if !is_name(name) || language.is_keyword(name) {
         refuse!(
            "{} is not a valid name (letters, digits, _; not a keyword)",
            repr_text(name)
         );
      }

      if !language.lifetimes().iter().any(|known| known == lifetime) {
         refuse!("lifetime must be one of {}", language.lifetimes().join(", "));
      }

      if self.check()?.outline.find(name).is_some() {
         refuse!("{} is declared already", repr_text(name));
      }

      let line = match kind {
         OutlineKind::Flag if *lifetime == DEFAULT_LIFETIME => format!("flag {name};"),
         OutlineKind::Flag => format!("flag {name} : {lifetime};"),
         OutlineKind::Variable => {
            let types = TYPES.map(|(word, ..)| word);

            if !types.contains(type_name) {
               refuse!("type must be one of {}", types.join(", "));
            }

            let range = range.map_or(String::new(), |(lowest, highest)| format!(" {lowest}..{highest}"));
            format!("var {name} : {type_name} {lifetime}{range};")
         }
         _ => refuse!("declare makes flags and variables"),
      };
      let mut text = self.text(source).to_string();

      if !text.is_empty() && !text.ends_with('\n') {
         text.push('\n');
      }

      text.push_str(&line);
      text.push('\n');
      self.texts.insert(source.to_string(), text.into());
      Ok(line)
   }

   /// Renames a declaration everywhere it is declared or used. The battle data the manifest names follows a script,
   /// a flag or a variable at once; the sources wait to be saved. Gives how many places changed.
   pub fn rename(&mut self, old: &str, new: &str) -> Outcome<usize> {
      let language = Language::current()?;

      if !is_name(new) || language.is_keyword(new) {
         refuse!("{} is not a valid name", repr_text(new));
      }

      let outline = self.check()?.outline;
      let kind = match outline.find(old) {
         Some((kind, _)) if kind != OutlineKind::Map => kind,
         _ => refuse!(
            "{} is not a declared script, flag, variable, constant or native",
            repr_text(old)
         ),
      };

      if outline.find(new).is_some() {
         refuse!("{} is declared already", repr_text(new));
      }

      let count = self.replace_in_sources(&language, |tokens| {
         let uses = uses(tokens, old).into_iter();
         uses.map(|at| replacement(&tokens[at], new)).collect()
      })?;
      let battle = self
         .manifest
         .text("battle")
         .map(|battle| self.folder().join(battle));
      self.followed = battle.map_or(Vec::new(), |battle| {
         follow_game_rename(&battle, self.workspace.as_deref(), kind, (old, new))
      });
      Ok(count + self.followed.len())
   }

   /// Renames a name of the battle data where statements take it, and the names the compiler makes from it. Gives how
   /// many places changed.
   pub fn rename_statement_name(&mut self, name: &StatementName, old: &str, new: &str) -> Outcome<usize> {
      let language = Language::current()?;
      self.replace_in_sources(&language, |tokens| {
         let is_statement = |at: &usize| {
            let token = &tokens[*at];
            token.kind == TokenKind::Name
               && token.text == name.word
               && at + NAME_AHEAD < tokens.len()
               && name.kinds.contains(&tokens[at + 1].text.as_str())
         };
         let place = |at: usize| match name.mark {
            None => Some(at + NAME_AHEAD),
            Some(mark) => after_mark(tokens, at + NAME_AHEAD, mark),
         };
         let mut found: Vec<Replacement> = (0..tokens.len())
            .filter(is_statement)
            .filter_map(place)
            .filter(|at| tokens[*at].text == old)
            .map(|at| replacement(&tokens[at], new))
            .collect();

         for (old, new) in &name.implicit {
            found.extend(
               uses(tokens, old)
                  .into_iter()
                  .map(|at| replacement(&tokens[at], new)),
            );
         }

         found.sort();
         found
      })
   }

   /// Replaces parts of every source; nothing changes when a source cannot be read. Gives how many parts.
   fn replace_in_sources(
      &mut self,
      language: &Language,
      find: impl Fn(&[Token]) -> Vec<Replacement>,
   ) -> Outcome<usize> {
      let mut changed: Vec<(String, Rc<str>)> = Vec::new();
      let mut count = 0;

      for source in self.sources() {
         let Some(text) = self.texts.get(&source) else {
            continue;
         };
         let tokens = tokenize(text, &source.as_str().into(), language)
            .map_err(|e| StudioError::new(format!("fix the syntax error first: {e}")))?;
         let found = find(&tokens);

         if !found.is_empty() {
            count += found.len();
            changed.push((source.clone(), replaced(text, &found).into()));
         }
      }

      self.texts.extend(changed);
      Ok(count)
   }
}

fn replacement(token: &Token, new: &str) -> Replacement {
   (token.start, token.start + token.length, new.to_string())
}

/// The token after a word of a statement; nothing when the statement ends first.
fn after_mark(tokens: &[Token], start: usize, mark: &str) -> Option<usize> {
   let rest = start..tokens.len().saturating_sub(1);
   let ends = |at: &usize| tokens[*at].text == ";";
   rest
      .take_while(|at| !ends(at))
      .find(|at| tokens[*at].kind == TokenKind::Name && tokens[*at].text == mark)
      .map(|at| at + 1)
}

/// The tokens that name a declaration. Left out: labels and what `goto` names, build variants, map names, and the
/// parameters of a native's declaration, which are only for readers.
fn uses(tokens: &[Token], name: &str) -> Vec<usize> {
   let mut found = Vec::new();
   let mut depth = 0i64;
   let mut body: Option<i64> = None;
   let (mut in_variants, mut in_parameters) = (false, false);
   let text = |at: Option<usize>| at.and_then(|at| tokens.get(at)).map(|token| token.text.as_str());

   for (at, token) in tokens.iter().enumerate() {
      let previous = text(at.checked_sub(1));
      let keyword = text(at.checked_sub(KEYWORD_OFFSET));

      if token.kind == TokenKind::Symbol {
         match token.text.as_str() {
            "{" => {
               if body.is_none() && keyword == Some("script") {
                  body = Some(depth);
               }

               depth += 1;
            }
            "}" => {
               depth -= 1;

               if body == Some(depth) {
                  body = None;
               }
            }
            "(" if previous == Some("game") => in_variants = true,
            "(" if body.is_none() && keyword == Some("native") => in_parameters = true,
            ")" => (in_variants, in_parameters) = (false, false),
            _ => {}
         }

         continue;
      }

      let is_label = text(Some(at + 1)) == Some(":") && matches!(previous, None | Some(";" | "{" | "}"));
      let names_other = matches!(previous, Some("goto" | "map_scripts"));

      if token.kind == TokenKind::Name
         && token.text == name
         && !in_variants
         && !in_parameters
         && !names_other
         && !is_label
      {
         found.push(at);
      }
   }

   found
}

/// Makes a game's scripts follow a rename in its battle data, and writes the sources that changed. Inside a group
/// of edits, undoing it renames back and redoing it renames again. Gives the places, as "FILE (lines)".
pub fn follow_rename(manifest: Option<&Path>, name: &StatementName, old: &str, new: &str) -> Vec<String> {
   let Some(manifest) = manifest.filter(|_| old != new) else {
      return Vec::new();
   };
   let places = rename_and_save(manifest, name, old, new);

   if !places.is_empty() {
      let flip = |(old, new): &(String, String)| (new.clone(), old.clone());
      let back: Vec<(String, String)> = name.implicit.iter().map(flip).collect();
      repeat_on(When::Undone, manifest, name, back, (new, old));
      repeat_on(When::Redone, manifest, name, name.implicit.clone(), (old, new));
   }

   places
}

/// Renames again whenever the open group of edits is undone or redone.
fn repeat_on(
   when: When,
   manifest: &Path,
   name: &StatementName,
   implicit: Vec<(String, String)>,
   (old, new): (&str, &str),
) {
   let manifest = manifest.to_path_buf();
   let word = name.word.to_string();
   let kinds: Vec<String> = name.kinds.iter().map(ToString::to_string).collect();
   let mark = name.mark.map(str::to_string);
   let (old, new) = (old.to_string(), new.to_string());
   on_group(when, move || {
      let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
      let name = StatementName {
         word: &word,
         kinds: &kinds,
         mark: mark.as_deref(),
         implicit: implicit.clone(),
      };
      rename_and_save(&manifest, &name, &old, &new);
   });
}

fn rename_and_save(manifest: &Path, name: &StatementName, old: &str, new: &str) -> Vec<String> {
   let Ok(mut project) = ScriptProject::open(manifest) else {
      return Vec::new();
   };
   let before = project.texts.clone();

   if !project
      .rename_statement_name(name, old, new)
      .is_ok_and(|count| count > 0)
   {
      return Vec::new();
   }

   let mut places = Vec::new();

   for source in project.sources() {
      let (Some(old), Some(new)) = (before.get(&source), project.texts.get(&source).cloned()) else {
         continue;
      };

      if *old != new && project.save_source(&source).is_ok() {
         let lines = old.split('\n').zip(new.split('\n'));
         let changed = lines.filter(|(old, new)| old != new).count();
         places.push(format!("{source} ({changed})"));
      }
   }

   places
}

/// Whether a variable starts over at its lowest value after its highest: the manifest's switch is on and it has the
/// whole range of a small type. Any other stops at the ends of its range.
pub fn variable_wraps(type_name: &str, range: (i64, i64), switches: Option<&Json>) -> bool {
   let whole = TYPES[..WRAPPING_TYPES]
      .iter()
      .find(|(word, ..)| *word == type_name)
      .map(|&(_, _, lowest, highest)| (lowest, highest));
   wrap_is_on(switches) && whole == Some(range)
}

/// Whether the manifest's "vm" switches let variables wrap.
pub fn wrap_is_on(switches: Option<&Json>) -> bool {
   switches.and_then(|switches| switches.text("vars")) == Some("wrap")
}

/// How many of the variable types can wrap: the first ones.
pub const WRAPPING_TYPES: usize = 2;
