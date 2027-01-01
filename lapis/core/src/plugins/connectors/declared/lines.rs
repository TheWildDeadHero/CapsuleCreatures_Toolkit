//! A Python file cut into words and lines, each line with the block below it.

/// A word of Python.
#[derive(Clone, Debug, PartialEq)]
pub enum Word {
   /// A name or a keyword.
   Name(String),
   /// A whole number.
   Whole(i64),
   /// A number with a fraction or an exponent.
   Decimal(f64),
   /// A text.
   Text(String),
   /// A text with values in braces, as written between its quotes.
   Filled(String),
   /// An operator or a bracket.
   Sign(&'static str),
}

/// A line that ends where Python's statement does, with the lines indented below it.
#[derive(Clone, Debug, Default)]
pub struct Line {
   /// Its words.
   pub words: Vec<Word>,
   /// The block below it.
   pub block: Vec<Line>,
}

/// The signs, longer ones first.
const SIGNS: [&str; 40] = [
   "**=", "//=", ">>=", "<<=", "...", "**", "//", "->", ":=", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=",
   "%=", "|=", "&=", "^=", "<<", ">>", "(", ")", "[", "]", "{", "}", ",", ":", ".", "=", "+", "-", "*", "/",
   "%", "<", ">",
];

/// Signs that only stand in code that is not read here.
const OTHER_SIGNS: [&str; 6] = ["|", "&", "^", "~", "@", ";"];

/// What starts a text of three lines or more.
const LONG_QUOTES: [&str; 2] = ["\"\"\"", "'''"];

/// The width a tab counts as.
const TAB_WIDTH: usize = 8;

/// The rest of a file while its words are read.
struct Reader<'a> {
   rest: &'a str,
}

/// The character a backslash and a letter mean.
fn escaped(letter: char) -> Option<char> {
   match letter {
      'n' => Some('\n'),
      't' => Some('\t'),
      'r' => Some('\r'),
      '0' => Some('\0'),
      '\\' | '\'' | '"' => Some(letter),
      _ => None,
   }
}

impl Reader<'_> {
   fn take(&mut self, bytes: usize) -> &str {
      let (taken, rest) = self.rest.split_at(bytes);
      self.rest = rest;
      taken
   }

   /// A text after its prefix.
   fn text(&mut self, is_raw: bool) -> Option<String> {
      let long = LONG_QUOTES.iter().find(|quote| self.rest.starts_with(**quote));
      let quote = long.map_or(&self.rest[..1], |quote| quote).to_string();
      self.take(quote.len());
      let mut text = String::new();

      loop {
         if self.rest.starts_with(&quote) {
            self.take(quote.len());
            return Some(text);
         }

         let letter = self.rest.chars().next()?;
         self.take(letter.len_utf8());

         match letter {
            '\n' if long.is_none() => return None,
            '\\' => {
               let next = self.rest.chars().next()?;
               self.take(next.len_utf8());

               match (is_raw, next) {
                  (true, _) => text.extend([letter, next]),
                  (false, '\n') => {}
                  (false, _) => text.push(escaped(next)?),
               }
            }
            _ => text.push(letter),
         }
      }
   }

   fn number(&mut self) -> Option<Word> {
      let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.';
      let end = self.rest.find(|c| !is_part(c)).unwrap_or(self.rest.len());
      let text = self.take(end).replace('_', "");

      if let Some(digits) = text.strip_prefix("0x") {
         return i64::from_str_radix(digits, 16).ok().map(Word::Whole);
      }

      match text.parse::<i64>() {
         Ok(number) => Some(Word::Whole(number)),
         Err(_) => text.parse().ok().map(Word::Decimal),
      }
   }

   fn word(&mut self) -> Option<Word> {
      let first = self.rest.chars().next()?;

      if first.is_ascii_digit() {
         return self.number();
      }

      if first == '"' || first == '\'' {
         return self.text(false).map(Word::Text);
      }

      if first.is_alphabetic() || first == '_' {
         let end = self
            .rest
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(self.rest.len());
         let name = self.take(end).to_string();

         if !self.rest.starts_with(['"', '\'']) {
            return Some(Word::Name(name));
         }

         let prefix = name.to_lowercase();
         let text = self.text(prefix.contains('r'))?;
         return match prefix.as_str() {
            "r" | "u" => Some(Word::Text(text)),
            "f" | "fr" | "rf" => Some(Word::Filled(text)),
            _ => None,
         };
      }

      let sign = SIGNS
         .iter()
         .chain(&OTHER_SIGNS)
         .find(|sign| self.rest.starts_with(**sign))?;
      self.take(sign.len());
      Some(Word::Sign(sign))
   }
}

/// The width of the space in front of a line.
fn indent_of(line: &str) -> usize {
   line
      .chars()
      .take_while(|c| *c == ' ' || *c == '\t')
      .map(|c| if c == '\t' { TAB_WIDTH } else { 1 })
      .sum()
}

/// The words of an expression inside a text.
pub fn words_of(text: &str) -> Option<Vec<Word>> {
   let mut reader = Reader { rest: text.trim() };
   let mut words = Vec::new();

   while !reader.rest.is_empty() {
      words.push(reader.word()?);
      reader.rest = reader.rest.trim_start();
   }

   Some(words)
}

/// Puts a line where its indent says.
fn place(lines: &mut Vec<Line>, indents: &[usize], line: Line) {
   match (indents.len() > 1, lines.last_mut()) {
      (true, Some(above)) => place(&mut above.block, &indents[1..], line),
      _ => lines.push(line),
   }
}

/// The lines of a file; nothing when it cannot be read as Python.
pub fn lines_of(text: &str) -> Option<Vec<Line>> {
   let text = text.replace("\r\n", "\n");
   let mut reader = Reader { rest: &text };
   let mut lines = Vec::new();
   let mut indents = vec![0];
   let mut words: Vec<Word> = Vec::new();
   let mut depth = 0_usize;

   while !reader.rest.is_empty() {
      if words.is_empty() && depth == 0 {
         let indent = indent_of(reader.rest);
         reader.rest = reader.rest.trim_start_matches([' ', '\t', '\u{c}']);

         if !reader.rest.starts_with(['#', '\n']) && !reader.rest.is_empty() {
            while indents.last().is_some_and(|own| *own > indent) {
               indents.pop();
            }

            if indents.last().is_some_and(|own| *own < indent) {
               indents.push(indent);
            }
         }
      }

      reader.rest = reader.rest.trim_start_matches([' ', '\t', '\u{c}']);

      if reader.rest.starts_with('#') {
         let end = reader.rest.find('\n').unwrap_or(reader.rest.len());
         reader.take(end);
      } else if reader.rest.starts_with("\\\n") {
         reader.take(2);
      } else if reader.rest.starts_with('\n') {
         reader.take(1);

         if depth == 0 && !words.is_empty() {
            let line = Line {
               words: std::mem::take(&mut words),
               block: Vec::new(),
            };
            place(&mut lines, &indents, line);
         }
      } else if !reader.rest.is_empty() {
         let word = reader.word()?;

         match word {
            Word::Sign("(" | "[" | "{") => depth += 1,
            Word::Sign(")" | "]" | "}") => depth = depth.checked_sub(1)?,
            _ => {}
         }

         words.push(word);
      }
   }

   if !words.is_empty() {
      let line = Line {
         words,
         block: Vec::new(),
      };
      place(&mut lines, &indents, line);
   }

   (depth == 0).then_some(lines)
}
