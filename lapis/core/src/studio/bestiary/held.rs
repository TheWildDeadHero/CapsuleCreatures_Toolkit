//! The Held items tab: what a creature of an entry's species may hold when nobody owns it. It is only shown: the items
//! are the battle data's.

use super::source::{Part, Source, entry_rows, keep_or_first};
use crate::bestiary::{Bestiary, DEFAULT_HELD_ITEMS, HELD_ITEMS_KIND, HeldItem};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::worlds::LIST_WIDTH;

const TEXT: &str = "Unowned held items: what a creature of the entry's species holds when met without an owner (the \
                    battle data's species, Held items (unowned))";

/// The Held items tab.
#[derive(Default)]
pub struct Held {
   chosen: String,
}

impl Held {
   fn note(&self, bestiary: &Bestiary, items: Option<&Vec<HeldItem>>) -> String {
      match items {
         _ if self.chosen.is_empty() => String::new(),
         _ if bestiary.held_items_name().is_none() => format!(
            "The bestiary declares no held items function (Add held items function above the tabs, or `bestiary \
             PROJECT function add {DEFAULT_HELD_ITEMS} --kind {HELD_ITEMS_KIND}`)."
         ),
         None => format!("Not computed: {}", bestiary.error().unwrap_or_default()),
         Some(items) if items.is_empty() => {
            "The entry's species lists no unowned held items (or it has no species).".to_string()
         }
         Some(_) => String::new(),
      }
   }
}

impl Part for Held {
   fn id(&self) -> &'static str {
      "held_items"
   }

   fn title(&self) -> &'static str {
      "Held items"
   }

   fn form(&self, _source: &Source, bestiary: &Bestiary) -> Element {
      let items = bestiary.held_items(&self.chosen).ok().flatten();
      let row = |(at, item): (usize, &HeldItem)| {
         let share = format!("{} of {}", item.share, item.outcomes);
         Row::new(at.to_string(), [item.item.clone(), item.chance.clone(), share])
      };
      let rows = items.iter().flatten().enumerate().map(row).collect();
      let columns = ["Item", "Chance", "Share of the draw"].map(|title| (title, CellForm::Text));
      let list = vec![
         Element::text("entries_label", "Entries"),
         entry_rows("held_entries", &self.chosen, bestiary),
      ];
      let detail = vec![
         Element::text("held_text", TEXT),
         Element::table("held", "", columns, rows).growing(),
         Element::text("note", self.note(bestiary, items.as_ref())),
      ];
      Element::group(
         Kind::Split,
         "held_page",
         vec![
            Element::group(Kind::Column, "held_list", list).wide(LIST_WIDTH),
            Element::group(Kind::Column, "held_detail", detail).growing(),
         ],
      )
   }

   fn input(&mut self, _source: &mut Source, id: &str, input: Input) {
      if let Some(key) = input.text().filter(|_| id == "held_entries") {
         self.chosen = key.to_string();
      }
   }

   fn refresh(&mut self, _source: &Source, bestiary: &Bestiary) {
      keep_or_first(&mut self.chosen, &bestiary.entry_keys());
   }
}
