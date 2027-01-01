//! The tiers of rarity of the habitats: each a name and the least share of a table a method needs for it.

use super::habitat_map::tier_color;
use super::source::{Source, text_of};
use crate::bestiary::{Bestiary, format_share, parse_share};
use crate::error::Outcome;
use crate::json::Json;
use crate::python_text::stripped;
use crate::studio::form::{CellForm, Element, Input, Row};
use crate::studio::page::{Answer, Ask};
use crate::studio::worlds::buttons;

const NOTE: &str = "Spawn-rarity tiers, most common first. A species' share of a table is its weight over the \
                    table's (its best over the conditions its entries need; the best of the area's tables by one \
                    method). Shares: 20%, 1/5, 0.2 or 0.";

/// The columns.
const NAME_COLUMN: usize = 0;
const LEAST_COLUMN: usize = 1;

/// The question for a new tier.
const ADD: &str = "tier.add";

/// The Tiers view of the Habitat tab.
#[derive(Default)]
pub struct Tiers {
   chosen: String,
}

impl Tiers {
   /// Everything it shows.
   pub fn form(&self, bestiary: &Bestiary) -> Vec<Element> {
      let tiers = bestiary.tiers();
      let row = |(at, tier): (usize, &Json)| {
         let name = text_of(tier, "name");
         let least = format_share(tier.given("min"));
         Row::new(name.clone(), [name, least]).shaded(NAME_COLUMN, tier_color(Some(at)))
      };
      let columns = [
         ("Tier", CellForm::Edit),
         ("From (least share of a table)", CellForm::Edit),
      ];
      let note = if bestiary.habitat_name().is_none() {
         "The bestiary declares no habitat function."
      } else if tiers.is_empty() {
         "No tiers: the habitat's records carry none (Add tier...)."
      } else {
         ""
      };
      vec![
         Element::note("tiers_note", NOTE),
         Element::table(
            "tiers",
            &self.chosen,
            columns,
            tiers.iter().enumerate().map(row).collect(),
         )
         .growing(),
         buttons(
            "tier_buttons",
            [
               ("tier_add", "Add tier...", "A tier after the last (the rarest)"),
               ("tier_remove", "Remove", ""),
               ("tier_up", "Up", "More common"),
               ("tier_down", "Down", "Rarer"),
               ("tier_clear", "Clear", "No tiers: the records have none"),
            ],
         ),
         Element::text("tiers_state", note),
      ]
   }

   fn on_chosen(
      &self,
      source: &mut Source,
      action: &str,
      label: &str,
      change: impl FnOnce(&Bestiary, &str) -> Outcome<()>,
   ) {
      if self.chosen.is_empty() {
         source.explain(action, "tier");
      } else {
         source.run(label, |bestiary| change(bestiary, &self.chosen));
      }
   }

   fn edit_cell(&mut self, source: &mut Source, tier: &str, column: usize, text: &str) {
      let changed = source.run(&format!("Tier {tier}"), |bestiary| match column {
         NAME_COLUMN => bestiary.set_tier(tier, Some(text), None),
         LEAST_COLUMN => bestiary.set_tier(tier, None, Some(parse_share(text)?)),
         _ => Ok(()),
      });

      if changed.is_some() && column == NAME_COLUMN {
         self.chosen = stripped(text).to_string();
      }
   }

   /// Takes what the user did with an element.
   pub fn input(&mut self, source: &mut Source, id: &str, input: &Input) {
      match (id, input) {
         ("tiers", Input::Value(tier)) => self.chosen.clone_from(tier),
         ("tiers", Input::EditCell(tier, column, text)) => self.edit_cell(source, tier, *column, text),
         ("tier_add", _) => {
            let name = Element::line("name", "Tier name:", "");
            let least = Element::line("least", "Least share of a table (20%, 1/5, 0.2 or 0):", "0");
            source
               .desk
               .ask(Ask::form(ADD, "Add tier", "OK", vec![name, least]));
         }
         ("tier_remove", _) => {
            let label = format!("Remove tier {}", self.chosen);
            self.on_chosen(source, "Remove tier", &label, |bestiary, tier| {
               bestiary.remove_tier(tier)
            });
         }
         ("tier_up" | "tier_down", _) => {
            let by = if id == "tier_up" { -1 } else { 1 };
            self.on_chosen(source, "Move tier", "Move tier", |bestiary, tier| {
               bestiary.move_tier(tier, by).map(drop)
            });
         }
         ("tier_clear", _) => {
            source.run("Clear tiers", Bestiary::clear_tiers);
         }
         _ => {}
      }
   }

   /// Takes the answer to a question.
   pub fn answer(&mut self, source: &mut Source, id: &str, answer: &Answer) {
      let (Some(name), Some(least)) = (answer.name("name"), answer.name("least")) else {
         return;
      };

      if id == ADD {
         source.run(&format!("Add tier {name}"), |bestiary| {
            bestiary.add_tier(name, parse_share(least)?, None)
         });
      }
   }

   /// Follows what changed: the chosen tier may be gone.
   pub fn refresh(&mut self, bestiary: &Bestiary) {
      if !bestiary.tier_names().contains(&self.chosen) {
         self.chosen.clear();
      }
   }
}
