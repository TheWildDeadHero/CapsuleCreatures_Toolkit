//! The owners of effect logic (a move, a passive, an item, a condition, a rule of the game's own) in a battle's
//! sources: finding them, and changing one while the rest of its file stays as it is written.

use std::path::Path;
use std::rc::Rc;

use super::effect_sources::{ParsedSource, owner_name, owner_text, write_source};
use super::project::BattleProject;
use crate::compilers::battle::logic::{GLOBAL_KIND, LOGIC_KINDS};
use crate::compilers::effects::{Formatter, Parser, SourceError, from_json, parse, without_positions};
use crate::documents::group;
use crate::error::Outcome;
use crate::json::{self, Json, repr_text};
use crate::refuse;

/// The mark between an owner's kind and its name.
pub const OWNER_SEPARATOR: char = ':';

/// The folder new effect sources go in, and the end of their names.
const SOURCE_FOLDER: &str = "effects";
const SOURCE_SUFFIX: &str = ".ceffect";

/// The source of the game's own rules, without its end.
const GLOBAL_SOURCE: &str = "field";

/// An owner of effect logic in a source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerRow {
   /// Its kind.
   pub kind: String,
   /// Its name.
   pub name: String,
   /// Its source.
   pub file: String,
   /// Its line in there.
   pub line: i64,
   /// Its handlers.
   pub handlers: usize,
}

/// The kinds of owners a battle's logic has.
pub fn owner_kinds() -> Vec<&'static str> {
   LOGIC_KINDS
      .iter()
      .map(|(kind, _)| *kind)
      .chain([GLOBAL_KIND])
      .collect()
}

/// The list the owners of a kind are entries of; nothing for the game's own rules.
pub fn owner_list(kind: &str) -> Option<&'static str> {
   LOGIC_KINDS
      .iter()
      .find(|(own, _)| *own == kind)
      .map(|(_, list)| *list)
}

/// The kind and the name in "kind:name"; a name alone has no kind.
pub fn split_owner(reference: &str) -> (Option<&str>, &str) {
   match reference.split_once(OWNER_SEPARATOR) {
      Some((kind, name)) if owner_kinds().contains(&kind) => (Some(kind), name),
      _ => (None, reference),
   }
}

/// "kind:name".
pub fn owner_reference(kind: &str, name: &str) -> String {
   format!("{kind}{OWNER_SEPARATOR}{name}")
}

/// Refuses a word that is no kind of owner.
pub fn check_owner_kind(kind: &str) -> Outcome<()> {
   let kinds = owner_kinds();

   if !kinds.contains(&kind) {
      refuse!(
         "unknown owner kind {} (a battle's logic has {})",
         repr_text(kind),
         kinds.join(", ")
      );
   }

   Ok(())
}

/// A statement's tree.
pub fn parse_statement(text: &str) -> Outcome<Json> {
   let read = || -> Result<Json, SourceError> {
      let mut parser = Parser::new(text, "statement")?;
      let statement = parser.statement()?;

      if !parser.is_at_end() {
         let left = repr_text(&parser.peek().text);
         return Err(parser.error(format!("unexpected {left} after the statement")));
      }

      Ok(statement)
   };
   Ok(without_positions(&read().map_err(SourceError::into_refusal)?))
}

/// The one owner of a text.
fn only_owner(text: &str, what: &str) -> Outcome<Json> {
   let tree = parse(text, what).map_err(SourceError::into_refusal)?;

   match tree.entries("owners") {
      [owner] if owner.has("owner") => Ok(without_positions(owner)),
      _ => refuse!("{what}: give exactly one owner block (no comments outside it)"),
   }
}

/// Checks an owner's tree: written as text it has to read back the same.
fn checked_owner(tree: &Json) -> Outcome<Json> {
   let mut owner = match from_json(tree) {
      Ok(owner) => owner,
      Err(problem) => refuse!("not an owner AST: {}", problem.into_refusal()),
   };
   owner.remove("schema");

   if !owner.has("owner") {
      refuse!("not an owner AST (it has no \"owner\")");
   }

   let text = format!("{}\n", owner_text(&owner)?);

   if only_owner(&text, "the formatted owner")? != owner {
      refuse!("the AST does not round-trip through the formatter (a node is malformed)");
   }

   Ok(owner)
}

impl ParsedSource {
   /// The text with an owner replaced by another text, or taken out with the space around it.
   fn with_owner(&self, index: usize, block: Option<&str>) -> String {
      let (text, span) = (&self.text, self.owners[index].1);

      if let Some(block) = block {
         return format!("{}{block}{}", &text[..span.start], &text[span.end..]);
      }

      let line_start = text[..span.start].rfind('\n').map_or(0, |at| at + 1);
      let is_alone = text[line_start..span.start].trim().is_empty();
      let head = &text[..if is_alone { line_start } else { span.start }];
      let tail = text[span.end..]
         .trim_start_matches([' ', '\t'])
         .trim_start_matches('\n');
      let is_first = head.trim().is_empty();

      match (is_first, tail.is_empty()) {
         (false, false) => format!("{}\n\n{tail}", head.trim_end_matches('\n')),
         (true, false) => format!("{head}{tail}"),
         (false, true) => format!("{}\n", head.trim_end_matches('\n')),
         (true, true) => String::new(),
      }
   }
}

