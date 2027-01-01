//! A test save's counters of the step effects.

use super::{OpenSave, boxed};
use crate::battle::test_saves::TestSave;
use crate::compilers::battle::field::MAX_EVERY;
use crate::studio::battle::{Desk, row};
use crate::studio::form::{CellForm, Element, Input, Row};

const TITLE: &str = "Step counters (steps counted towards each step effect's next run)";
const COLUMNS: [&str; 4] = ["Step effect", "Counted", "Every", "Next run in"];

/// The chosen step effect and the steps to set.
#[derive(Default)]
pub struct Steps {
   chosen: String,
   count: i64,
}

impl Steps {
   /// Follows what is there.
   pub fn refresh(&mut self, save: Option<&TestSave>) {
      let rows = save.map(TestSave::counter_rows).unwrap_or_default();
      let names: Vec<String> = rows.into_iter().map(|(name, ..)| name).collect();
      super::follow(&mut self.chosen, &names);
   }

   /// The counters.
   pub fn form(&self, save: Option<&TestSave>) -> Element {
      let counters = save.map(TestSave::counter_rows).unwrap_or_default();
      let rows = counters.into_iter().map(|(name, counted, every)| {
         let numbers = [counted, every, (every - counted).max(0)].map(|number| number.to_string());
         let cells = std::iter::once(name.clone()).chain(numbers);
         Row::new(&name, cells)
      });
      let rows: Vec<Row> = rows.collect();
      let has_rows = !rows.is_empty();
      let tip = "Set the selected step effect's counter (exported into the script banks)";
      let columns = COLUMNS.map(|title| (title, CellForm::Text));
      boxed(
         "steps",
         TITLE,
         vec![
            Element::table("step.counters", &self.chosen, columns, rows).when(has_rows),
            row(
               "step.buttons",
               vec![
                  Element::number("step.count", "Counted", self.count, 0, MAX_EVERY - 1).when(has_rows),
                  Element::button("step.set", "Set", tip).when(has_rows),
               ],
            ),
         ],
      )
   }

   /// Takes what the user did with an element.
   pub fn input(&mut self, desk: &mut Desk, open: &OpenSave, id: &str, input: &Input) {
      match id {
         "counters" => self.chosen = input.text().unwrap_or_default().to_string(),
         "count" => self.count = input.number().unwrap_or(self.count),
         "set" if !self.chosen.is_empty() => {
            open.change(desk, "Step counter", |save| {
               save.set_counter(&self.chosen, self.count)
            });
         }
         _ => {}
      }
   }
}
