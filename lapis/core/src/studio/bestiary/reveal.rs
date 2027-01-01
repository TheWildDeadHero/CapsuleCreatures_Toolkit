//! The Reveal tab: which parameters and functions an entry shows once it is seen, caught, counted or researched, with
//! a preview.

use super::source::{Part, Source, joined_names};
use crate::bestiary::{
   Bestiary, Counters, DEFAULT_REVEAL, DEX_STATES, RESEARCH_KIND, REVEAL_KIND, format_when, parse_when,
   split_names,
};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr_text};
use crate::python_text::{stripped, whole_number};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::worlds::{buttons, choice_of};

const RULES_TEXT: &str = "Rules (one naming a parameter shows it when its condition holds; rules naming the same one \
                          are alternatives)";
const WHEN_HINT: &str = "seen | caught | COUNTER>=N | research_level>=N, joined with ',' (all must hold)";
const COUNTERS_HINT: &str = "COUNTER=N, ...";
const NO_FUNCTION: &str =
   "The bestiary declares no reveal function: every parameter shows (Add reveal function).";

/// The preview's choice for no entry: then only the research tasks of every entry count.
const ANY_ENTRY: &str = "(any entry)";

/// The condition of a new rule.
const NEW_WHEN: &str = "seen";

/// The Reveal tab.
pub struct Reveal {
   /// The chosen rule's place.
   chosen: Option<usize>,
   /// The form: what is ticked, and the condition as text.
   shown: Vec<String>,
   when: String,
   /// The rule and the revision the form was filled from.
   filled: Option<(Option<usize>, u64)>,
   state: String,
   counters: String,
   entry: String,
}

impl Default for Reveal {
   fn default() -> Self {
      Self {
         chosen: None,
         shown: Vec::new(),
         when: String::new(),
         filled: None,
         state: DEX_STATES[0].to_string(),
         counters: String::new(),
         entry: ANY_ENTRY.to_string(),
      }
   }
}

/// Counter values typed as "met=2, defeated=3". A counter given twice has the last value.
pub fn parse_counters(text: &str) -> Outcome<Counters> {
   let mut counters = Counters::new();

   for part in split_names(text) {
      let (name, number) = part.split_once('=').unwrap_or((&part, ""));
      let number = whole_number(stripped(number), 0).and_then(|number| i64::try_from(number).ok());
      let number = number
         .ok_or_else(|| StudioError::new(format!("{}: COUNTER=N with a whole number", repr_text(&part))))?;
      let name = stripped(name).to_string();
      counters.retain(|(own, _)| *own != name);
      counters.push((name, number));
   }

   Ok(counters)
}

/// A list of names, or a word when there are none.
fn or(names: &[String], none: &str) -> String {
   if names.is_empty() {
      none.to_string()
   } else {
      names.join(", ")
   }
}

impl Reveal {
   fn preview(&self, bestiary: &Bestiary) -> String {
      let entry = Some(self.entry.as_str()).filter(|entry| *entry != ANY_ENTRY);
      let shown = parse_counters(&self.counters)
         .and_then(|counters| bestiary.reveal_preview(&self.state, &counters, entry));

      match shown {
         Ok(shown) => {
            let names = |is_wanted: bool| {
               let names = shown.iter().filter(|(_, is_shown)| *is_shown == is_wanted);
               let names: Vec<String> = names.map(|(name, _)| name.clone()).collect();
               or(&names, "-")
            };
            format!("Shows: {}\nHides: {}", names(true), names(false))
         }
         Err(problem) => problem.to_string(),
      }
   }

   fn add(&mut self, source: &mut Source) {
      let Some(bestiary) = source.bestiary().cloned() else {
         return;
      };

      if bestiary.function(REVEAL_KIND).is_none() {
         source.desk.say(format!("Add rule: {NO_FUNCTION}"));
         return;
      }

      let shows = if self.shown.is_empty() {
         bestiary.subjects().into_iter().take(1).collect()
      } else {
         self.shown.clone()
      };
      let added = source.run("Add reveal rule", |bestiary| {
         bestiary.add_rule(&shows, parse_when(NEW_WHEN)?, None)
      });
      self.chosen = added.or(self.chosen);
   }

   fn apply(&mut self, source: &mut Source) {
      let Some(at) = self.chosen else {
         source.explain("Reveal rule", "rule");
         return;
      };

      if let Some(when) = source.typed("Reveal rule", parse_when(&self.when)) {
         source.run("Reveal rule", |bestiary| {
            bestiary.set_rule(at as i64, Some(&self.shown), Some(when))
         });
      }
   }

   fn on_chosen<T>(
      &self,
      source: &mut Source,
      action: &str,
      label: &str,
      change: impl FnOnce(&Bestiary, i64) -> Outcome<T>,
   ) -> Option<T> {
      let Some(at) = self.chosen else {
         source.explain(action, "rule");
         return None;
      };
      source.run(label, |bestiary| change(bestiary, at as i64))
   }

   fn rules(&self, bestiary: &Bestiary) -> Element {
      let row = |(at, rule): (usize, &Json)| {
         let cells = [
            (at + 1).to_string(),
            joined_names(rule, "params"),
            format_when(rule.get("when")),
         ];
         Row::new(at.to_string(), cells)
      };
      let rows = bestiary.reveal_rules().iter().enumerate().map(row).collect();
      let chosen = self.chosen.map(|at| at.to_string()).unwrap_or_default();
      let columns = ["#", "Shows", "When"].map(|title| (title, CellForm::Text));
      let mut list = vec![
         Element::text("rules_label", RULES_TEXT),
         Element::table("rules", chosen, columns, rows).growing(),
         buttons(
            "rule_buttons",
            [
               ("add", "Add rule", "Shows the checked parameters once seen"),
               ("remove", "Remove", ""),
               ("up", "Up", ""),
               ("down", "Down", ""),
            ],
         ),
      ];

      if bestiary.function(REVEAL_KIND).is_none() {
         list.push(Element::button(
            "add_function",
            "Add reveal function",
            "Which parameters an entry shows by its dex state and counters",
         ));
      }

      Element::group(Kind::Column, "rule_list", list).growing()
   }

