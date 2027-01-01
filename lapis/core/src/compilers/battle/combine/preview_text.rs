//! A combination's preview as a line.

use super::{CombineInput, CombineOption, CombinePreview, RESULT_CHOOSERS, STATUSES};
use crate::json::plain;

/// How a preview says who chooses, for every chooser after the first.
const OFFER_WORDS: [&str; RESULT_CHOOSERS.len() - 1] =
   ["the player picks one", "a draw picks one", "the highest weight"];

/// The chooser that draws by weight.
const RANDOM_CHOOSER: &str = RESULT_CHOOSERS[2];

/// The chooser that takes the highest weight.
pub(super) const BEST_CHOOSER: &str = RESULT_CHOOSERS[3];

fn result_text(species: Option<&String>, group: Option<&String>) -> String {
   match species {
      Some(species) => species.clone(),
      None => format!("a random member of {}", group.map_or("None", String::as_str)),
   }
}

impl CombineInput {
   fn text(&self, quantity: i64) -> String {
      match self {
         Self::Item { name, .. } => format!("{} {name}", if quantity == 0 { 1 } else { quantity }),
         Self::Record(record) => {
            let species = record.get("species").map_or("None".to_string(), plain);
            let level = record.get("level").map_or("1".to_string(), plain);
            format!("{species} Lv {level}")
         }
      }
   }
}

impl CombinePreview {
   fn option_text(&self, option: &CombineOption) -> String {
      let mut parts = vec![format!("rule {}", option.rule)];

      if option.fee != 0 {
         parts.push(format!("fee {}", option.fee));
      }

      if self.chooser == RANDOM_CHOOSER {
         let all: i64 = self.options.iter().map(|option| option.weight).sum();
         parts.push(format!("weight {} of {all}", option.weight));
      } else if self.chooser == BEST_CHOOSER {
         parts.push(format!("weight {}", option.weight));
      }

      if option.is_by_chance {
         parts.push("by chance".to_string());
      }

      let result = result_text(option.species.as_ref(), option.group.as_ref());
      format!("{result} ({})", parts.join(", "))
   }

   /// The results the method offers; empty when only one can come.
   fn offer_text(&self) -> String {
      if self.options.len() <= 1 && self.species.is_some() {
         return String::new();
      }

      let words = RESULT_CHOOSERS[1..].iter().zip(OFFER_WORDS);
      let mut words = words.filter(|(chooser, _)| **chooser == self.chooser);
      let who = words.next().map_or(self.chooser.as_str(), |(_, words)| words);
      let options: Vec<String> = self
         .options
         .iter()
         .map(|option| self.option_text(option))
         .collect();
      format!("; {who} of {}: {}", options.len(), options.join(", "))
   }

   fn lists_text(&self) -> String {
      let lists = self.lists.iter().filter(|list| !list.entries.is_empty());
      let lists = lists.map(|list| {
         let entries = list
            .entries
            .iter()
            .map(|entry| format!("{} {}", entry.name, entry.amount));
         let entries: Vec<String> = entries.collect();
         format!(
            "; {} ({} picks {}): {}",
            list.role,
            list.chooser,
            list.limit,
            entries.join(", ")
         )
      });
      lists.collect()
   }

   /// The preview of some inputs as one line.
   pub fn text(&self, inputs: &[CombineInput]) -> String {
      let quantities = self.quantities.iter().copied().chain(std::iter::repeat(0));
      let inputs: Vec<String> = inputs
         .iter()
         .zip(quantities)
         .map(|(input, quantity)| input.text(quantity))
         .collect();
      let head = inputs.join(" + ");

      if self.status != STATUSES[0] {
         let slot = self.slot.map_or(String::new(), |slot| format!(" (slot {slot})"));
         return format!("{head} -> refused: {}{slot}", self.status);
      }

      let offers = self.chooser != RESULT_CHOOSERS[0];
      let result = match (&self.species, self.rule) {
         (None, None) if offers => "not known yet".to_string(),
         (None, None) => "only by chance".to_string(),
         (species, _) => result_text(species.as_ref(), self.group.as_ref()),
      };
      let rule = self.rule.map_or(String::new(), |rule| format!(", rule {rule}"));
      let fee = if self.fee == 0 {
         String::new()
      } else {
         format!(", fee {}", self.fee)
      };
      let moves = if self.moves.is_empty() {
         String::new()
      } else {
         format!("; moves {}", self.moves.join(", "))
      };
      let unsure = if offers {
         self.offer_text()
      } else if self.chances.is_empty() {
         String::new()
      } else {
         let rules: Vec<String> = self.chances.iter().map(usize::to_string).collect();
         format!("; by chance rule {} instead", rules.join(", "))
      };
      format!(
         "{head} -> {result} (level {}{rule}, odds {}{fee}){moves}{}{unsure}",
         self.level,
         self.odds,
         self.lists_text()
      )
   }
}