impl BattleProject {
   /// The owners in the sources, of one kind or all.
   pub fn logic_owners(&self, kind: Option<&str>) -> Outcome<Vec<OwnerRow>> {
      kind.map_or(Ok(()), check_owner_kind)?;
      let mut rows = Vec::new();

      for source in self.shared_sources()? {
         for (owner, span) in &source.owners {
            let (own_kind, name) = owner_name(owner);

            if kind.is_some_and(|kind| kind != own_kind) {
               continue;
            }

            let handlers = owner.entries("handlers").iter();
            rows.push(OwnerRow {
               kind: own_kind.to_string(),
               name: name.to_string(),
               file: source.relative.clone(),
               line: span.line,
               handlers: handlers
                  .filter(|handler| handler.text("stmt") != Some("comment"))
                  .count(),
            });
         }
      }

      Ok(rows)
   }

   /// Whether an entry has effect logic.
   pub fn has_logic(&self, kind: &str, name: &str) -> Outcome<bool> {
      Ok(self.logic_owners(Some(kind))?.iter().any(|row| row.name == name))
   }

   /// The source of an owner ("kind:name", or a name only one owner has) and its place in there.
   pub(super) fn find_owner(&self, reference: &str) -> Outcome<(Rc<ParsedSource>, usize)> {
      let (kind, name) = split_owner(reference);
      let mut found = Vec::new();

      for source in self.shared_sources()? {
         let is_meant = |owner: &Json| {
            let (own_kind, own_name) = owner_name(owner);
            own_name == name && kind.is_none_or(|kind| kind == own_kind)
         };
         let places: Vec<usize> = (0..source.owners.len())
            .filter(|index| is_meant(&source.owners[*index].0))
            .collect();

         if !places.is_empty() {
            found.push((source, places));
         }
      }

      let all = || {
         let each = |(source, places): &(Rc<ParsedSource>, Vec<usize>)| {
            let shown = |index: &usize| {
               let kind = owner_name(&source.owners[*index].0).0;
               format!("{kind}:{name} in {}", source.relative)
            };
            places.iter().map(shown).collect::<Vec<_>>()
         };
         found.iter().flat_map(each).collect::<Vec<_>>()
      };

      match all().as_slice() {
         [] => refuse!(
            "no logic for {} (add it with: effect add KIND NAME)",
            repr_text(reference)
         ),
         [_] => {}
         several => refuse!(
            "{} is not unique ({}); name it as kind:name",
            repr_text(reference),
            several.join(", ")
         ),
      }

      let (source, places) = found.swap_remove(0);
      Ok((source, places[0]))
   }

   /// The path of the source an owner is in.
   pub fn owner_file(&self, reference: &str) -> Outcome<String> {
      Ok(self.find_owner(reference)?.0.relative.clone())
   }

   /// The tree of an owner.
   pub fn owner_tree(&self, reference: &str) -> Outcome<Json> {
      let (source, index) = self.find_owner(reference)?;
      Ok(without_positions(&source.owners[index].0))
   }

   /// The text of an owner as its source has it.
   pub fn owner_source(&self, reference: &str) -> Outcome<String> {
      let (source, index) = self.find_owner(reference)?;
      let span = source.owners[index].1;
      Ok(source.text[span.start..span.end].to_string())
   }

   /// Writes an owner anew from its tree.
   pub fn set_owner_tree(&self, reference: &str, tree: &Json, label: &str) -> Outcome<()> {
      let (source, index) = self.find_owner(reference)?;
      let owner = checked_owner(tree)?;
      let kind = owner_name(&source.owners[index].0).0;

      if owner_name(&owner).0 != kind {
         refuse!("an owner keeps its kind ({kind})");
      }

      let text = source.with_owner(index, Some(&owner_text(&owner)?));
      write_source(&source.document, &text, label)
   }

   /// Writes an owner anew from a text.
   pub fn set_owner_source(&self, reference: &str, text: &str, label: &str) -> Outcome<()> {
      let (source, index) = self.find_owner(reference)?;
      let given = only_owner(text, &source.relative)?;
      let ((kind, name), (own_kind, own_name)) = (owner_name(&given), owner_name(&source.owners[index].0));

      if (kind, name) != (own_kind, own_name) {
         refuse!(
            "the text is the logic of {kind} {}, not of {own_kind} {}",
            repr_text(name),
            repr_text(own_name)
         );
      }

      write_source(
         &source.document,
         &source.with_owner(index, Some(text.trim_matches('\n'))),
         label,
      )
   }

