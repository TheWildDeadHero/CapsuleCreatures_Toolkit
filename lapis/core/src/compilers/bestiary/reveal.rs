//! The reveal rules of a bestiary: which parameters and functions an entry shows, and when.

use super::super::manifests::shown;
use super::checks::{check_keys, distinct_texts, integer, joined};
use super::functions::{FIRST_FUNCTION, Function, RESEARCH_KIND, REVEAL_KIND, of_kind};
use super::parameters::Parameter;
use super::research::{CounterValues, MAX_LEVELS};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// Most records of rules, and most conditions, in all.
const MAX_RECORDS: usize = 0xFFFF;

/// Most conditions of a rule.
const MAX_CONDITIONS: usize = 255;

/// The key of a condition that asks a research level.
pub const RESEARCH_LEVEL: &str = "research_level";

/// A condition of a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
   /// The entry was seen.
   Seen,
   /// The entry was caught.
   Caught,
   /// A counter's value is high enough.
   AtLeast {
      /// The parameter.
      parameter: usize,
      /// Its least value.
      least: i64,
   },
   /// The entry's research level is high enough.
   ResearchLevel(i64),
}

/// A rule: what it shows when all its conditions hold.
#[derive(Clone, Debug)]
pub struct Rule {
   /// The parameters' numbers, and the functions' from [`FIRST_FUNCTION`].
   pub subjects: Vec<usize>,
   /// Its conditions.
   pub conditions: Vec<Condition>,
}

/// The reveal function of a bestiary.
#[derive(Clone, Debug)]
pub struct Reveal {
   /// Its name.
   pub name: String,
   /// Its rules.
   pub rules: Vec<Rule>,
}

/// What the player knows of an entry.
#[derive(Clone, Debug, Default)]
pub struct Knowledge {
   /// Whether it was seen.
   pub is_seen: bool,
   /// Whether it was caught.
   pub is_caught: bool,
   /// Its counters.
   pub counters: CounterValues,
   /// Its research level.
   pub level: i64,
}

impl Condition {
   fn holds(self, known: &Knowledge) -> bool {
      match self {
         Self::Seen => known.is_seen || known.is_caught,
         Self::Caught => known.is_caught,
         Self::AtLeast { parameter, least } => known.counters.get(&parameter).copied().unwrap_or(0) >= least,
         Self::ResearchLevel(least) => known.level >= least,
      }
   }
}

/// Whether an entry shows a parameter or function: one that no rule names is always shown.
pub fn is_shown(rules: &[Rule], subject: usize, known: &Knowledge) -> bool {
   let mut naming = rules
      .iter()
      .filter(|rule| rule.subjects.contains(&subject))
      .peekable();
   naming.peek().is_none()
      || naming.any(|rule| rule.conditions.iter().all(|condition| condition.holds(known)))
}

