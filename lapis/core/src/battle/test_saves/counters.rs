//! The steps a test save has counted for each step effect.

use super::TestSave;
use crate::battle::structure::listed;
use crate::compilers::battle::field::step_variable;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// A test save's key of its counters.
const COUNTERS_KEY: &str = "step_counters";

impl TestSave {
   /// The counters the save states.
   fn counters(&self) -> Vec<(String, i64)> {
      let data = self.document.data();
      let given = data
         .get(COUNTERS_KEY)
         .and_then(Json::as_object)
         .into_iter()
         .flatten();
      given
         .filter_map(|(name, steps)| Some((name.clone(), steps.as_integer()?)))
         .collect()
   }

   /// Each step effect with its counter and the steps it happens after.
   pub fn counter_rows(&self) -> Vec<(String, i64, i64)> {
      let given = self.counters();
      let steps = |name: &str| {
         given
            .iter()
            .find(|(own, _)| own == name)
            .map_or(0, |(_, steps)| *steps)
      };
      let rules = self.project.step_rules().into_iter();
      rules
         .map(|rule| (rule.name.clone(), steps(&rule.name), rule.every))
         .collect()
   }

   /// Sets the counter of a step effect; 0 is left out.
   pub fn set_counter(&self, effect: &str, steps: i64) -> Outcome<()> {
      let rules = self.project.step_rules();
      let Some(rule) = rules.iter().find(|rule| rule.name == effect) else {
         let names: Vec<&str> = rules.iter().map(|rule| rule.name.as_str()).collect();
         refuse!(
            "no step effect {} (step effects: {})",
            repr_text(effect),
            listed(&names)
         );
      };
      let most = rule.every.max(1) - 1;

      if !(0..=most).contains(&steps) {
         refuse!("{effect} counts 0 to {most} steps (got {steps})");
      }

      self.document.amend(|save| {
         let counters = save.object_or_new(COUNTERS_KEY);

         if steps == 0 {
            counters.remove(effect);
         } else {
            counters.set(effect, steps);
         }

         if !counters.is_true() {
            save.remove(COUNTERS_KEY);
         }
      });
      Ok(())
   }

   /// The counters that fit no step effect.
   pub(super) fn counter_problems(&self) -> Vec<String> {
      let rules = self.project.step_rules();
      let problem = |(name, steps): (String, i64)| {
         let Some(rule) = rules.iter().find(|rule| rule.name == name) else {
            return Some(format!(
               "step counter of an unknown step effect {}",
               repr_text(&name)
            ));
         };
         let most = rule.every.max(1) - 1;
         (!(0..=most).contains(&steps)).then(|| format!("step counter {name}: {steps} (0-{most})"))
      };
      self.counters().into_iter().filter_map(problem).collect()
   }

   /// The counters as the script variables they are kept in.
   pub(super) fn counter_values(&self) -> Vec<(String, i64)> {
      self
         .counters()
         .into_iter()
         .map(|(name, steps)| (step_variable(&name), steps))
         .collect()
   }

   /// The counters as text.
   pub fn counter_lines(&self) -> Vec<String> {
      let rows = self.counter_rows().into_iter();
      rows
         .map(|(name, steps, every)| format!("step {name}: {steps} of {every} steps"))
         .collect()
   }
}
