//! Finds the statements of scripts that apply and clear override sets.

use std::ops::Range;

use crate::python_text::is_space;

/// The words of a statement before the set's name.
const STATEMENT: &str = "override";
const ACTIONS: [&str; 2] = ["apply", "clear"];

fn is_word(c: char) -> bool {
   c.is_alphanumeric() || c == '_'
}

/// Whether a word starts or ends at a place.
fn is_edge(text: &str, at: usize) -> bool {
   let before = text[..at].chars().next_back().is_some_and(is_word);
   let after = text[at..].chars().next().is_some_and(is_word);
   before != after
}

/// The place after the white space at a place; nothing without some.
fn after_space(text: &str, at: usize) -> Option<usize> {
   let rest = text[at..].trim_start_matches(is_space);
   let after = text.len() - rest.len();
   (after > at).then_some(after)
}

/// The place of the set's name in a statement that starts at a place.
fn name_at(text: &str, start: usize, name: &str) -> Option<Range<usize>> {
   let action = after_space(text, start + STATEMENT.len())?;
   let word = ACTIONS.iter().find(|word| text[action..].starts_with(**word))?;
   let place = after_space(text, action + word.len())?;
   let end = place + name.len();
   let is_named = text[place..].starts_with(name) && is_edge(text, end);
   is_named.then_some(place..end)
}

/// The places of a set's name in the statements that apply or clear it.
pub fn names_in(text: &str, name: &str) -> Vec<Range<usize>> {
   let starts = text.match_indices(STATEMENT).map(|(start, _)| start);
   starts
      .filter(|start| is_edge(text, *start))
      .filter_map(|start| name_at(text, start, name))
      .collect()
}

#[cfg(test)]
mod tests {
   use super::names_in;

   #[test]
   fn finds_whole_names_only() {
      let text =
         "override apply door; override  clear\n door;\noverride apply doors;\nmy_override apply door;";
      let found: Vec<&str> = names_in(text, "door")
         .into_iter()
         .map(|place| &text[place])
         .collect();
      assert_eq!(found, ["door", "door"]);
      assert_eq!(names_in(text, "doors").len(), 1);
      assert!(names_in("override applydoor;", "door").is_empty());
   }
}
