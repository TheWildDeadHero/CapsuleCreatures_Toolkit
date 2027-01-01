//! The Dexes tab: each dex's entries in its order.

use super::source::{Part, Source, keep_or_first, name_rows, text_of};
use crate::bestiary::{Bestiary, ItemKind};
use crate::error::Outcome;
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::Answer;
use crate::studio::worlds::{LIST_WIDTH, buttons, choice_of};

/// The questions for a name.
const ADD: &str = "dex.add";
const RENAME: &str = "dex.rename";

/// The Dexes tab.
#[derive(Default)]
pub struct Dexes {
   chosen: String,
   /// The chosen entry of the dex.
   entry: String,
   /// The entry outside the dex that is added next.
   outside: String,
}

impl Dexes {
   fn on_dex(
      &self,
      source: &mut Source,
      action: &str,
      change: impl FnOnce(&Bestiary, &str) -> Outcome<()>,
   ) -> bool {
      if self.chosen.is_empty() {
         source.explain(action, "dex");
         return false;
      }

      source
         .run(action, |bestiary| change(bestiary, &self.chosen))
         .is_some()
   }

   fn on_entry(
      &self,
      source: &mut Source,
      action: &str,
      change: impl FnOnce(&Bestiary, &str, &str) -> Outcome<()>,
   ) {
      if self.chosen.is_empty() || self.entry.is_empty() {
         source.explain(action, "dex entry");
      } else {
         source.run(action, |bestiary| change(bestiary, &self.chosen, &self.entry));
      }
   }

   fn number_every(&self, source: &mut Source, is_every: bool) {
      if self.chosen.is_empty() {
         source.explain("Number every entry", "dex");
         return;
      }

      source.run(&format!("Dex {}", self.chosen), |bestiary| {
         let listed = bestiary.dex_entries(&self.chosen)?;
         let listed = (!is_every).then_some(listed.as_slice());
         bestiary.set_dex(&self.chosen, listed)
      });
   }

   fn add_entry(&self, source: &mut Source) {
      if self.chosen.is_empty() || self.outside.is_empty() {
         let missing = if self.chosen.is_empty() {
            "dex"
         } else {
            "entry outside the dex"
         };
         source.explain("Add to dex", missing);
         return;
      }

      source.run("Add to dex", |bestiary| {
         let listed = bestiary.dex_entries(&self.chosen)?;
         let after = listed.iter().position(|key| *key == self.entry);
         let at = after.map(|at| at as i64 + 1);
         bestiary.dex_add_entry(&self.chosen, &self.outside, at)
      });
   }

   fn entries(&self, bestiary: &Bestiary) -> Vec<Element> {
      let listed = bestiary.dex_entries(&self.chosen).unwrap_or_default();
      let dex = bestiary.item(ItemKind::Dex, &self.chosen).unwrap_or_default();
      let entries = bestiary.items(ItemKind::Entry);
      let species: std::collections::HashMap<String, String> = entries
         .iter()
         .map(|entry| (text_of(entry, "key"), text_of(entry, "species")))
         .collect();
      let row = |(number, key): (usize, &String)| {
         let shown = match species.get(key).filter(|species| !species.is_empty()) {
            Some(species) => format!("{number}. {key}  ({species})"),
            None => format!("{number}. {key}"),
         };
         Row::new(key, [shown])
      };
      let every = Element::check(
         "every",
         "Numbers every entry, in the bestiary's order",
         !self.chosen.is_empty() && Bestiary::is_of_all(&dex),
      );
      let add = Element::button("add_entry", "Add to dex", "Numbers it after the chosen entry");
      vec![
         every.when(!self.chosen.is_empty()),
         Element::rows("dex_entries", &self.entry, (1..).zip(&listed).map(row).collect()).growing(),
         Element::group(
            Kind::Row,
            "outside_row",
            vec![
               choice_of("outside", "", &self.outside, outside(bestiary, &listed)),
               add,
            ],
         ),
         buttons(
            "dex_entry_buttons",
            [
               ("entry_up", "Up", "Its number in this dex"),
               ("entry_down", "Down", ""),
               ("take_out", "Take out", "This dex no longer numbers it"),
            ],
         ),
      ]
   }
}