   fn detail(&self, bestiary: &Bestiary) -> Element {
      let subjects = bestiary.subjects();
      let rows = subjects
         .iter()
         .map(|name| Row::new(name, [name]).ticked(self.shown.contains(name)))
         .collect();
      let research = if bestiary.function(RESEARCH_KIND).is_some() {
         "; research_level>=N asks the entry's research level"
      } else {
         ""
      };
      let counters = or(&bestiary.counters(), "none declared");
      let note = if bestiary.function(REVEAL_KIND).is_some() {
         ""
      } else {
         NO_FUNCTION
      };
      let entries = std::iter::once(ANY_ENTRY.to_string()).chain(bestiary.entry_keys());
      let detail = vec![
         Element::text("subjects_label", "The chosen rule shows"),
         Element::rows("subjects", "", rows).growing(),
         Element::line("when", "When", &self.when).with_hint(WHEN_HINT),
         Element::note(
            "counter_note",
            format!("Counters (save numbers): {counters}{research}"),
         ),
         buttons(
            "apply_row",
            [("apply", "Apply", "Store the rule's parameters and condition")],
         ),
         choice_of("state", "Preview: an entry", &self.state, DEX_STATES),
         Element::line("counters", "Counters", &self.counters).with_hint(COUNTERS_HINT),
         choice_of("preview_entry", "Research of", &self.entry, entries),
         Element::text("preview", self.preview(bestiary)),
         Element::text("note", note),
      ];
      Element::group(Kind::Column, "rule_detail", detail).growing()
   }
}

impl Part for Reveal {
   fn id(&self) -> &'static str {
      "reveal"
   }

   fn title(&self) -> &'static str {
      "Reveal"
   }

   fn form(&self, _source: &Source, bestiary: &Bestiary) -> Element {
      Element::group(
         Kind::Split,
         "reveal_page",
         vec![self.rules(bestiary), self.detail(bestiary)],
      )
   }

   fn input(&mut self, source: &mut Source, id: &str, input: Input) {
      match (id, &input) {
         ("rules", Input::Value(rule)) => self.chosen = rule.parse().ok(),
         ("subjects", Input::CheckRow(name, is_shown)) => {
            self.shown.retain(|own| own != name);

            if *is_shown {
               self.shown.push(name.clone());
            }

            // The rule names them in the bestiary's order.
            let order = source.bestiary().map(|own| own.subjects()).unwrap_or_default();
            self
               .shown
               .sort_by_key(|name| order.iter().position(|own| own == name));
         }
         ("when", Input::Value(when)) => self.when.clone_from(when),
         ("state", Input::Value(state)) => self.state.clone_from(state),
         ("counters", Input::Value(counters)) => self.counters.clone_from(counters),
         ("preview_entry", Input::Value(entry)) => self.entry.clone_from(entry),
         ("add", _) => self.add(source),
         ("apply", _) => self.apply(source),
         ("remove", _) => {
            self.on_chosen(source, "Remove rule", "Remove reveal rule", Bestiary::remove_rule);
         }
         ("up" | "down", _) => {
            let by = if id == "up" { -1 } else { 1 };
            let moved = self.on_chosen(source, "Move rule", "Move reveal rule", |bestiary, at| {
               bestiary.move_rule(at, by)
            });
            self.chosen = moved.or(self.chosen);
         }
         ("add_function", _) => {
            source.run("Add reveal function", |bestiary| {
               bestiary.add_function(DEFAULT_REVEAL, REVEAL_KIND)
            });
         }
         _ => {}
      }
   }

   fn refresh(&mut self, _source: &Source, bestiary: &Bestiary) {
      let rules = bestiary.reveal_rules();
      self.chosen = match rules.len() {
         0 => None,
         count => Some(self.chosen.unwrap_or(0).min(count - 1)),
      };

      if self.entry != ANY_ENTRY && !bestiary.entry_keys().contains(&self.entry) {
         self.entry = ANY_ENTRY.to_string();
      }

      let now = Some((self.chosen, bestiary.document().edits()));

      if self.filled != now {
         let rule = self.chosen.and_then(|at| rules.get(at));
         let subjects = bestiary.subjects();
         let named: Vec<String> = rule
            .map(|rule| rule.entries("params").iter().map(plain).collect())
            .unwrap_or_default();
         self.shown = subjects.into_iter().filter(|name| named.contains(name)).collect();
         self.when = rule.map(|rule| format_when(rule.get("when"))).unwrap_or_default();
         self.filled = now;
      }
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_counter_values() {
      let read = |text| parse_counters(text).map_err(|problem| problem.to_string());
      let met = |number| Ok(vec![("met".to_string(), number)]);
      assert_eq!(read("met = 0x10"), met(16));
      assert_eq!(read("met=1, met=3"), met(3));
      assert_eq!(read("-"), Ok(Vec::new()));
      assert_eq!(
         read("met"),
         Err("'met': COUNTER=N with a whole number".to_string())
      );
   }
}
