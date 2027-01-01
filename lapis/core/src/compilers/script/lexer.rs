//! Splits script sources into tokens.

use std::rc::Rc;

use super::diagnostics::{Place, ScriptError};
use super::language::Language;
use crate::json::repr_text;

/// Symbols of two characters.
const LONG_SYMBOLS: [&str; 15] = [
   "->", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "|=", "&=", "&&", "||", "..",
];

/// Symbols of one character.
const SHORT_SYMBOLS: &str = "{}()[];,:=<>!";

/// Characters a reference's name may have besides letters, digits and underscores.
const REFERENCE_MARKS: &str = ".'-";

/// What a token is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
   /// Text in quotes; the token holds its value.
   Text,
   /// An asset, as "namespace:NAME".
   Reference,
   /// A whole number.
   Number,
   /// A word.
   Name,
   /// Punctuation or an operator.
   Symbol,
   /// The end of the source.
   End,
}

/// One token with its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
   /// What it is.
   pub kind: TokenKind,
   /// Its text; of a text in quotes the value.
   pub text: String,
   /// The line, counted from 1.
   pub line: usize,
   /// The column, counted from 1.
   pub column: usize,
   /// Its first character's place in the source, counted in characters.
   pub start: usize,
   /// Its characters in the source.
   pub length: usize,
}

struct Lexer<'a> {
   language: &'a Language,
   source: Vec<char>,
   file: Rc<str>,
   at: usize,
   line: usize,
   line_start: usize,
}

/// Splits a source into tokens; the last one marks the end.
pub fn tokenize(text: &str, file: &Rc<str>, language: &Language) -> Result<Vec<Token>, ScriptError> {
   let mut lexer = Lexer {
      language,
      source: text.chars().collect(),
      file: file.clone(),
      at: 0,
      line: 1,
      line_start: 0,
   };
   let mut tokens = Vec::new();

   while lexer.at < lexer.source.len() {
      tokens.extend(lexer.next()?);
   }

   tokens.push(lexer.token(TokenKind::End, String::new(), lexer.at));
   Ok(tokens)
}

