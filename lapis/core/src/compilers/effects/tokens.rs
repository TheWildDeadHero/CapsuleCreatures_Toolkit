//! The words of an effect source.

use super::messages::SourceError;
use crate::json::repr_text;

/// Symbols of two characters.
const DOUBLE_SYMBOLS: [&str; 8] = ["<<", ">>", "==", "!=", "<=", ">=", "+=", "-="];

/// Symbols of one character.
const SINGLE_SYMBOLS: &str = "{}()[];,.=<>+-*/%";

/// Base of numbers written with `0x`.
const HEX: u32 = 16;

/// What a token is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
   /// `# ...`; its text comes without the `#`.
   Comment,
   /// A text in quotes; its text comes without them and with its escapes read.
   Text,
   /// A number with a fraction.
   Decimal,
   /// A whole number.
   Number,
   /// A word.
   Name,
   /// An operator or bracket.
   Symbol,
   /// The end of the source.
   End,
}

/// A token of an effect source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
   /// What it is.
   pub kind: TokenKind,
   /// Its text.
   pub text: String,
   /// The line, from 1.
   pub line: i64,
   /// The column, from 1, in characters.
   pub column: i64,
   /// For a comment, whether something stands before it on its line.
   pub is_trailing: bool,
}

/// How many of the first characters fit a rule.
fn count(text: &[char], fits: impl Fn(char) -> bool) -> usize {
   text.iter().take_while(|&&c| fits(c)).count()
}

/// The length of the text in quotes a slice begins with, quotes included.
fn quoted_length(text: &[char]) -> Option<usize> {
   let mut at = 1;

   loop {
      match text.get(at)? {
         '"' => return Some(at + 1),
         '\n' => return None,
         '\\' if *text.get(at + 1)? == '\n' => return None,
         '\\' => at += 2,
         _ => at += 1,
      }
   }
}

/// The length and kind of the number a slice begins with.
fn number(text: &[char]) -> (usize, TokenKind) {
   let is_digit = |c: char| c.is_ascii_digit();

   if text[0] == '0' && matches!(text.get(1), Some('x' | 'X')) {
      let digits = count(&text[2..], |c| c.is_ascii_hexdigit());

      if digits > 0 {
         return (2 + digits, TokenKind::Number);
      }
   }

   let whole = count(text, is_digit);

   if text.get(whole) == Some(&'.') {
      let fraction = count(&text[whole + 1..], is_digit);

      if fraction > 0 {
         return (whole + 1 + fraction, TokenKind::Decimal);
      }
   }

   (whole, TokenKind::Number)
}

/// Reads the escapes of a text.
fn unescape(body: &[char]) -> Result<String, String> {
   let mut out = String::new();
   let mut characters = body.iter();

   while let Some(&c) = characters.next() {
      if c != '\\' {
         out.push(c);
         continue;
      }

      match characters.next() {
         Some('n') => out.push('\n'),
         Some(&escaped @ ('"' | '\\')) => out.push(escaped),
         other => {
            let shown = other.map(char::to_string).unwrap_or_default();
            return Err(format!("unknown escape \\{shown} in a string"));
         }
      }
   }

   Ok(out)
}

/// The tokens of a source, with an end after the last.
pub fn tokenize(text: &str, file: &str) -> Result<Vec<Token>, SourceError> {
   let characters: Vec<char> = text.chars().collect();
   let mut found = Vec::new();
   let (mut at, mut line, mut line_start, mut last_line) = (0, 1_i64, 0, 0);

   while at < characters.len() {
      let rest = &characters[at..];
      let column = (at - line_start + 1) as i64;
      let error = |message: String| SourceError {
         message,
         file: file.to_string(),
         line,
         column,
      };
      let mut push = |kind, text: String, is_trailing| {
         found.push(Token {
            kind,
            text,
            line,
            column,
            is_trailing,
         });
      };
      let taken = |length: usize| rest[..length].iter().collect::<String>();
      let length = match rest[0] {
         '\n' => {
            line += 1;
            line_start = at + 1;
            at += 1;
            continue;
         }
         ' ' | '\t' | '\r' => 1,
         '#' => {
            let length = count(rest, |c| c != '\n');
            let body = taken(length);
            let body = body[1..].strip_prefix(' ').unwrap_or(&body[1..]);
            let body = body.trim_end_matches(crate::python_text::is_space);
            push(TokenKind::Comment, body.to_string(), last_line == line);
            length
         }
         '"' if quoted_length(rest).is_some() => {
            let length = quoted_length(rest).unwrap_or_default();
            let body = unescape(&rest[1..length - 1]).map_err(error)?;
            push(TokenKind::Text, body, false);
            last_line = line;
            length
         }
         c => {
            let pair: String = rest.iter().take(2).collect();
            let (length, kind) = if c.is_ascii_digit() {
               number(rest)
            } else if c.is_ascii_alphabetic() || c == '_' {
               let length = count(rest, |c| c.is_ascii_alphanumeric() || c == '_');
               (length, TokenKind::Name)
            } else if DOUBLE_SYMBOLS.contains(&pair.as_str()) {
               (2, TokenKind::Symbol)
            } else if SINGLE_SYMBOLS.contains(c) {
               (1, TokenKind::Symbol)
            } else {
               let shown = repr_text(&c.to_string());
               return Err(error(format!("unexpected character {shown}")));
            };
            push(kind, taken(length), false);
            last_line = line;
            length
         }
      };
      at += length;
   }

   found.push(Token {
      kind: TokenKind::End,
      text: String::new(),
      line,
      column: (at - line_start + 1) as i64,
      is_trailing: false,
   });
   Ok(found)
}

/// The value of a number's token. One too large for any logic gives the largest value.
pub(super) fn number_value(text: &str) -> i64 {
   match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
      Some(digits) => i64::from_str_radix(digits, HEX),
      None => text.parse(),
   }
   .unwrap_or(i64::MAX)
}