/// Compiles the reveal function.
pub fn compile(
   function: &Function,
   functions: &[Function],
   parameters: &[Parameter],
   file: &str,
) -> Outcome<Reveal> {
   let at = format!("{file}: function {} rules", repr_text(&function.name));
   let Some(given) = function.given.list("rules") else {
      refuse!("{at}: a list of {{\"params\": [names], \"when\": ...}}");
   };
   let mut subjects: Vec<(&str, usize)> = parameters
      .iter()
      .map(|parameter| parameter.name.as_str())
      .zip(0..)
      .collect();
   let shown_functions = functions.iter().zip(FIRST_FUNCTION..);
   subjects.extend(
      shown_functions
         .filter(|(function, _)| function.kind != REVEAL_KIND)
         .map(|(function, number)| (function.name.as_str(), number)),
   );
   let mut rules = Vec::new();

   for (i, rule) in given.iter().enumerate() {
      let at = format!("{at}[{i}]");
      check_keys(rule, &["params", "when"], &at)?;
      let names = distinct_texts(rule.get("params")).filter(|names| !names.is_empty());
      let Some(names) = names else {
         refuse!("{at}: params lists the parameters and functions it shows, each once");
      };
      let mut numbers = Vec::new();

      for name in &names {
         match subjects.iter().find(|(own, _)| own == name) {
            Some((_, number)) => numbers.push(*number),
            None => refuse!(
               "{at}: unknown parameter or function {} ({})",
               repr_text(name),
               joined(subjects.iter().map(|(own, _)| own), "the manifest declares none")
            ),
         }
      }

      let conditions = match rule.given("when") {
         None => refuse!(
            "{at}: needs a when: \"seen\", \"caught\", {{\"param\": counter, \"at_least\": N}} or a list of them (all \
             must hold)"
         ),
         Some(Json::Array(conditions)) => conditions.as_slice(),
         Some(condition) => std::slice::from_ref(condition),
      };

      if !(1..=MAX_CONDITIONS).contains(&conditions.len()) {
         refuse!("{at}: when lists 1 to {MAX_CONDITIONS} conditions");
      }

      let conditions = conditions.iter().enumerate();
      let conditions = conditions
         .map(|(k, given)| condition(given, functions, parameters, &format!("{at} when[{k}]")))
         .collect::<Outcome<_>>()?;
      rules.push(Rule {
         subjects: numbers,
         conditions,
      });
   }

   let records: usize = rules.iter().map(|rule| rule.subjects.len()).sum();
   let tests: usize = rules
      .iter()
      .map(|rule| rule.subjects.len() * rule.conditions.len())
      .sum();

   if records > MAX_RECORDS || tests > MAX_RECORDS {
      refuse!("{at}: too many rules (at most {MAX_RECORDS} rule records and conditions)");
   }

   Ok(Reveal {
      name: function.name.clone(),
      rules,
   })
}

fn condition(given: &Json, functions: &[Function], parameters: &[Parameter], at: &str) -> Outcome<Condition> {
   match given.as_text() {
      Some("seen") => return Ok(Condition::Seen),
      Some("caught") => return Ok(Condition::Caught),
      _ => {}
   }

   if given.as_object().is_none() {
      refuse!(
         "{at}: \"seen\", \"caught\", {{\"param\": counter, \"at_least\": N}} or {{\"research_level\": N}}, got {}",
         shown(Some(given))
      );
   }

   if given.has(RESEARCH_LEVEL) {
      return research_level(given, functions, at);
   }

   check_keys(given, &["at_least", "param"], at)?;
   let named = given.text("param");
   let is_named = |parameter: &Parameter| parameter.is_counter() && Some(parameter.name.as_str()) == named;
   let Some(parameter) = parameters.iter().position(is_named) else {
      let counters = parameters.iter().filter(|parameter| parameter.is_counter());
      refuse!(
         "{at}: param names a save number parameter (a counter: {}), got {}",
         joined(
            counters.map(|parameter| &parameter.name),
            "the manifest declares none"
         ),
         shown(given.get("param"))
      );
   };
   let least = integer(
      given.get("at_least"),
      i32::MIN.into(),
      i32::MAX.into(),
      &format!("{at} at_least"),
   )?;
   Ok(Condition::AtLeast { parameter, least })
}

fn research_level(given: &Json, functions: &[Function], at: &str) -> Outcome<Condition> {
   check_keys(given, &["research", RESEARCH_LEVEL], at)?;
   let Some(research) = of_kind(functions, RESEARCH_KIND) else {
      refuse!(
         "{at}: research_level asks the research function's level, but the manifest declares no research function"
      );
   };

   if let Some(named) = given
      .get("research")
      .filter(|named| named.as_text() != Some(&research.name))
   {
      refuse!(
         "{at}: research names the research function ({}), got {}",
         repr_text(&research.name),
         shown(Some(named))
      );
   }

   let least = integer(
      given.get(RESEARCH_LEVEL),
      0,
      MAX_LEVELS as i64,
      &format!("{at} {RESEARCH_LEVEL}"),
   )?;
   Ok(Condition::ResearchLevel(least))
}
