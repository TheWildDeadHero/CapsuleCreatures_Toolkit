//! What a combination's result chooses from: the moves of its sources and the entries of its lists.

use super::lists::{LIST_NAMES, MAX_CANDIDATES, OWN_NAMES, PLACES};
use super::preview::CombineInput;
use super::{ANY_INPUT, ENTRY, ENTRY_PARTS, InputValues, LISTS_KEY, NO_EXPRESSION, RESULT};
use crate::compilers::battle::CompiledBattle;
use crate::compilers::battle::common::{is_true, name_of, number, part, plain};
use crate::compilers::battle::growth::as_whole;
use crate::error::Outcome;
use crate::json::Json;

/// An entry a list offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListEntry {
   /// What it is called.
   pub name: String,
   /// How much of it carries over.
   pub amount: i64,
}

/// What one list of a method offers the result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListOffer {
   /// The list's role.
   pub role: String,
   /// The most entries that are chosen.
   pub limit: i64,
   /// Who chooses.
   pub chooser: String,
   /// The entries.
   pub entries: Vec<ListEntry>,
}

/// What a record has for the role of a list and for the amounts beside it, an element for each place.
struct Held {
   values: Vec<i64>,
   amounts: Vec<i64>,
}

impl Held {
   /// How much there is of an entry.
   fn amount_of(&self, value: i64, by_place: bool) -> i64 {
      if by_place {
         let place = usize::try_from(value).ok();
         return place
            .and_then(|place| self.values.get(place))
            .copied()
            .unwrap_or_default();
      }

      let own = self
         .values
         .iter()
         .zip(&self.amounts)
         .filter(|(own, _)| **own == value);
      own.map(|(_, amount)| *amount).max().unwrap_or_default()
   }
}

impl CompiledBattle {
   /// The moves a method's sources gather for a result, in their order, each once.
   pub(super) fn move_candidates(
      &self,
      method: &Json,
      result: usize,
      inputs: &[CombineInput],
   ) -> Outcome<Vec<String>> {
      let species = &self.species[result];
      let records = inputs.iter().filter_map(CombineInput::record);
      let known = records
         .map(|record| self.known_moves(record))
         .collect::<Outcome<Vec<_>>>()?;
      let own = self.combine.combine_moves.get(result);
      let own = own.map(Vec::as_slice).unwrap_or_default();
      let learned: Vec<i64> = species
         .entries("learnset")
         .iter()
         .filter_map(|entry| entry.as_array()?.get(1)?.as_integer())
         .collect();
      let teachable = species.entries("teachable").iter().filter_map(Json::as_integer);
      let teachable: Vec<i64> = teachable.collect();
      let is_known = |known_move: &i64| known.iter().any(|moves| moves.contains(known_move));
      let mut gathered: Vec<i64> = Vec::new();

      for source in part(method, "moves").entries("sources") {
         if !is_true(source, "on") {
            continue;
         }

         let kind = source.text("kind").unwrap_or_default();
         let listed: Option<&[i64]> = match kind {
            "combine_moves" => Some(own),
            "shared_level_up" => Some(&learned),
            "teachable_known" => Some(&teachable),
            _ => None,
         };
         let slot = number(source, "from_slot");
         let found: Vec<i64> = match listed {
            // One input's moves in its order, those the source knows of.
            _ if slot != ANY_INPUT => {
               let one = usize::try_from(slot).ok().and_then(|slot| known.get(slot));
               let one = one.into_iter().flatten().copied();
               one.filter(|own| listed.is_none_or(|listed| listed.contains(own)))
                  .collect()
            }
            None => known.iter().flatten().copied().collect(),
            Some(listed) => {
               let is_taken = |own: &i64| match kind {
                  "combine_moves" => is_true(source, "all") || is_known(own),
                  "shared_level_up" => known.iter().all(|moves| moves.contains(own)),
                  _ => is_known(own),
               };
               listed.iter().copied().filter(is_taken).collect()
            }
         };
         let limit = number(source, "limit");
         let mut taken = 0;

         for own in found {
            if gathered.contains(&own) || gathered.len() as i64 >= MAX_CANDIDATES {
               continue;
            }

            if limit != 0 && taken >= limit {
               break;
            }

            gathered.push(own);
            taken += 1;
         }
      }

      let names = self.names.entries("moves");
      let name = |own: i64| {
         usize::try_from(own)
            .ok()
            .and_then(|own| names.get(own))
            .map(plain_name)
      };
      Ok(gathered.into_iter().filter_map(name).collect())
   }

