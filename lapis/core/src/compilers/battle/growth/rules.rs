//! Growth rules: expressions that decide when a creature changes, and on which triggers they can hold at all.

use std::rc::Rc;

use super::{ITEM_INPUT, ITEM_TRIGGERS, TRIGGER_INPUT, TRIGGERS, WhenScope};
use crate::compilers::battle::common::{names_from, plain};
use crate::compilers::battle::progression::sorted_names;
use crate::compilers::ruleset::{self, Constants, Expression, Names, Ranges, interval};
use crate::error::Outcome;
use crate::json::{Json, repr};
use crate::refuse;

/// A compiled growth rule.
#[derive(Clone, Debug)]
pub struct Rule {
   /// Its tree.
   pub tree: Expression,
   /// Its text.
   pub text: String,
   /// The inputs it reads, sorted.
   pub used: Vec<String>,
   /// The triggers it can hold on, a bit each.
   pub triggers: i64,
   /// Whose rule it is.
   pub owner: String,
   /// The names it reads when they are not the growth rules' own.
   pub scope: Option<Rc<WhenScope>>,
}

impl Rule {
   /// The rule as a value.
   pub fn to_json(&self) -> Json {
      let on = (0..)
         .zip(TRIGGERS)
         .filter(|(bit, _)| self.triggers >> bit & 1 != 0)
         .map(|(_, trigger)| trigger);
      Json::object([
         ("expr", self.text.as_str().into()),
         ("used", names_from(&self.used)),
         ("triggers", self.triggers.into()),
         ("on", Json::array(on)),
         ("owner", self.owner.as_str().into()),
      ])
   }
}

/// The truth values an expression can have.
#[derive(Clone, Copy)]
struct Truth {
   yes: bool,
   no: bool,
}

/// What truth values an expression can have over its inputs' ranges.
fn truth(tree: &Expression, ranges: &Ranges, constants: &Constants, at: &str) -> Outcome<Truth> {
   let bounds = |tree: &Expression| interval(tree, ranges, constants, at, None);
   let of = |tree: &Expression| truth(tree, ranges, constants, at);

   Ok(match tree {
      Expression::Not(inner) => {
         let inner = of(inner)?;
         Truth {
            yes: inner.no,
            no: inner.yes,
         }
      }
      Expression::Binary("&&", a, b) => {
         let (a, b) = (of(a)?, of(b)?);
         Truth {
            yes: a.yes && b.yes,
            no: a.no || b.no,
         }
      }
      Expression::Binary("||", a, b) => {
         let (a, b) = (of(a)?, of(b)?);
         Truth {
            yes: a.yes || b.yes,
            no: a.no && b.no,
         }
      }
      Expression::Binary(operator @ ("<" | "<=" | ">" | ">=" | "==" | "!="), a, b) => {
         let (a, b) = (bounds(a)?, bounds(b)?);
         let is_one_value = a.0 == a.1 && a.1 == b.0 && b.0 == b.1;
         let is_apart = a.1 < b.0 || b.1 < a.0;
         let (always, never) = match *operator {
            "<" => (a.1 < b.0, a.0 >= b.1),
            "<=" => (a.1 <= b.0, a.0 > b.1),
            ">" => (a.0 > b.1, a.1 <= b.0),
            ">=" => (a.0 >= b.1, a.1 < b.0),
            "==" => (is_one_value, is_apart),
            _ => (is_apart, is_one_value),
         };
         Truth {
            yes: always || !never,
            no: !always,
         }
      }
      _ => {
         let (low, high) = bounds(tree)?;
         Truth {
            yes: low != 0 || high != 0,
            no: low <= 0 && 0 <= high,
         }
      }
   })
}

/// The triggers a list names, in the engine's order; all of them when there is no list.
fn wanted_triggers(on: Option<&Json>, at: &str) -> Outcome<Vec<(usize, &'static str)>> {
   let all = TRIGGERS.into_iter().enumerate();
   let Some(on) = on.filter(|on| !on.is_null()) else {
      return Ok(all.collect());
   };
   let is_trigger = |given: &Json| given.as_text().is_some_and(|name| TRIGGERS.contains(&name));
   let Some(given) = on
      .as_array()
      .filter(|given| !given.is_empty() && given.iter().all(is_trigger))
   else {
      refuse!("{at}.on: a list of triggers ({})", TRIGGERS.join(", "));
   };
   Ok(all
      .filter(|(_, trigger)| given.iter().any(|own| own.as_text() == Some(trigger)))
      .collect())
}

/// Compiles a rule. `on` limits it to some triggers.
pub fn compile_rule(
   text: &Json,
   on: Option<&Json>,
   owner: &str,
   scope: &WhenScope,
   at: &str,
) -> Outcome<Rule> {
   let wanted = wanted_triggers(on, at)?;
   let at = format!("{at}.when");
   let inputs: Vec<String> = scope.ranges.keys().cloned().collect();
   let names = Names {
      inputs: &inputs,
      constants: &scope.constants,
      functions: &[],
   };
   let tree = ruleset::parse(Some(text), names, &at)?;
   interval(&tree, &scope.ranges, &scope.constants, &at, None)?;
   let used = sorted_names(&tree);
   let mut ranges: Ranges = used
      .iter()
      .map(|name| (name.clone(), scope.ranges[name.as_str()]))
      .collect();
   let mut triggers = 0;

   for (number, trigger) in &wanted {
      let value = *number as i64;
      ranges.insert(TRIGGER_INPUT.to_string(), (value, value));
      let items = if ITEM_TRIGGERS.contains(trigger) {
         scope.ranges[ITEM_INPUT]
      } else {
         (0, 0)
      };
      ranges.insert(ITEM_INPUT.to_string(), items);

      if truth(&tree, &ranges, &scope.constants, &at)?.yes {
         triggers |= 1 << number;
      }
   }

   if triggers == 0 {
      let wanted: Vec<&str> = wanted.iter().map(|(_, trigger)| *trigger).collect();
      refuse!("{at}: {} can never hold on {}", repr(text), wanted.join(", "));
   }

   Ok(Rule {
      tree,
      text: plain(Some(text)),
      used,
      triggers,
      owner: owner.to_string(),
      scope: None,
   })
}
