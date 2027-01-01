//! The markup of texts in an editor: its colors, and the menu that inserts controls, placeholders, terms and glyphs.

use std::collections::HashSet;

use crate::compilers::text_encoder::GLYPH_PREFIX;
use crate::studio::form::{Element, Mark, MarkStyle, MenuItem};
use crate::texts::context::TextContext;
use crate::texts::tables::{controls, markup_names};

/// Starts the menu entry that inserts markup.
const INSERT_PREFIX: &str = "insert:";

/// Begins a term's name in markup.
const TERM_MARK: char = '@';

const UNKNOWN_TIP: &str = "the markup names no control, placeholder, term or glyph";

/// The names markup can have in a game, by what they are.
#[derive(Clone, Debug, Default)]
pub struct MarkupNames {
   controls: HashSet<String>,
   placeholders: HashSet<String>,
}

impl MarkupNames {
   /// The names of a game's texts.
   pub fn new(context: &TextContext) -> Self {
      let mut placeholders = HashSet::new();

      if let Some(field) = &context.field {
         placeholders.extend(field.codes.keys().cloned());
         let terms = field.terms.as_ref().and_then(|terms| terms.as_object());
         placeholders.extend(
            terms
               .into_iter()
               .flatten()
               .map(|(term, _)| format!("{TERM_MARK}{term}")),
         );
      }

      let mut controls: HashSet<String> = markup_names(context).into_iter().collect();
      controls.retain(|name| !placeholders.contains(name));
      Self {
         controls,
         placeholders,
      }
   }

   /// The colored parts of a text.
   pub fn marks(&self, text: &str) -> Vec<Mark> {
      let characters: Vec<char> = text.chars().collect();
      let mut marks = Vec::new();
      let mut open = None;

      for (at, character) in characters.iter().enumerate() {
         match (character, open) {
            ('{', _) => open = Some(at),
            ('}', Some(start)) => {
               let inner: String = characters[start + 1..at].iter().collect();
               let base = inner.split(':').next().unwrap_or_default();
               let is_in = |names: &HashSet<String>| names.contains(&inner) || names.contains(base);
               let (style, tip) = if is_in(&self.placeholders) {
                  (MarkStyle::Name, "")
               } else if is_in(&self.controls) {
                  (MarkStyle::Keyword, "")
               } else {
                  (MarkStyle::Problem, UNKNOWN_TIP)
               };
               marks.push(Mark {
                  start,
                  length: at + 1 - start,
                  style,
                  tip: tip.to_string(),
               });
               open = None;
            }
            ('\n', _) => open = None,
            _ => {}
         }
      }

      marks
   }
}

/// The menu that inserts markup into a text.
pub fn insert_menu(context: &TextContext, enabled: bool) -> MenuItem {
   let entry = |markup: String| MenuItem::command(format!("{INSERT_PREFIX}{markup}"), &markup, "", enabled);
   let of_controls = controls().into_iter().map(|control| {
      let markup = control.markup(&[]);
      let widths: Vec<String> = control.widths.iter().map(|width| format!("{width} B")).collect();
      let widths = if widths.is_empty() {
         String::new()
      } else {
         format!("  ({})", widths.join(", "))
      };
      let label = format!("{markup}    {}{widths}", control.description);
      MenuItem::command(format!("{INSERT_PREFIX}{markup}"), label, "", enabled)
   });
   let mut menus = vec![MenuItem::submenu("Controls", of_controls.collect())];
   let mut add = |label: &str, names: Vec<String>| {
      if !names.is_empty() {
         let items = names.into_iter().map(|name| entry(format!("{{{name}}}")));
         menus.push(MenuItem::submenu(label, items.collect()));
      }
   };

   if let Some(field) = &context.field {
      add("Placeholders", field.codes.keys().cloned().collect());
      let terms = field.terms.as_ref().and_then(|terms| terms.as_object());
      let terms = terms
         .into_iter()
         .flatten()
         .map(|(term, _)| format!("{TERM_MARK}{term}"));
      add("Terms", terms.collect());
   }

   let glyphs = context.page.names.keys();
   add(
      "Named glyphs",
      glyphs.map(|name| format!("{GLYPH_PREFIX}{name}")).collect(),
   );
   MenuItem::submenu("Insert", menus)
}

/// The same as a drop-down beside a text: choosing one gives the markup as its value.
pub fn insert_choice(context: &TextContext) -> Element {
   let menu = insert_menu(context, true);
   let groups = menu.items.iter().flat_map(|group| {
      group.items.iter().filter_map(|item| {
         let markup = inserted(&item.id)?;
         Some((markup.to_string(), item.label.clone()))
      })
   });
   let options = std::iter::once((String::new(), "Insert".to_string())).chain(groups);
   Element::choice("insert", "", "", options)
      .with_tip("Insert a control code, a placeholder, a term or a named glyph at the cursor")
}

/// The markup an entry of the menu inserts.
pub fn inserted(id: &str) -> Option<&str> {
   id.strip_prefix(INSERT_PREFIX)
}

/// A text with markup put in at a cursor, which moves behind it.
pub fn insert(text: &str, cursor: &mut usize, markup: &str) -> String {
   let at = (*cursor).min(text.chars().count());
   *cursor = at + markup.chars().count();
   text
      .chars()
      .take(at)
      .chain(markup.chars())
      .chain(text.chars().skip(at))
      .collect()
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn inserts_at_the_cursor() {
      let mut cursor = 1;
      assert_eq!(insert("añb", &mut cursor, "{X}"), "a{X}ñb");
      assert_eq!(cursor, 4);
   }

   #[test]
   fn marks_what_names_nothing() {
      let marks = MarkupNames::default().marks("a {{WHAT:1} {no\n}");
      assert_eq!(marks.len(), 1);
      assert_eq!((marks[0].start, marks[0].length), (3, 8));
   }
}
