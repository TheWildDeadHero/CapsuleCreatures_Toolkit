//! What an entry shows once it was seen, caught or counted.

use super::reading::ItemKind;
use super::value_text::{number, split_names};
use super::{Bestiary, Counters, REVEAL_KIND, insertion, listed};
use crate::compilers::bestiary::functions::FIRST_FUNCTION;
use crate::compilers::bestiary::reveal::{Knowledge, RESEARCH_LEVEL, is_shown};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// The name of a reveal function the page adds.
pub const DEFAULT_REVEAL: &str = "reveal";

/// The dex states of an entry.
pub const DEX_STATES: [&str; 3] = ["unseen", "seen", "caught"];

/// The conditions that are words.
const WORDS: [&str; 2] = ["seen", "caught"];

/// Between a counter and its least value.
const AT_LEAST: &str = ">=";

/// The reveal function's key of its rules.
pub(super) const RULES_KEY: &str = "rules";

/// A rule's key of what it shows.
pub(super) const SHOWN_KEY: &str = "params";

/// A rule's key of its conditions.
pub(super) const WHEN_KEY: &str = "when";

/// A condition's key of the parameter it counts with.
pub(super) const PARAMETER_KEY: &str = "param";

/// A condition's key of the least value.
const LEAST_KEY: &str = "at_least";

/// A rule's condition typed as "seen", "caught", "COUNTER>=N" or "research_level>=N"; several, joined with ",", must
/// all hold.
pub fn parse_when(text: &str) -> Outcome<Json> {
   let mut conditions = Vec::new();

   for part in split_names(text) {
      if let Some((name, least)) = part.split_once(AT_LEAST) {
         let Some(least) = number(least) else {
            refuse!("{}: COUNTER{AT_LEAST}N takes a whole number", repr_text(&part));
         };
         let name = stripped(name);
         conditions.push(if name == RESEARCH_LEVEL {
            Json::object([(RESEARCH_LEVEL, least)])
         } else {
            Json::object([(PARAMETER_KEY, name.into()), (LEAST_KEY, least)])
         });
      } else if WORDS.contains(&part.as_str()) {
         conditions.push(part.into());
      } else {
         refuse!(
            "{}: a condition is {}, COUNTER{AT_LEAST}N or {RESEARCH_LEVEL}{AT_LEAST}N",
            repr_text(&part),
            WORDS.join(", ")
         );
      }
   }

   match conditions.len() {
      0 => refuse!(
         "a rule needs a condition: {} or COUNTER{AT_LEAST}N",
         WORDS.join(", ")
      ),
      1 => Ok(conditions.remove(0)),
      _ => Ok(Json::Array(conditions)),
   }
}

/// A rule's condition as it is typed.
pub fn format_when(when: Option<&Json>) -> String {
   let conditions = match when {
      Some(Json::Array(conditions)) => conditions.as_slice(),
      Some(condition) => std::slice::from_ref(condition),
      None => return "None".to_string(),
   };
   let part = |condition: &Json, key: &str| condition.get(key).map_or("None".to_string(), plain);
   let shown = conditions.iter().map(|condition| {
      if condition.has(RESEARCH_LEVEL) {
         format!("{RESEARCH_LEVEL}{AT_LEAST}{}", part(condition, RESEARCH_LEVEL))
      } else if condition.as_object().is_some() {
         format!(
            "{}{AT_LEAST}{}",
            part(condition, PARAMETER_KEY),
            part(condition, LEAST_KEY)
         )
      } else {
         plain(condition)
      }
   });
   shown.collect::<Vec<_>>().join(", ")
}

impl Bestiary {
   /// The reveal rules.
   pub fn reveal_rules(&self) -> Vec<Json> {
      let function = self.function(REVEAL_KIND).unwrap_or_default();
      function.entries(RULES_KEY).to_vec()
   }

   fn needed_reveal(&self) -> Outcome<String> {
      self.function_name(REVEAL_KIND).ok_or_else(|| {
         StudioError::new(
            "the bestiary declares no reveal function (`bestiary PROJECT function add reveal --kind reveal`)",
         )
      })
   }

   fn change_rules<T>(&self, label: &str, change: impl FnOnce(&mut Vec<Json>) -> T) -> Outcome<T> {
      let reveal = self.needed_reveal()?;
      self.change(label, |data| {
         let function = ItemKind::Function.item(data, &reveal)?;
         Ok(change(function.list_or_new(RULES_KEY)))
      })
   }

