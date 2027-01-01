//! The Areas tab: the groups of the world's maps that habitats are made of.

use super::source::{Part, Source, keep_or_first, name_rows};
use crate::bestiary::{Bestiary, ItemKind};
use crate::error::Outcome;
use crate::studio::form::{Element, Input, Kind, Row, Tone};
use crate::studio::page::Answer;
use crate::studio::worlds::{LIST_WIDTH, buttons};

const MAPS_TIP: &str = "Tick the maps of the chosen area. A map marked with ! has encounter tables but is in no \
                        area: its species are left out of every habitat";

/// The questions for a name.
const ADD: &str = "area.add";
const RENAME: &str = "area.rename";

/// The Areas tab.
#[derive(Default)]
pub struct Areas {
   chosen: String,
}

impl Areas {
   fn on_chosen(
      &self,
      source: &mut Source,
      action: &str,
      change: impl FnOnce(&Bestiary, &str) -> Outcome<()>,
   ) -> bool {
      if self.chosen.is_empty() {
         source.explain(action, "area");
         return false;
      }

      source
         .run(action, |bestiary| change(bestiary, &self.chosen))
         .is_some()
   }

   fn set_map(&self, source: &mut Source, map: &str, is_in: bool) {
      if self.chosen.is_empty() {
         source.explain("Area maps", "area");
         return;
      }

      source.run(&format!("Area {} maps", self.chosen), |bestiary| {
         bestiary.set_area_map(&self.chosen, map, is_in)
      });
   }

   fn maps(&self, bestiary: &Bestiary) -> Vec<Element> {
      let unplaced = bestiary.unplaced_maps();
      let areas = bestiary.areas_of_maps();
      let row = |map: &String| {
         let is_unplaced = unplaced.contains(map);
         let mark = if is_unplaced {
            "  ! encounter tables, in no area"
         } else {
            ""
         };
         let own = areas.get(map).map(Vec::as_slice).unwrap_or_default();
         let others: Vec<&str> = own
            .iter()
            .filter(|area| **area != self.chosen)
            .map(String::as_str)
            .collect();
         let tip = if others.is_empty() {
            String::new()
         } else {
            format!("also in {}", others.join(", "))
         };
         let tone = if is_unplaced { Tone::Warning } else { Tone::Plain };
         Row::new(map, [format!("{map}{mark}")])
            .ticked(own.contains(&self.chosen))
            .with_tip(tip)
            .toned(tone)
      };
      let rows = bestiary.map_names().iter().map(row).collect();
      let missing = if unplaced.is_empty() {
         String::new()
      } else {
         format!("Maps with encounter tables in no area: {}", unplaced.join(", "))
      };
      vec![
         Element::text("maps_label", "The chosen area's maps"),
         Element::rows("maps", "", rows).with_tip(MAPS_TIP).growing(),
         Element::text("unplaced", missing),
      ]
   }
}

impl Part for Areas {
   fn id(&self) -> &'static str {
      "areas"
   }

   fn title(&self) -> &'static str {
      "Areas"
   }

   fn form(&self, _source: &Source, bestiary: &Bestiary) -> Element {
      let list = vec![
         Element::text("areas_label", "Areas (groups of the world's maps)"),
         name_rows("areas", &self.chosen, &bestiary.names(ItemKind::Area)),
         buttons(
            "area_buttons",
            [
               ("add", "Add", "A new area without maps"),
               ("rename", "Rename", "Values and overrides follow"),
               ("remove", "Remove", "Overrides drop it"),
               ("up", "Up", ""),
               ("down", "Down", ""),
            ],
         ),
      ];
      Element::group(
         Kind::Split,
         "areas_page",
         vec![
            Element::group(Kind::Column, "area_list", list).wide(LIST_WIDTH),
            Element::group(Kind::Column, "area_detail", self.maps(bestiary)).growing(),
         ],
      )
   }

   fn input(&mut self, source: &mut Source, id: &str, input: Input) {
      match (id, &input) {
         ("areas", Input::Value(name)) => self.chosen.clone_from(name),
         ("maps", Input::CheckRow(map, is_in)) => self.set_map(source, map, *is_in),
         ("add", _) => source.desk.ask_name(ADD, "Add area", "Name of the new area:", ""),
         ("rename", _) if self.chosen.is_empty() => source.explain("Rename area", "area"),
         ("rename", _) => source
            .desk
            .ask_name(RENAME, "Rename area", "New name:", &self.chosen),
         ("remove", _) => {
            self.on_chosen(source, "Remove area", |bestiary, area| bestiary.remove_area(area));
         }
         ("up" | "down", _) => {
            let by = if id == "up" { -1 } else { 1 };
            self.on_chosen(source, "Move area", |bestiary, area| {
               bestiary.move_area(area, by).map(drop)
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
            .run("Add area", |bestiary| bestiary.add_area(name, &[]))
            .is_some(),
         RENAME => self.on_chosen(source, "Rename area", |bestiary, area| {
            bestiary.rename_area(area, name).map(drop)
         }),
         _ => false,
      };

      if is_done {
         self.chosen = name.to_string();
      }
   }

   fn refresh(&mut self, _source: &Source, bestiary: &Bestiary) {
      keep_or_first(&mut self.chosen, &bestiary.names(ItemKind::Area));
   }
}
