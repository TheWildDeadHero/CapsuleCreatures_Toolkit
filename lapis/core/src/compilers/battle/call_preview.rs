//! What a call would be, before anything is drawn, as the engine works it out.

use indexmap::IndexMap;

use super::CompiledBattle;
use super::call::{ARRIVES, CALL_PARTS, METHODS_KEY, MOMENTS, RECORDS, call_entry};
use super::combine::{COMBINE_VALUE_MAX, InputValues, NO_EXPRESSION, SlotInput};
use super::common::{U16_MAX, number};
use crate::error::Outcome;
use crate::json::Json;

/// The moment that does not count the call as answered.
const UNANSWERED: &str = MOMENTS[1];

/// Who calls whom, and what else the expressions read.
#[derive(Clone, Debug, Default)]
pub struct Call {
   /// The contact's record.
   pub callee: Json,
   /// The party member's record.
   pub caller: Option<Json>,
   /// The values of [`CALL_PARTS`] before the call; 0 for those left out.
   pub parts: InputValues,
   /// The values of the context.
   pub context: Json,
   /// The flags and variables of the game.
   pub game: InputValues,
}

/// A chance: how many in how many, or always.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallOdds {
   /// How many; nothing for always.
   pub value: Option<i64>,
   /// In how many.
   pub out_of: i64,
}

impl CallOdds {
   fn text(self) -> String {
      match self.value {
         Some(value) => format!("{} in {}", value.min(self.out_of), self.out_of),
         None => "always".to_string(),
      }
   }
}

/// What a call would be.
#[derive(Clone, Debug, PartialEq)]
pub struct CallPreview {
   /// Whether the condition holds.
   pub holds: bool,
   /// The chance of an answer.
   pub odds: CallOdds,
   /// What it costs.
   pub fee: i64,
   /// The steps until the contact arrives and the chance that it does; nothing when it does not set out.
   pub arrival: Option<(i64, CallOdds)>,
   /// The steps until the next call.
   pub rest: i64,
   /// The new values of the contact's roles by moment.
   pub changes: Vec<(&'static str, IndexMap<String, i64>)>,
}

impl CallPreview {
   /// The preview as one line.
   pub fn text(&self) -> String {
      let mut parts = Vec::new();

      if !self.holds {
         parts.push("the condition does not hold".to_string());
      }

      parts.push(format!("odds {}", self.odds.text()));
      parts.push(format!("fee {}", self.fee));
      parts.push(format!("rest {} steps", self.rest));

      if let Some((after, odds)) = self.arrival {
         parts.push(format!("arrives after {after} steps, {}", odds.text()));
      }

      for (moment, roles) in self.changes.iter().filter(|(_, roles)| !roles.is_empty()) {
         let roles: Vec<String> = roles
            .iter()
            .map(|(role, value)| format!("{role} {value}"))
            .collect();
         parts.push(format!("{moment}: {}", roles.join(", ")));
      }

      parts.join("; ")
   }
}

impl CompiledBattle {
   /// The value of an expression of the calls; nothing when there is none.
   fn call_value(
      &self,
      expression: i64,
      call: &Call,
      record: &Json,
      parts: &InputValues,
      most: i64,
   ) -> Outcome<Option<i64>> {
      if expression == NO_EXPRESSION {
         return Ok(None);
      }

      let slots = [
         (RECORDS[0], SlotInput::Record(Some(record))),
         (RECORDS[1], SlotInput::Record(call.caller.as_ref())),
      ];
      let mut values = self.input_values(&slots, &call.context, &call.game)?;
      values.extend(CALL_PARTS.map(|part| {
         let value = parts.get(part).copied().unwrap_or_default();
         (part.to_string(), value)
      }));
      let value = self.combine_value(expression, &values)?;
      Ok(Some(value.clamp(0, COMBINE_VALUE_MAX).min(most)))
   }

   /// What a call would be with a method: whether it may be made, its chances, price, times and changes.
   pub fn call_preview(&self, method: &str, call: &Call) -> Outcome<CallPreview> {
      let method = call_entry(&self.calls, METHODS_KEY, &method.into())?;
      let before = &call.parts;
      let mut answered = before.clone();
      let calls = before.get(CALL_PARTS[0]).copied().unwrap_or_default();
      // An answered call counts before anything it changes.
      answered.insert(CALL_PARTS[0].to_string(), (calls + 1).min(U16_MAX));
      let value = |key: &str, parts: &InputValues, most: i64| {
         self.call_value(number(method, key), call, &call.callee, parts, most)
      };
      let mut changes = Vec::new();

      for (moment, rows) in MOMENTS.into_iter().zip(method.entries("changes")) {
         let parts = if moment == UNANSWERED { before } else { &answered };
         let mut record = call.callee.clone();
         let mut made = IndexMap::new();

         for row in rows.as_array().into_iter().flatten() {
            let role = row.text("role_name").unwrap_or_default();
            let value = self.call_value(number(row, "value"), call, &record, parts, number(row, "top"))?;
            let value = value.unwrap_or_default();
            record.set(role, value);
            made.insert(role.to_string(), value);
         }

         changes.push((moment, made));
      }

      let holds = value("requires", before, COMBINE_VALUE_MAX)? != Some(0);
      let odds = CallOdds {
         value: value("odds", before, COMBINE_VALUE_MAX)?,
         out_of: number(method, "out_of"),
      };
      let fee = value("fee", before, COMBINE_VALUE_MAX)?.unwrap_or_default();
      let arrival = if number(method, "flags") & ARRIVES == 0 {
         None
      } else {
         let after = value("after", &answered, U16_MAX)?.unwrap_or_default();
         let odds = CallOdds {
            value: value("arrive_odds", &answered, COMBINE_VALUE_MAX)?,
            out_of: number(method, "arrive_out_of"),
         };
         Some((after, odds))
      };
      let rest = value("rest", before, U16_MAX)?.unwrap_or_default();
      Ok(CallPreview {
         holds,
         odds,
         fee,
         arrival,
         rest,
         changes,
      })
   }
}