   fn check_shown(&self, shown: &[String]) -> Outcome<()> {
      let known = self.subjects();

      if let Some(unknown) = shown.iter().find(|name| !known.contains(name)) {
         refuse!(
            "no parameter or function {} (a rule shows: {})",
            repr_text(unknown),
            listed(&known)
         );
      }

      if shown.is_empty() {
         refuse!("a rule shows at least one parameter or function");
      }

      Ok(())
   }

   fn rule_place(&self, at: i64) -> Outcome<usize> {
      let count = self.reveal_rules().len();

      match usize::try_from(at) {
         Ok(at) if at < count => Ok(at),
         _ => refuse!("no reveal rule {} (the reveal has {count})", at.saturating_add(1)),
      }
   }

   /// Adds a rule: what it shows is shown when its condition holds. Gives its place.
   pub fn add_rule(&self, shown: &[String], when: Json, at: Option<i64>) -> Outcome<usize> {
      self.needed_reveal()?;
      self.check_shown(shown)?;
      let rule = Json::object([
         (SHOWN_KEY, Json::array(shown.iter().map(String::as_str))),
         (WHEN_KEY, when),
      ]);
      self.change_rules("Add reveal rule", |rules| {
         let at = insertion(rules.len(), at);
         rules.insert(at, rule);
         at
      })
   }

   /// Removes a rule, counted from 0.
   pub fn remove_rule(&self, at: i64) -> Outcome<()> {
      self.needed_reveal()?;
      let at = self.rule_place(at)?;
      self.change_rules("Remove reveal rule", |rules| {
         rules.remove(at);
      })
   }

   /// Changes what a rule shows, or its condition.
   pub fn set_rule(&self, at: i64, shown: Option<&[String]>, when: Option<Json>) -> Outcome<()> {
      self.needed_reveal()?;
      let at = self.rule_place(at)?;

      if let Some(shown) = shown {
         self.check_shown(shown)?;
      }

      self.change_rules("Reveal rule", |rules| {
         if let Some(shown) = shown {
            rules[at].set(SHOWN_KEY, Json::array(shown.iter().map(String::as_str)));
         }

         if let Some(when) = when {
            rules[at].set(WHEN_KEY, when);
         }
      })
   }

   /// Moves a rule up or down. Gives its place.
   pub fn move_rule(&self, at: i64, by: i64) -> Outcome<usize> {
      self.needed_reveal()?;
      let at = self.rule_place(at)?;
      let last = self.reveal_rules().len() - 1;
      let to = usize::try_from(at as i64 + by).unwrap_or(0).min(last);

      if to != at {
         self.change_rules("Move reveal rule", |rules| {
            let rule = rules.remove(at);
            rules.insert(to, rule);
         })?;
      }

      Ok(to)
   }

   /// What an entry in a dex state shows: every parameter and function with whether it does. Without an entry, only
   /// the research tasks of every entry count. Nothing when the bestiary does not compile.
   pub fn reveal_preview(
      &self,
      state: &str,
      counters: &Counters,
      entry: Option<&str>,
   ) -> Outcome<Vec<(String, bool)>> {
      if !DEX_STATES.contains(&state) {
         refuse!(
            "unknown dex state {} (one of {})",
            repr_text(state),
            DEX_STATES.join(", ")
         );
      }

      let Ok(compiled) = self.compile() else {
         return Ok(Vec::new());
      };
      let counters = super::research::counter_values(&compiled, counters)?;
      let level = match &compiled.research {
         Some(research) => {
            let entry = entry.map(|entry| self.entry_place(entry)).transpose()?;
            research.level(research.points(entry, &counters))
         }
         None => 0,
      };
      let known = Knowledge {
         is_seen: state != DEX_STATES[0],
         is_caught: state == DEX_STATES[2],
         counters,
         level: level as i64,
      };
      let rules = compiled
         .reveal
         .as_ref()
         .map(|reveal| reveal.rules.as_slice())
         .unwrap_or_default();
      let parameters = compiled.parameters.iter().map(|own| &own.name).zip(0..);
      let functions = compiled.functions.iter().zip(FIRST_FUNCTION..);
      let functions = functions
         .filter(|(function, _)| function.kind != REVEAL_KIND)
         .map(|(function, number)| (&function.name, number));
      let subjects = parameters.chain(functions);
      Ok(subjects
         .map(|(name, number)| (name.clone(), is_shown(rules, number, &known)))
         .collect())
   }
}