impl Lexer<'_> {
   fn peek(&self, at: usize) -> Option<char> {
      self.source.get(at).copied()
   }

   fn text(&self, start: usize, end: usize) -> String {
      self.source[start..end].iter().collect()
   }

   fn place(&self) -> Place {
      Place {
         file: self.file.clone(),
         line: self.line,
         column: self.at - self.line_start + 1,
      }
   }

   fn token(&self, kind: TokenKind, text: String, end: usize) -> Token {
      Token {
         kind,
         text,
         line: self.line,
         column: self.at - self.line_start + 1,
         start: self.at,
         length: end - self.at,
      }
   }

   /// Where a run of characters ends.
   fn run(&self, start: usize, fits: impl Fn(char) -> bool) -> usize {
      let length = self.source[start..].iter().take_while(|&&c| fits(c)).count();
      start + length
   }

   /// Reads what stands next: a token, or nothing for a space or a comment.
   fn next(&mut self) -> Result<Option<Token>, ScriptError> {
      let start = self.at;
      let first = self.source[start];
      let mut found = None;

      let end = if is_space(first) {
         self.run(start, is_space)
      } else if first == '/' && self.peek(start + 1) == Some('/') {
         self.run(start, |c| c != '\n')
      } else if let Some(end) = self.block_comment_end(start) {
         end
      } else if let Some(end) = self.text_end(start) {
         let value = self.unescape(start + 1, end - 1)?;
         found = Some(self.token(TokenKind::Text, value, end));
         end
      } else if let Some((name_end, end)) = self.reference_end(start) {
         let name_space = self.text(start, name_end);
         let name = if self.source[name_end + 1] == '"' {
            self.unescape(name_end + 2, end - 1)?
         } else {
            self.text(name_end + 1, end)
         };
         found = Some(self.token(TokenKind::Reference, format!("{name_space}:{name}"), end));
         end
      } else if let Some((kind, end)) = self.plain_end(start) {
         found = Some(self.token(kind, self.text(start, end), end));
         end
      } else {
         let shown = repr_text(&first.to_string());
         return Err(ScriptError::at(
            &self.place(),
            format!("unexpected character {shown}"),
         ));
      };

      self.pass(end);
      Ok(found)
   }

   /// Goes on after what was read, counting its lines.
   fn pass(&mut self, end: usize) {
      for at in self.at..end {
         if self.source[at] == '\n' {
            self.line += 1;
            self.line_start = at + 1;
         }
      }

      self.at = end;
   }

   fn block_comment_end(&self, start: usize) -> Option<usize> {
      if self.source[start] != '/' || self.peek(start + 1) != Some('*') {
         return None;
      }

      let inside = start + 2;
      let closing = self
         .source
         .get(inside..)?
         .windows(2)
         .position(|pair| pair == ['*', '/'])?;
      Some(inside + closing + 2)
   }

   /// The end of a text in quotes that starts here, on one line.
   fn text_end(&self, start: usize) -> Option<usize> {
      if self.peek(start) != Some('"') {
         return None;
      }

      let mut at = start + 1;

      loop {
         match self.peek(at)? {
            '"' => return Some(at + 1),
            '\n' => return None,
            '\\' => {
               self.peek(at + 1)?;
               at += 2;
            }
            _ => at += 1,
         }
      }
   }

   /// The ends of the namespace and of the whole reference that starts here. The language's words are neither, so
   /// `x:u8` and `top:goto top;` still read as a declaration and a label.
   fn reference_end(&self, start: usize) -> Option<(usize, usize)> {
      if !is_name_start(self.source[start]) {
         return None;
      }

      let name_end = self.run(start, is_name_part);

      if self.peek(name_end) != Some(':') || self.language.is_keyword(&self.text(start, name_end)) {
         return None;
      }

      let rest = name_end + 1;

      if let Some(end) = self.text_end(rest) {
         return Some((name_end, end));
      }

      if !self.peek(rest).is_some_and(is_name_part) {
         return None;
      }

      let end = self.run(rest, |c| is_name_part(c) || REFERENCE_MARKS.contains(c));
      let is_word = self.language.is_keyword(&self.text(rest, end));
      (!is_word).then_some((name_end, end))
   }

   /// The kind and the end of a number, a word or a symbol.
   fn plain_end(&self, start: usize) -> Option<(TokenKind, usize)> {
      let first = self.source[start];
      let digits = start + usize::from(first == '-');

      if self.peek(digits).is_some_and(|c| c.is_ascii_digit()) {
         let has_prefix = self.source[digits] == '0' && matches!(self.peek(digits + 1), Some('x' | 'X'));

         if has_prefix && self.peek(digits + 2).is_some_and(|c| c.is_ascii_hexdigit()) {
            return Some((TokenKind::Number, self.run(digits + 2, |c| c.is_ascii_hexdigit())));
         }

         return Some((TokenKind::Number, self.run(digits, |c| c.is_ascii_digit())));
      }

      if is_name_start(first) {
         return Some((TokenKind::Name, self.run(start, is_name_part)));
      }

      if let Some(second) = self.peek(start + 1) {
         let pair: String = [first, second].iter().collect();

         if LONG_SYMBOLS.contains(&pair.as_str()) {
            return Some((TokenKind::Symbol, start + 2));
         }
      }

      SHORT_SYMBOLS
         .contains(first)
         .then_some((TokenKind::Symbol, start + 1))
   }

   /// The value of the characters between two quotes.
   fn unescape(&self, start: usize, end: usize) -> Result<String, ScriptError> {
      let mut value = String::new();
      let mut characters = self.source[start..end].iter();

      while let Some(&c) = characters.next() {
         if c != '\\' {
            value.push(c);
            continue;
         }

         match characters.next() {
            Some('n') => value.push('\n'),
            Some(&escaped @ ('"' | '\\')) => value.push(escaped),
            Some(unknown) => {
               let message = format!("unknown escape \\{unknown} in a string");
               return Err(ScriptError::at(&self.place(), message));
            }
            None => {}
         }
      }

      Ok(value)
   }
}

fn is_space(c: char) -> bool {
   matches!(c, ' ' | '\t' | '\r' | '\n')
}

fn is_name_start(c: char) -> bool {
   c.is_ascii_alphabetic() || c == '_'
}

fn is_name_part(c: char) -> bool {
   c.is_ascii_alphanumeric() || c == '_'
}
