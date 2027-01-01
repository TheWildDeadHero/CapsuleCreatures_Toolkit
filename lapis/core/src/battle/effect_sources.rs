//! The effect sources of a battle as texts with their owners in them.

use std::collections::HashMap;
use std::rc::Rc;

use super::project::BattleProject;
use crate::compilers::effects::hooks::OWNER_KINDS;
use crate::compilers::effects::{
   SourceError, Token, TokenKind, format, owner_key, parse_with_positions, tokenize, without_positions,
};
use crate::documents::{DocumentRef, SOURCE_TEXT_KEY};
use crate::error::Outcome;
use crate::json::Json;

/// Where an owner is in its source, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnerSpan {
   /// Its first byte.
   pub start: usize,
   /// The byte after its closing brace.
   pub end: usize,
   /// The line it starts in, from 1.
   pub line: i64,
}

/// An effect source, parsed.
#[derive(Clone)]
pub struct ParsedSource {
   /// Its path from the battle.
   pub relative: String,
   /// Its document.
   pub document: DocumentRef,
   /// Its text.
   pub text: String,
   /// The trees of its owners, with their places in the text.
   pub owners: Vec<(Json, OwnerSpan)>,
}

/// Turns the places of tokens into bytes of the text.
struct Offsets<'a> {
   lines: Vec<&'a str>,
   starts: Vec<usize>,
}

impl<'a> Offsets<'a> {
   fn new(text: &'a str) -> Self {
      let lines: Vec<&str> = text.split('\n').collect();
      let starts = lines
         .iter()
         .scan(0, |next, line| {
            let start = *next;
            *next += line.len() + 1;
            Some(start)
         })
         .collect();
      Self { lines, starts }
   }

   fn of(&self, token: &Token) -> usize {
      let line = usize::try_from(token.line - 1).unwrap_or(0);
      let column = usize::try_from(token.column - 1).unwrap_or(0);
      let Some(text) = self.lines.get(line) else {
         return 0;
      };
      let inside = text.char_indices().nth(column).map_or(text.len(), |(at, _)| at);
      self.starts[line] + inside
   }
}

fn is_symbol(token: &Token, symbol: &str) -> bool {
   token.kind == TokenKind::Symbol && token.text == symbol
}

/// Where the owners of a source are.
fn owner_spans(text: &str, file: &str) -> Result<Vec<OwnerSpan>, SourceError> {
   let tokens = tokenize(text, file)?;
   let offsets = Offsets::new(text);
   let mut spans = Vec::new();
   let mut start = None;
   let mut depth = 0_usize;

   for (index, token) in tokens.iter().enumerate() {
      let begins_owner = depth == 0
         && start.is_none()
         && token.kind == TokenKind::Name
         && OWNER_KINDS.iter().any(|(kind, _)| *kind == token.text)
         && tokens
            .get(index + 1)
            .is_some_and(|name| name.kind == TokenKind::Text)
         && tokens.get(index + 2).is_some_and(|brace| is_symbol(brace, "{"));

      if begins_owner {
         start = Some((offsets.of(token), token.line));
      } else if is_symbol(token, "{") {
         depth += 1;
      } else if is_symbol(token, "}") {
         depth = depth.saturating_sub(1);

         if depth == 0
            && let Some((start, line)) = start.take()
         {
            let end = offsets.of(token) + 1;
            spans.push(OwnerSpan { start, end, line });
         }
      }
   }

   Ok(spans)
}

/// What reading a source gives.
type ParseResult = Result<Rc<ParsedSource>, SourceError>;

/// What reading the sources gave last, with the text each was read from.
pub(super) type ParsedTexts = HashMap<String, (String, ParseResult)>;

/// Parses a source.
fn parse(relative: &str, document: &DocumentRef, text: &str) -> Result<ParsedSource, SourceError> {
   let tree = parse_with_positions(text, relative)?;
   let owners = tree
      .entries("owners")
      .iter()
      .filter(|node| node.has("owner"))
      .cloned();
   let owners = owners.zip(owner_spans(text, relative)?).collect();
   Ok(ParsedSource {
      relative: relative.to_string(),
      document: document.clone(),
      text: text.to_string(),
      owners,
   })
}