/// The entries a dex does not number.
fn outside(bestiary: &Bestiary, listed: &[String]) -> Vec<String> {
   let listed: std::collections::HashSet<&String> = listed.iter().collect();
   let mut keys = bestiary.entry_keys();
   keys.retain(|key| !listed.contains(key));
   keys
}

impl Part for Dexes {
   fn id(&self) -> &'static str {
      "dexes"
   }

   fn title(&self) -> &'static str {
      "Dexes"
   }

   fn form(&self, _source: &Source, bestiary: &Bestiary) -> Element {
      let list = vec![
         Element::text("dexes_label", "Dexes (each its own numbering)"),
         name_rows("dexes", &self.chosen, &bestiary.names(ItemKind::Dex)),
         buttons(
            "dex_buttons",
            [
               ("add", "Add", "A new dex of every entry"),
               ("rename", "Rename", ""),
               ("remove", "Remove", "A bestiary keeps at least one"),
               ("up", "Up", ""),
               ("down", "Down", ""),
            ],
         ),
      ];
      Element::group(
         Kind::Split,
         "dexes_page",
         vec![
            Element::group(Kind::Column, "dex_list", list).wide(LIST_WIDTH),
            Element::group(Kind::Column, "dex_detail", self.entries(bestiary)).growing(),
         ],
      )
   }

   fn input(&mut self, source: &mut Source, id: &str, input: Input) {
      let by = if id.ends_with("up") { -1 } else { 1 };

      match (id, input.text()) {
         ("dexes", Some(name)) => self.chosen = name.to_string(),
         ("dex_entries", Some(key)) => self.entry = key.to_string(),
         ("outside", Some(key)) => self.outside = key.to_string(),
         ("every", _) => self.number_every(source, input.flag()),
         ("add_entry", _) => self.add_entry(source),
         ("entry_up" | "entry_down", _) => {
            self.on_entry(source, "Move in dex", |bestiary, dex, key| {
               bestiary.dex_move_entry(dex, key, by).map(drop)
            });
         }
         ("take_out", _) => {
            self.on_entry(source, "Take out of dex", |bestiary, dex, key| {
               bestiary.dex_remove_entry(dex, key)
            });
         }
         ("add", _) => source.desk.ask_name(ADD, "Add dex", "Name of the new dex:", ""),
         ("rename", _) if self.chosen.is_empty() => source.explain("Rename dex", "dex"),
         ("rename", _) => source
            .desk
            .ask_name(RENAME, "Rename dex", "New name:", &self.chosen),
         ("remove", _) => {
            self.on_dex(source, "Remove dex", |bestiary, dex| bestiary.remove_dex(dex));
         }
         ("up" | "down", _) => {
            self.on_dex(source, "Move dex", |bestiary, dex| {
               bestiary.move_dex(dex, by).map(drop)
            });
         }
         _ => {}
      }
   }

   fn answer(&mut self, source: &mut Source, id: &str, answer: &Answer) {
      let Some(name) = answer.name("name") else {
         return;
      };
      let is_done = match id {
         ADD => source
            .run("Add dex", |bestiary| bestiary.add_dex(name, None))
            .is_some(),
         RENAME => self.on_dex(source, "Rename dex", |bestiary, dex| {
            bestiary.rename_dex(dex, name)
         }),
         _ => false,
      };

      if is_done {
         self.chosen = name.to_string();
      }
   }

   fn refresh(&mut self, _source: &Source, bestiary: &Bestiary) {
      keep_or_first(&mut self.chosen, &bestiary.names(ItemKind::Dex));
      let listed = bestiary.dex_entries(&self.chosen).unwrap_or_default();

      if !listed.contains(&self.entry) {
         self.entry.clear();
      }

      keep_or_first(&mut self.outside, &outside(bestiary, &listed));
   }
}