   /// Takes an owner out of its source.
   pub fn remove_owner(&self, reference: &str, label: &str) -> Outcome<()> {
      let (source, index) = self.find_owner(reference)?;
      write_source(&source.document, &source.with_owner(index, None), label)
   }

   /// Gives an owner's logic to another entry of its kind.
   pub fn rename_owner(&self, reference: &str, new: &str, label: &str) -> Outcome<()> {
      let (source, index) = self.find_owner(reference)?;
      let mut owner = without_positions(&source.owners[index].0);
      let (kind, name) = owner_name(&owner);

      if new == name {
         return Ok(());
      }

      if let Some(list) = owner_list(kind)
         && !self
            .list(list)
            .iter()
            .any(|entry| entry.text("name") == Some(new))
      {
         refuse!("no {kind} {} in the battle manifest's {list}", repr_text(new));
      }

      if self.has_logic(kind, new)? {
         refuse!("{kind} {} already has logic", repr_text(new));
      }

      if let Some(own) = owner.get_mut("owner") {
         own.set("name", new);
      }

      let text = source.with_owner(index, Some(&owner_text(&owner)?));
      write_source(&source.document, &text, label)
   }

   /// The source a new owner of a kind goes in: one with owners like it, one named after them, or the first.
   fn source_for(&self, kind: &str) -> Outcome<Option<String>> {
      for source in self.shared_sources()? {
         if source.owners.iter().any(|(owner, _)| owner_name(owner).0 == kind) {
            return Ok(Some(source.relative.clone()));
         }
      }

      let effects = self.effects();
      let wanted = owner_list(kind).unwrap_or(GLOBAL_SOURCE);
      let is_named = |file: &&String| Path::new(file).file_stem().is_some_and(|stem| stem == wanted);
      Ok(effects.keys().find(is_named).or(effects.keys().next()).cloned())
   }

   /// Adds an owner without handlers, to a source or where its kind belongs. Gives the source.
   pub fn add_owner(&self, kind: &str, name: &str, file: Option<&str>, label: &str) -> Outcome<String> {
      check_owner_kind(kind)?;

      match owner_list(kind) {
         None if name.trim().is_empty() => refuse!("a global rule needs a name"),
         Some(list)
            if !self
               .list(list)
               .iter()
               .any(|entry| entry.text("name") == Some(name)) =>
         {
            refuse!("no {kind} {} in the battle manifest's {list}", repr_text(name))
         }
         _ => {}
      }

      if self.has_logic(kind, name)? {
         let file = self.owner_file(&owner_reference(kind, name))?;
         refuse!("{kind} {} already has logic (in {file})", repr_text(name));
      }

      let file = match file {
         Some(file) => Some(file.to_string()),
         None => self.source_for(kind)?,
      };
      group(|| {
         let file = match file {
            Some(file) => file,
            None => {
               let list = owner_list(kind).unwrap_or(GLOBAL_SOURCE);
               let file = format!("{SOURCE_FOLDER}/{list}{SOURCE_SUFFIX}");
               self.step(label, || self.add_effect_source(&file))?;
               file
            }
         };
         let source = self.effect_source(&file)?;
         let owner = Json::object([
            (
               "owner",
               Json::object([("kind", kind.into()), ("name", name.into())]),
            ),
            ("handlers", Json::Array(Vec::new())),
         ]);
         let (text, block) = (source.source_text(), owner_text(&owner)?);
         let text = match text.trim() {
            "" => format!("{block}\n"),
            _ => format!("{}\n\n{block}\n", text.trim_end_matches('\n')),
         };
         write_source(&source, &text, label)?;
         Ok(file)
      })
   }
}

/// The tree of an owner's point handler, from the code after its point.
pub(super) fn point_handler(kind: &str, name: &str, point: &str, code: &str) -> Outcome<Json> {
   let quoted = json::format_flat(&name.into());
   let source = format!("{kind} {quoted} {{\n   point {point} {code}\n}}\n");
   let tree = parse(&source, "").map_err(SourceError::into_refusal)?;
   let handler = tree
      .entries("owners")
      .first()
      .and_then(|owner| owner.entries("handlers").first());

   match handler {
      Some(handler) => Ok(without_positions(handler)),
      None => refuse!("a point handler names a point"),
   }
}

/// A point handler's code without the point it is for.
pub(super) fn handler_code(handler: &Json) -> Outcome<String> {
   let mut formatter = Formatter::default();
   formatter.handler(handler, 0).map_err(SourceError::into_refusal)?;
   let head = format!("point {} ", handler.text("point").unwrap_or_default());
   let text = formatter.lines.join("\n");
   Ok(text.strip_prefix(&head).map_or(text.clone(), str::to_string))
}
