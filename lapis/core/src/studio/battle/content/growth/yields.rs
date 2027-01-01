//! What defeating a species trains.

use crate::json::{Json, plain};
use crate::studio::battle::{Desk, row};
use crate::studio::form::{Element, Input};

const NOTE: &str = "What defeating this species gives each stat of everyone sharing its experience (Structure > \
                    Growth & training: the gain formula, the caps, the yield fields).";

/// Starts the ids of the numbers, one per stat.
const STAT: &str = "yield.stat.";

/// The yields, and the level of the creature they are tried on.
pub struct Yields {
   level: i64,
}

impl Default for Yields {
   fn default() -> Self {
      Self { level: 1 }
   }
}

impl Yields {
   fn gains(&self, desk: &Desk, species: &str, level: i64) -> String {
      let training = match desk.project.preview_training(species, level, None) {
         Ok(training) => training,
         Err(problem) => return format!("({problem})"),
      };
      let gains = training.before.iter().zip(&training.after);
      let gains = training
         .stats
         .iter()
         .zip(gains)
         .map(|(stat, (before, after))| (stat, after - before))
         .filter(|(_, gain)| *gain != 0)
         .map(|(stat, gain)| format!("{stat} +{gain}"));
      let gains = gains.collect::<Vec<_>>().join(", ");
      if gains.is_empty() {
         "nothing".to_string()
      } else {
         gains
      }
   }

   /// What the tab shows.
   pub fn form(&self, desk: &Desk, species: &str) -> Vec<Element> {
      let yields = desk.project.yields(species).unwrap_or_default();
      let numbers = yields.iter().map(|own| {
         let missing = if own.is_own { "" } else { " (the field's default)" };
         let value = own.value.as_integer().unwrap_or_default();
         Element::number(format!("{STAT}{}", own.stat), &own.stat, value, 0, own.highest)
            .with_tip(format!("species field {}{missing}", own.field))
      });
      let mut numbers: Vec<Element> = numbers.collect();

      if numbers.is_empty() {
         numbers.push(Element::text(
            "yield.none",
            "no yields (Structure > Growth & training)",
         ));
      }

      let most = desk.project.level_max();
      let level = self.level.min(most);
      let tried = vec![
         Element::number("yield.level", "Defeated by a creature of level", level, 1, most),
         Element::text("yield.result", self.gains(desk, species, level)),
      ];
      vec![
         Element::note("yield.note", NOTE),
         row("yield.stats", numbers),
         row("yield.try", tried),
      ]
   }

   /// Takes what the user did; `part` is an element's name after "yield.".
   pub fn input(&mut self, desk: &mut Desk, species: &str, part: &str, input: &Input) {
      let Some(number) = input.number() else {
         return;
      };

      if part == "level" {
         self.level = number;
         return;
      }

      let Some(stat) = part.strip_prefix("stat.") else {
         return;
      };
      let yields = desk.project.yields(species).unwrap_or_default();
      let is_same = |own: &Json| plain(own) == number.to_string();

      if yields.iter().any(|own| own.stat == stat && !is_same(&own.value)) {
         desk.edit("Set yield", |project| {
            project.set_yield(species, stat, number.into())
         });
      }
   }
}