   /// The elements of a role in a record; 0 where there are none.
   fn list_elements(&self, value: Option<&Json>, count: usize) -> Outcome<Vec<i64>> {
      let mut elements = match value {
         Some(by_stat @ Json::Object(_)) => {
            let own = self.stats.iter().map(|stat| by_stat.get(name_of(stat)));
            own.map(|value| value.map_or(Ok(0), as_whole))
               .collect::<Outcome<Vec<i64>>>()?
         }
         Some(Json::Array(values)) => values.iter().map(as_whole).collect::<Outcome<Vec<i64>>>()?,
         _ => Vec::new(),
      };
      elements.resize(count, 0);
      Ok(elements)
   }

   /// What an entry of a list is called; its number without a name.
   fn entry_name(&self, list: &Json, value: i64) -> String {
      let number = if list.text("entries") == Some(PLACES) {
         value + 1
      } else {
         value
      };
      let kind = list.text("name_kind").unwrap_or(LIST_NAMES[0]);
      let place = usize::try_from(number - 1).ok();
      let name = place.and_then(|place| match kind {
         OWN_NAMES => list.entries("names").get(place).map(plain_name),
         "species" => self.species.get(place).map(|own| name_of(own).to_string()),
         kind => self.names.entries(kind).get(place).map(plain_name),
      });
      name.unwrap_or(number.to_string())
   }

   /// What each of a method's lists offers a result.
   pub(super) fn list_candidates(
      &self,
      method: &Json,
      result: usize,
      inputs: &[CombineInput],
      values: &InputValues,
   ) -> Outcome<Vec<ListOffer>> {
      let mut values = values.clone();
      let level = self.result_level(method, &values, Some(result))?;
      values.extend(self.result_values(Some(result)));
      values.insert(format!("{RESULT}.level"), level);
      let lists = method.entries(LISTS_KEY).iter();
      lists
         .map(|list| self.list_offer(list, inputs, &mut values))
         .collect()
   }

   fn list_offer(
      &self,
      list: &Json,
      inputs: &[CombineInput],
      values: &mut InputValues,
   ) -> Outcome<ListOffer> {
      let count = usize::try_from(number(list, "count")).unwrap_or_default();
      let role = list.text("role").unwrap_or_default();
      let amounts = list.text("amounts");
      let by_place = list.text("entries") == Some(PLACES);
      let held = |record: &Json| -> Outcome<Held> {
         let amounts = match amounts {
            Some(amounts) => self.list_elements(record.get(amounts), count)?,
            None => vec![1; count],
         };
         let values = self.list_elements(record.get(role), count)?;
         Ok(Held { values, amounts })
      };
      let usual = |role: &str| {
         let custom = self.layout.custom.iter().find(|own| own.name == role);
         vec![custom.map_or(0, |own| own.default); count]
      };
      // A new record's entries are its roles' usual values.
      let own = Held {
         values: usual(role),
         amounts: amounts.map_or(vec![1; count], usual),
      };
      let slot = number(list, "from_slot");
      let records = inputs.iter().filter_map(CombineInput::record).zip(0..);
      let read = records.filter(|(_, place)| slot == ANY_INPUT || *place == slot);
      let read = read
         .map(|(record, _)| held(record))
         .collect::<Outcome<Vec<Held>>>()?;
      let mut seen: Vec<i64> = Vec::new();
      let mut entries = Vec::new();

      for record in &read {
         let offered = if by_place {
            (0..count as i64).collect()
         } else {
            record.values.clone()
         };

         for value in offered {
            let is_empty = value == 0 && !by_place;

            if seen.contains(&value) || is_empty || entries.len() as i64 >= MAX_CANDIDATES {
               continue;
            }

            seen.push(value);
            let got: Vec<i64> = read
               .iter()
               .map(|record| record.amount_of(value, by_place))
               .collect();
            let best = got.iter().max().copied().unwrap_or_default();
            let holders = got.iter().filter(|amount| **amount > 0).count() as i64;
            let parts = [
               value,
               best,
               got.iter().sum(),
               holders,
               own.amount_of(value, by_place),
            ];
            let amount = match number(list, "amount") {
               NO_EXPRESSION => best,
               expression => {
                  let parts = ENTRY_PARTS.iter().zip(parts);
                  values.extend(parts.map(|(part, value)| (format!("{ENTRY}.{part}"), value)));
                  self.combine_value(expression, values)?
               }
            };

            if amount >= i64::from(!by_place) {
               entries.push(ListEntry {
                  name: self.entry_name(list, value),
                  amount: amount.min(number(list, "top")),
               });
            }
         }
      }

      Ok(ListOffer {
         role: role.to_string(),
         limit: number(list, "limit"),
         chooser: list.text("chooser").unwrap_or_default().to_string(),
         entries,
      })
   }
}

fn plain_name(name: &Json) -> String {
   plain(Some(name))
}
