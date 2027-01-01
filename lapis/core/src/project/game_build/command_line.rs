//! Command lines as a shell reads and writes them.

use crate::error::Outcome;
use crate::refuse;

/// Characters that need no quotes, besides letters and digits.
const SAFE: &str = "_@%+=:,./-";

/// Characters a backslash in double quotes escapes.
const ESCAPED_IN_QUOTES: [char; 2] = ['"', '\\'];

/// A word as a shell needs it.
pub fn quoted(word: &str) -> String {
   let is_safe = |c: char| c.is_ascii_alphanumeric() || SAFE.contains(c);

   if !word.is_empty() && word.chars().all(is_safe) {
      return word.to_string();
   }

   format!("'{}'", word.replace('\'', "'\"'\"'"))
}

/// Words as one command line.
pub fn joined<T: AsRef<str>>(words: &[T]) -> String {
   let words: Vec<String> = words.iter().map(|word| quoted(word.as_ref())).collect();
   words.join(" ")
}

/// The words of a command line.
pub fn split(line: &str) -> Outcome<Vec<String>> {
   let mut words = Vec::new();
   let mut word: Option<String> = None;
   let mut letters = line.chars();

   while let Some(letter) = letters.next() {
      match letter {
         ' ' | '\t' | '\r' | '\n' => words.extend(word.take()),
         '\\' => match letters.next() {
            Some(next) => word.get_or_insert_default().push(next),
            None => refuse!("No escaped character"),
         },
         '\'' | '"' => {
            let word = word.get_or_insert_default();

            loop {
               match letters.next() {
                  None => refuse!("No closing quotation"),
                  Some(end) if end == letter => break,
                  Some('\\') if letter == '"' => match letters.next() {
                     None => refuse!("No escaped character"),
                     Some(next) => {
                        if !ESCAPED_IN_QUOTES.contains(&next) {
                           word.push('\\');
                        }

                        word.push(next);
                     }
                  },
                  Some(inside) => word.push(inside),
               }
            }
         }
         letter => word.get_or_insert_default().push(letter),
      }
   }

   words.extend(word);
   Ok(words)
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn splits_and_joins() {
      let words = split(r#"mgba -C "a \"b\" \n" 'c d'\ e ''"#).expect("a command line");
      assert_eq!(words, ["mgba", "-C", "a \"b\" \\n", "c d e", ""]);
      assert_eq!(joined(&["a", "b c", "", "it's"]), r#"a 'b c' '' 'it'"'"'s'"#);
      assert!(split("a 'b").is_err());
   }
}
