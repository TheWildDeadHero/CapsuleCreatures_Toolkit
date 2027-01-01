//! Reads a script source into its tree.

mod declarations;
mod game_statements;
mod operands;
mod port_statements;
mod statements;

use std::rc::Rc;

use super::diagnostics::{Place, ScriptError};
use super::language::{Language, Word};
use super::lexer::{Token, TokenKind, tokenize};
use super::tree::Declaration;
use crate::json::repr_text;
use crate::python_text::whole_number;

pub(super) use game_statements::ENCOUNTER_TEXTS;

/// What stands for the end of a source in messages.
const END_OF_FILE: &str = "end of file";

/// Base of a number after its "0x".
const HEX: u32 = 16;

/// Base of any other number.
const DECIMAL: u32 = 10;

/// What reading gives: a part of the tree, or the first error.
type Parsed<T> = Result<T, ScriptError>;

/// A source as a tree.
#[derive(Clone, Debug)]
pub struct ParsedSource {
   /// The source's name.
   pub file: Rc<str>,
   /// Its declarations.
   pub declarations: Vec<Declaration>,
   /// Whether a script in it sets the darkness (the compiler then keeps a variable for it).
   pub sets_darkness: bool,
}

/// Reads a source.
pub fn parse_source(text: &str, file: &str, language: &Language) -> Parsed<ParsedSource> {
   let file: Rc<str> = file.into();
   let mut parser = Parser {
      tokens: tokenize(text, &file, language)?,
      language,
      file,
      at: 0,
      sets_darkness: false,
   };
   let mut declarations = Vec::new();

   while parser.peek().kind != TokenKind::End {
      declarations.push(parser.declaration()?);
   }

   Ok(ParsedSource {
      file: parser.file,
      declarations,
      sets_darkness: parser.sets_darkness,
   })
}

/// The value of a number token: decimal, leading zeros allowed, or "0x" and hexadecimal digits. Numbers beyond 64 bits
/// count as the largest one: every use of a number is checked against smaller limits.
fn token_value(text: &str) -> i64 {
   let base = if text.to_ascii_lowercase().contains('x') {
      HEX
   } else {
      DECIMAL
   };
   let value = whole_number(text, base).unwrap_or(i128::MAX);
   value.clamp(i128::from(-i64::MAX), i128::from(i64::MAX)) as i64
}

struct Parser<'a> {
   language: &'a Language,
   file: Rc<str>,
   tokens: Vec<Token>,
   at: usize,
   sets_darkness: bool,
}

/// A token's text for a message.
fn shown(token: &Token) -> String {
   repr_text(if token.text.is_empty() {
      END_OF_FILE
   } else {
      &token.text
   })
}

impl Parser<'_> {
   /// A token without taking it; past the end it is the last one.
   fn look(&self, ahead: usize) -> &Token {
      let last = self.tokens.len() - 1;
      &self.tokens[(self.at + ahead).min(last)]
   }

   fn peek(&self) -> &Token {
      self.look(0)
   }

   fn place_of(&self, token: &Token) -> Place {
      Place {
         file: self.file.clone(),
         line: token.line,
         column: token.column,
      }
   }

   /// The place of the next token.
   fn place(&self) -> Place {
      self.place_of(self.peek())
   }

   /// An error at the next token.
   fn error<T>(&self, message: impl Into<String>) -> Parsed<T> {
      Err(ScriptError::at(&self.place(), message))
   }

   /// An error at a place.
   fn error_at<T>(&self, place: &Place, message: impl Into<String>) -> Parsed<T> {
      Err(ScriptError::at(place, message))
   }

   fn take(&mut self) -> Token {
      let token = self.peek().clone();
      self.at += 1;
      token
   }

   /// Whether the next token is a word or symbol.
   fn is_at(&self, text: &str) -> bool {
      let token = self.peek();
      token.text == text && matches!(token.kind, TokenKind::Name | TokenKind::Symbol)
   }

   /// Takes the next token if it is a word or symbol.
   fn accept(&mut self, text: &str) -> bool {
      let found = self.is_at(text);
      self.at += usize::from(found);
      found
   }

   fn expect(&mut self, text: &str) -> Parsed<()> {
      if self.accept(text) {
         return Ok(());
      }

      self.error(format!("expected '{text}', found {}", shown(self.peek())))
   }

   /// Takes a name that is no word of the language.
   fn name(&mut self, what: &str) -> Parsed<String> {
      let token = self.peek();

      if token.kind != TokenKind::Name || self.language.is_keyword(&token.text) {
         return self.error(format!("expected {what}, found {}", shown(token)));
      }

      Ok(self.take().text)
   }

   fn number(&mut self) -> Parsed<i64> {
      let token = self.peek();

      if token.kind != TokenKind::Number {
         return self.error(format!("expected a number, found {}", shown(token)));
      }

      Ok(token_value(&self.take().text))
   }

   /// A number and how the source writes it.
   fn written_number(&mut self) -> Parsed<(i64, String)> {
      let text = self.peek().text.clone();
      Ok((self.number()?, text))
   }

   /// Takes one of some words.
   fn one_of<S: AsRef<str>>(&mut self, allowed: &[S]) -> Parsed<Word> {
      let token = self.peek();
      let found = allowed.iter().position(|word| word.as_ref() == token.text);

      match found.and_then(|index| u8::try_from(index).ok()) {
         Some(index) => Ok(Word {
            index,
            text: self.take().text,
         }),
         None => {
            let words: Vec<&str> = allowed.iter().map(AsRef::as_ref).collect();
            self.error(format!("expected {}, found {}", words.join(", "), shown(token)))
         }
      }
   }

   /// Takes one of the words of a kind enum.
   fn kind_of(&mut self, kinds: &str) -> Parsed<Word> {
      let language = self.language;
      self.one_of(language.words(kinds))
   }

   /// Whether the next token is one of some words, whatever its kind.
   fn is_one_of(&self, words: &[&str]) -> bool {
      words.contains(&self.peek().text.as_str())
   }

   /// Things separated by commas.
   fn separated<T>(&mut self, mut read: impl FnMut(&mut Self) -> Parsed<T>) -> Parsed<Vec<T>> {
      let mut found = vec![read(self)?];

      while self.accept(",") {
         found.push(read(self)?);
      }

      Ok(found)
   }
}
