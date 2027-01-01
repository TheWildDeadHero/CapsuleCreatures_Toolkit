//! What becomes of a species: its transformation rules, its forms, what defeating it trains, and the moves it can be
//! combined with.

mod combine_moves;
mod forms;
mod rules;
mod yields;

use std::rc::Rc;

use combine_moves::CombineMoves;
use forms::Forms;
use rules::Rules;
use yields::Yields;

use crate::compilers::battle::growth::TRIGGERS;
use crate::studio::battle::{BattleSession, Desk};
use crate::studio::form::{Element, Input, Kind};
use crate::studio::page::Answer;

/// Puts texts of a list on one line.
const LIST_SEPARATOR: &str = ",";

/// What a rule without triggers of its own shows.
const AUTOMATIC: &str = "(auto)";

/// The tabs: id and title.
const TABS: [(&str, &str); 4] = [
   ("rules", "Transformations"),
   ("forms", "Forms"),
   ("yields", "Yields"),
   ("combine", "Combine moves"),
];

/// The tabs of a species.
pub struct GrowthTabs {
   front: String,
   rules: Rules,
   forms: Forms,
   yields: Yields,
   combine: CombineMoves,
}

impl GrowthTabs {
   /// The tabs for battle data.
   pub fn new(_session: &Rc<BattleSession>) -> Self {
      Self {
         front: TABS[0].0.to_string(),
         rules: Rules::default(),
         forms: Forms::default(),
         yields: Yields::default(),
         combine: CombineMoves::default(),
      }
   }

   /// Follows the species shown and what it can name.
   pub fn refresh(&mut self, desk: &Desk, species: Option<&str>) {
      self.rules.refresh(desk, species);
      self.forms.refresh(desk, species);
      self.combine.refresh(desk, species);
   }

   /// The tabs; only the one in front is filled.
   pub fn form(&self, desk: &Desk, species: &str) -> Element {
      let shown = |(id, title): (&str, &str)| {
         let inside = match id {
            _ if id != self.front => Vec::new(),
            "rules" => self.rules.form(desk, species),
            "forms" => self.forms.form(desk, species),
            "yields" => self.yields.form(desk, species),
            _ => self.combine.form(desk, species),
         };
         let mut tab = Element::group(Kind::Column, id, inside);
         tab.label = title.to_string();
         tab
      };
      Element::group(Kind::Tabs, "tabs", TABS.map(shown).to_vec()).with_value(&self.front)
   }

   /// Takes what the user did with an element.
   pub fn input(&mut self, desk: &mut Desk, species: &str, id: &str, input: &Input) {
      if id == "tabs" {
         let wanted = input.text().unwrap_or_default();
         let tab = TABS.iter().find(|(tab, _)| wanted.ends_with(tab));
         tab.iter().for_each(|(tab, _)| self.front = tab.to_string());
         return;
      }

      let Some((tab, part)) = id.split_once('.') else {
         return;
      };

      match tab {
         "rule" => self.rules.input(desk, species, part, input),
         "form" => self.forms.input(desk, species, part, input),
         "yield" => self.yields.input(desk, species, part, input),
         _ => self.combine.input(desk, species, part, input),
      }
   }

   /// Takes the answer to a question.
   pub fn answer(&mut self, desk: &mut Desk, species: &str, id: &str, answer: &Answer) {
      if id == forms::REMOVE && matches!(answer, Answer::Accept(_)) {
         self.forms.remove(desk, species);
      }
   }
}

/// A check box for each trigger.
fn trigger_checks(prefix: &str, ticked: &[String]) -> Vec<Element> {
   let check = |trigger: &str| {
      let is_ticked = ticked.iter().any(|own| own == trigger);
      Element::check(format!("{prefix}{trigger}"), trigger, is_ticked)
   };
   std::iter::once(Element::text(format!("{prefix}title"), "On"))
      .chain(TRIGGERS.into_iter().map(check))
      .collect()
}

/// Ticks or clears a trigger; they stay in the engine's order.
fn tick_trigger(ticked: &mut Vec<String>, trigger: &str, is_on: bool) {
   let is_kept = |own: &str| {
      if own == trigger {
         is_on
      } else {
         ticked.iter().any(|known| known == own)
      }
   };
   let kept: Vec<String> = TRIGGERS
      .into_iter()
      .filter(|own| is_kept(own))
      .map(str::to_string)
      .collect();
   *ticked = kept;
}

/// Triggers as a list for a table.
fn triggers_text(on: Option<&Vec<String>>) -> String {
   let text = on.map(|on| on.join(LIST_SEPARATOR)).unwrap_or_default();
   if text.is_empty() {
      AUTOMATIC.to_string()
   } else {
      text
   }
}