/// An owner's canonical text.
pub fn owner_text(owner: &Json) -> Outcome<String> {
   let text = format(&without_positions(owner)).map_err(SourceError::into_refusal)?;
   Ok(text.trim_end_matches('\n').to_string())
}

/// The kind and the name of an owner.
pub fn owner_name(owner: &Json) -> (&str, &str) {
   owner_key(owner)
}

impl ParsedSource {
   /// The text with some owners written anew.
   pub fn with_owners_rewritten(&self, changed: impl Fn(usize) -> bool) -> Outcome<String> {
      let mut text = self.text.clone();

      for (index, (owner, span)) in self.owners.iter().enumerate().rev() {
         if changed(index) {
            text.replace_range(span.start..span.end, &owner_text(owner)?);
         }
      }

      Ok(text)
   }
}

/// Changes a source's text as a step; the same text makes none.
pub fn write_source(document: &DocumentRef, text: &str, label: &str) -> Outcome<()> {
   document.edit(label, |data| {
      data.set(SOURCE_TEXT_KEY, text);
      Ok(())
   })
}

impl BattleProject {
   /// Every effect source, parsed, to change; refused at the first mistake.
   pub fn parsed_sources(&self) -> Outcome<Vec<ParsedSource>> {
      let shared = self.shared_sources()?;
      Ok(shared.iter().map(|source| ParsedSource::clone(source)).collect())
   }

   /// Every effect source, parsed; refused at the first mistake.
   pub fn shared_sources(&self) -> Outcome<Vec<Rc<ParsedSource>>> {
      let effects = self.effects();
      let parsed = effects.keys().map(|relative| self.shared_source(relative));
      parsed.collect()
   }

   /// An effect source, parsed.
   pub fn shared_source(&self, relative: &str) -> Outcome<Rc<ParsedSource>> {
      self.parsed(relative)?.map_err(SourceError::into_refusal)
   }

   /// What stops a source from being read, if something does.
   pub fn source_problem(&self, relative: &str) -> Outcome<Option<SourceError>> {
      Ok(self.parsed(relative)?.err())
   }

   /// A source's tree or its mistake, kept as long as its text stays the same.
   fn parsed(&self, relative: &str) -> Outcome<ParseResult> {
      let document = self.effect_source(relative)?;
      let text = document.source_text();
      let known = self.parsed.borrow().get(relative).cloned();

      if let Some((_, result)) = known.filter(|(known, _)| *known == text) {
         return Ok(result);
      }

      let result = parse(relative, &document, &text).map(Rc::new);
      self
         .parsed
         .borrow_mut()
         .insert(relative.to_string(), (text, result.clone()));
      Ok(result)
   }

   /// Writes a source's text as given; it need not be right.
   pub fn set_source_text(&self, relative: &str, text: &str, label: &str) -> Outcome<()> {
      write_source(&self.effect_source(relative)?, text, label)
   }

   /// A source's text in the usual form.
   pub fn canonical_source(&self, relative: &str) -> Outcome<String> {
      let source = self.shared_source(relative)?;
      let tree = parse_with_positions(&source.text, relative).map_err(SourceError::into_refusal)?;
      format(&without_positions(&tree)).map_err(SourceError::into_refusal)
   }

   /// The sources whose text is not in the usual form, with that form; `writes` puts them in it.
   pub fn format_sources(&self, writes: bool, label: &str) -> Outcome<Vec<(String, String)>> {
      let mut changed = Vec::new();

      for source in self.shared_sources()? {
         let text = self.canonical_source(&source.relative)?;

         if text == source.text {
            continue;
         }

         if writes {
            write_source(&source.document, &text, label)?;
         }

         changed.push((source.relative.clone(), text));
      }

      Ok(changed)
   }
}
