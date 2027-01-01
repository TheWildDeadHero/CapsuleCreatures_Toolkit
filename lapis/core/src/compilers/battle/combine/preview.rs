//! What a combination would give, without its random parts, as the engine works it out.

use indexmap::IndexMap;

use super::preview_text::BEST_CHOOSER;
use super::results::{MATCHER_KINDS, MAX_WEIGHT, TYPE_KEY};
use super::scope::{AGGREGATES, CANDIDATE, COUNT_INPUT, RESULT};
use super::{
   ANY_MATCHER, COMBINE_VALUE_MAX, EVERY, ITEM_KEY, InputValues, LISTS_KEY, ListOffer, MAX_OPTIONS,
   MAX_QUANTITY, NO_EXPRESSION, PICK_CHOICES, PICK_ELSE, QUANTITY_KEY, RESULT_CHOOSER_KEY, RESULT_CHOOSERS,
   SLOT_KINDS, STATUSES, SlotInput, WEIGHT_KEY,
};
use crate::compilers::battle::CompiledBattle;
use crate::compilers::battle::common::{NONE8, is_true, name_of, number, part};
use crate::compilers::ruleset::{Roll, run_pipeline};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// The choice that draws one of a group.
const PICKS_AT_RANDOM: &str = PICK_CHOICES[2];

/// The pipeline of the odds, with its output.
const ODDS_PIPELINE: (&str, &str) = ("combine_odds", "odds");

/// The pipeline of the fee, with its output.
const FEE_PIPELINE: (&str, &str) = ("combine_fee", "fee");

/// What a slot of a combination is given in a preview.
#[derive(Clone, Debug)]
pub enum CombineInput {
   /// A creature's record.
   Record(Json),
   /// An item of the bag.
   Item {
      /// Its name.
      name: String,
      /// How many the bag holds; nothing for enough.
      held: Option<i64>,
   },
}

impl CombineInput {
   /// The record, when it is one.
   pub fn record(&self) -> Option<&Json> {
      match self {
         Self::Record(record) => Some(record),
         Self::Item { .. } => None,
      }
   }

   fn is_item(&self) -> bool {
      self.record().is_none()
   }
}

/// One result a combination may give.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombineOption {
   /// The rule it comes from.
   pub rule: usize,
   /// The species; nothing for a random one of a group.
   pub species: Option<String>,
   /// The group a random one is drawn from.
   pub group: Option<String>,
   /// Its level.
   pub level: i64,
   /// What it costs.
   pub fee: i64,
   /// Its weight among the results offered.
   pub weight: i64,
   /// Whether it comes only by chance.
   pub is_by_chance: bool,
}

/// What a combination would give.
#[derive(Clone, Debug, Default)]
pub struct CombinePreview {
   /// How it ends, one of [`STATUSES`].
   pub status: &'static str,
   /// The slot it fails at.
   pub slot: Option<usize>,
   /// How many items each slot takes; 0 for a record.
   pub quantities: Vec<i64>,
   /// The rule that gives the result, as far as it is known.
   pub rule: Option<usize>,
   /// The result.
   pub species: Option<String>,
   /// The group a random result is drawn from.
   pub group: Option<String>,
   /// The result's level.
   pub level: i64,
   /// The odds that the combination succeeds.
   pub odds: i64,
   /// The most it costs.
   pub fee: i64,
   /// The rules that come only by chance.
   pub chances: Vec<usize>,
   /// The results it may give, in order.
   pub options: Vec<CombineOption>,
   /// Who chooses among them, one of [`RESULT_CHOOSERS`].
   pub chooser: String,
   /// The moves the result chooses from.
   pub moves: Vec<String>,
   /// What the result's lists choose from.
   pub lists: Vec<ListOffer>,
}

/// What a rule gives.
#[derive(Clone, Debug, PartialEq, Eq)]
enum RuleResult {
   /// A species.
   Species(usize),
   /// A random one of several species of a group.
   Random { group: i64, among: Vec<usize> },
   /// Every one of some species.
   Every(Vec<usize>),
}

/// The inputs of a combination as its rules read them.
struct Given<'a> {
   method: &'a Json,
   /// The method's number.
   index: usize,
   values: InputValues,
   /// Each input's species; nothing for an item.
   species: Vec<Option<usize>>,
   /// What conditions over one record read of each input.
   records: Vec<InputValues>,
   /// Each input's item; 0 for a record.
   items: Vec<i64>,
}

fn failed(status: &str) -> &'static str {
   let known = STATUSES.iter().find(|own| **own == status);
   known.copied().unwrap_or(STATUSES[0])
}

/// The names of a candidate's values, as the result's.
fn as_result(values: InputValues) -> InputValues {
   let rename = |name: String| name.replacen(CANDIDATE, RESULT, 1);
   values
      .into_iter()
      .map(|(name, value)| (rename(name), value))
      .collect()
}

/// Every input with some more.
fn with(values: &InputValues, more: InputValues) -> InputValues {
   let mut all = values.clone();
   all.extend(more);
   all
}

/// Adds a result to those offered: a species once, a sure one before one by chance, none that weighs nothing.
fn offer(options: &mut Vec<CombineOption>, option: CombineOption) {
   if option.weight == 0 {
      return;
   }

   let same = options
      .iter()
      .position(|own| own.species.is_some() && own.species == option.species);

   match same {
      Some(own) if options[own].is_by_chance && !option.is_by_chance => options[own] = option,
      Some(_) => {}
      None if options.len() < MAX_OPTIONS => options.push(option),
      None => {}
   }
}

impl CompiledBattle {
   /// A combination method by name, with its number.
   pub(super) fn combine_method(&self, name: &str) -> Outcome<(usize, &Json)> {
      let mut methods = self.combine.methods.iter().enumerate();

      match methods.find(|(_, method)| name_of(method) == name) {
         Some(found) => Ok(found),
         None => {
            let names: Vec<&str> = self.combine.methods.iter().map(name_of).collect();
            refuse!("no combination method {} ({})", repr_text(name), names.join(", "))
         }
      }
   }

   /// The number of an item, from 1.
   fn given_item(&self, name: &str) -> Outcome<i64> {
      let items = self.names.entries("items");

      match items.iter().position(|own| own.as_text() == Some(name)) {
         Some(place) => Ok(place as i64 + 1),
         None => refuse!("{ITEM_KEY}: {} is not an item", repr_text(name)),
      }
   }

   /// What the expressions of a method read from some inputs.
   pub(super) fn combine_inputs(
      &self,
      method: &Json,
      inputs: &[CombineInput],
      context: &Json,
      game: &InputValues,
   ) -> Outcome<InputValues> {
      let roles = method.entries("roles").iter().filter_map(Json::as_text);
      let mut slots = Vec::new();

      for (index, (role, place)) in roles.zip(method.entries("records")).enumerate() {
         let slot = match (inputs.get(index), place.is_null()) {
            (Some(CombineInput::Item { name, .. }), _) => SlotInput::Item(self.given_item(name)?),
            (None, true) => SlotInput::Item(0),
            (input, _) => SlotInput::Record(input.and_then(CombineInput::record)),
         };
         slots.push((role, slot));
      }

      self.input_values(&slots, context, game)
   }

   /// What a pick reads from a species.
   fn candidate_values(&self, species: usize) -> InputValues {
      let fields = part(&self.species[species], "fields");
      let fields = self
         .species_fields
         .iter()
         .map(|field| (name_of(field).to_string(), number(fields, name_of(field))));
      let parts = self.species_parts(species).into_iter().chain(fields);
      parts
         .map(|(name, value)| (format!("{CANDIDATE}.{name}"), value))
         .collect()
   }

   /// What expressions read from a result; zeros while it is not known.
   pub(super) fn result_values(&self, species: Option<usize>) -> InputValues {
      let mut values = as_result(self.candidate_values(species.unwrap_or_default()));

      if species.is_none() {
         values.values_mut().for_each(|value| *value = 0);
      }

      values
   }

   /// The level of a result.
   pub(super) fn result_level(
      &self,
      method: &Json,
      values: &InputValues,
      species: Option<usize>,
   ) -> Outcome<i64> {
      let values = with(values, self.result_values(species));
      let level = self.combine_value(number(method, "level"), &values)?;
      Ok(level.min(number(&self.rules, "level_max")).max(1))
   }

   fn combine_pipeline(
      &self,
      (pipeline, output): (&str, &str),
      given: &Given<'_>,
      value: i64,
      result_level: i64,
   ) -> Outcome<i64> {
      let [_, average, lowest, highest, same] = AGGREGATES;
      let read = |name: &str| given.values.get(name).copied().unwrap_or_default();
      let mut inputs: IndexMap<String, i64> = [COUNT_INPUT, average, lowest, highest]
         .map(|name| (name.to_string(), read(name).max(1)))
         .into();
      let others = [
         ("method", given.index as i64),
         (same, read(same)),
         ("result_level", result_level),
         ("value", value.clamp(0, COMBINE_VALUE_MAX)),
      ];
      inputs.extend(others.map(|(name, value)| (name.to_string(), value)));
      let run = run_pipeline(&self.pipelines, pipeline, &inputs, None, Roll::Fixed(0), None)?;
      Ok(run.outputs.get(output).copied().unwrap_or_default())
   }

   fn result_fee(&self, given: &Given<'_>, species: usize, level: i64) -> Outcome<i64> {
      let mut values = with(&given.values, self.result_values(Some(species)));
      values.insert(format!("{RESULT}.level"), level);
      let value = self.combine_value(number(given.method, "fee"), &values)?;
      self.combine_pipeline(FEE_PIPELINE, given, value, level)
   }

   /// The level and the fee of a result; a random one costs the most its group can.
   fn price(&self, given: &Given<'_>, result: &RuleResult) -> Outcome<(i64, i64)> {
      let is_free = number(given.method, "fee") == NO_EXPRESSION;
      let level = |species| self.result_level(given.method, &given.values, species);

      match result {
         RuleResult::Species(species) => {
            let level = level(Some(*species))?;
            let fee = if is_free {
               0
            } else {
               self.result_fee(given, *species, level)?
            };
            Ok((level, fee))
         }
         RuleResult::Random { among, .. } | RuleResult::Every(among) => {
            let fee = |species: &usize| self.result_fee(given, *species, level(Some(*species))?);
            let fees = among.iter().filter(|_| !is_free).map(fee);
            let fees = fees.collect::<Outcome<Vec<i64>>>()?;
            Ok((level(None)?, fees.into_iter().max().unwrap_or_default()))
         }
      }
   }

   fn matches(&self, matcher: &Json, given: &Given<'_>, input: usize) -> Outcome<bool> {
      let [kind, field, value] = matcher.as_array().map(Vec::as_slice).unwrap_or_default() else {
         return Ok(false);
      };
      let whole = |value: &Json| value.as_integer().unwrap_or_default();
      let (field, value) = (whole(field) as usize, whole(value));
      let kind = MATCHER_KINDS
         .get(whole(kind) as usize)
         .copied()
         .unwrap_or_default();

      if kind == ANY_MATCHER {
         return Ok(true);
      }

      let Some(species) = given.species[input].filter(|_| kind != ITEM_KEY) else {
         return Ok(kind == ITEM_KEY && given.species[input].is_none() && given.items[input] == value);
      };
      let own = &self.species[species];
      Ok(match kind {
         "when" => self.rule_holds(&self.transform.rules[value as usize], &given.records[input])?,
         TYPE_KEY => own.entries("types").first().and_then(Json::as_integer) == Some(value),
         "field" => {
            let name = self.species_fields.get(field).map(name_of).unwrap_or_default();
            number(part(own, "fields"), name) == value
         }
         _ => species as i64 == value,
      })
   }

   /// Whether each input from one on finds a matcher of its own.
   fn places_inputs(
      &self,
      matchers: &[Json],
      given: &Given<'_>,
      input: usize,
      used: &mut [bool],
   ) -> Outcome<bool> {
      if input == given.species.len() {
         return Ok(true);
      }

      for (index, matcher) in matchers.iter().enumerate() {
         if used[index] || !self.matches(matcher, given, input)? {
            continue;
         }

         used[index] = true;

         if self.places_inputs(matchers, given, input + 1, used)? {
            return Ok(true);
         }

         used[index] = false;
      }

      Ok(false)
   }

   /// A species' value of a table's key.
   fn key_value(&self, table: &Json, species: usize) -> i64 {
      let own = &self.species[species];

      match table.text("key") {
         Some(TYPE_KEY) => own.entries("types").first().and_then(Json::as_integer),
         key => part(own, "fields").integer(key.unwrap_or_default()),
      }
      .unwrap_or_default()
   }

   /// What a table's group is called.
   fn group_name(&self, table: &Json, group: i64) -> String {
      let names = match table.text("key") {
         Some(TYPE_KEY) => self.names.entries("types"),
         key => {
            let field = self.species_fields.iter().find(|own| Some(name_of(own)) == key);
            field.map(|field| field.entries("values")).unwrap_or_default()
         }
      };
      let name = usize::try_from(group).ok().and_then(|group| names.get(group));
      name
         .and_then(Json::as_text)
         .map_or(group.to_string(), str::to_string)
   }

   /// The table of a rule.
   fn table_of<'a>(&self, method: &'a Json, rule: &Json) -> Option<&'a Json> {
      let place = usize::try_from(rule.integer("table")?).ok()?;
      part(method, "tables").as_object()?.values().nth(place)
   }

   fn table_result(&self, given: &Given<'_>, rule: &Json) -> Outcome<Option<RuleResult>> {
      let Some(table) = self.table_of(given.method, rule) else {
         return Ok(None);
      };
      let key = |slot: &Json| {
         let slot = slot.as_integer().or(slot.as_bool().map(i64::from))?;
         let species = given.species.get(usize::try_from(slot).ok()?).copied()??;
         Some(self.key_value(table, species))
      };
      let keys: Vec<Option<i64>> = table.entries("inputs").iter().map(key).collect();
      let [Some(first), Some(second)] = keys[..] else {
         return Ok(None);
      };
      let is_symmetric = is_true(table, "symmetric");
      let cell = table.entries("cells").iter().find_map(|cell| {
         let [a, b, group] = cell.as_array()?.as_slice() else {
            return None;
         };
         let pair = (a.as_integer()?, b.as_integer()?);
         let is_own = pair == (first, second) || (is_symmetric && pair == (second, first));
         group.as_integer().filter(|_| is_own)
      });
      let Some(group) = cell else {
         return Ok(None);
      };
      let pick = part(rule, "pick");
      let order = number(pick, "order");
      let order = Some(order).filter(|order| *order != NONE8);
      let order = order.and_then(|order| self.species_fields.get(order as usize));
      let species = 0..self.species.len();
      let mut members: Vec<usize> = species
         .filter(|species| self.key_value(table, *species) == group)
         .collect();
      members.sort_by_key(|species| {
         let place = order.map(|field| number(part(&self.species[*species], "fields"), name_of(field)));
         (place.unwrap_or(*species as i64), *species)
      });
      let condition = number(pick, "where");
      let mut fitting = Vec::new();

      for species in &members {
         let is_fit = condition == NO_EXPRESSION || {
            let values = with(&given.values, self.candidate_values(*species));
            self.combine_value(condition, &values)? != 0
         };

         if is_fit {
            fitting.push(*species);
         }
      }

      let otherwise = pick.text("else").unwrap_or(PICK_ELSE[0]);
      let (among, choose) = if fitting.is_empty() && otherwise != PICK_ELSE[0] {
         (members, otherwise)
      } else {
         (fitting, pick.text("choose").unwrap_or(PICK_CHOICES[0]))
      };
      let (Some(first), Some(last)) = (among.first().copied(), among.last().copied()) else {
         return Ok(None);
      };
      Ok(Some(match choose {
         EVERY => RuleResult::Every(among),
         PICKS_AT_RANDOM if among.len() > 1 => RuleResult::Random { group, among },
         choose if choose == PICK_CHOICES[1] => RuleResult::Species(last),
         _ => RuleResult::Species(first),
      }))
   }

   /// What a rule gives; nothing when it does not match.
   fn rule_result(&self, given: &Given<'_>, rule: &Json) -> Outcome<Option<RuleResult>> {
      match rule.text("kind") {
         Some("recipe") => {
            let matchers = rule.entries("matchers");
            let mut used = vec![false; matchers.len()];
            let is_match =
               matchers.len() == given.species.len() && self.places_inputs(matchers, given, 0, &mut used)?;
            let result = RuleResult::Species(number(rule, "result") as usize);
            Ok(is_match.then_some(result))
         }
         Some("expression") => {
            let value = self.combine_value(number(rule, "expr"), &given.values)?;
            let is_species = (1..=self.species.len() as i64).contains(&value);
            Ok(is_species.then(|| RuleResult::Species(value as usize - 1)))
         }
         _ => self.table_result(given, rule),
      }
   }

   fn option_of(
      &self,
      given: &Given<'_>,
      (index, rule): (usize, &Json),
      result: &RuleResult,
      is_sure: bool,
   ) -> Outcome<CombineOption> {
      let (level, fee) = self.price(given, result)?;
      let (species, group) = match result {
         RuleResult::Species(species) => (Some(*species), None),
         RuleResult::Random { group, .. } => (None, Some(*group)),
         RuleResult::Every(_) => (None, None),
      };
      let weight = match number(rule, WEIGHT_KEY) {
         NO_EXPRESSION => 1,
         expression => {
            // A random result is weighed before it is drawn.
            let mut values = with(&given.values, self.result_values(species));
            values.insert(format!("{RESULT}.level"), species.map_or(0, |_| level));
            self.combine_value(expression, &values)?.clamp(0, MAX_WEIGHT)
         }
      };
      let table = self.table_of(given.method, rule);
      Ok(CombineOption {
         rule: index,
         species: species.map(|species| name_of(&self.species[species]).to_string()),
         group: group
            .zip(table)
            .map(|(group, table)| self.group_name(table, group)),
         level,
         fee,
         weight,
         is_by_chance: !is_sure,
      })
   }

   /// What a method that offers its results gives, as far as it is known before a choice or a draw.
   fn settle(&self, given: &Given<'_>, made: &mut CombinePreview) -> Outcome<()> {
      let options = &made.options;

      if options.is_empty() {
         made.status = failed("refused");
         return Ok(());
      }

      // The first of the heaviest wins.
      let order = |place: usize| (options[place].weight, std::cmp::Reverse(place));
      let known = if made.chooser == BEST_CHOOSER {
         let sure = (0..options.len()).filter(|place| !options[*place].is_by_chance);
         sure.max_by_key(|place| order(*place))
      } else {
         (options.len() == 1 && !options[0].is_by_chance).then_some(0)
      };
      let fees = |may: &dyn Fn(usize) -> bool| {
         let fees = (0..options.len()).filter(|place| may(*place));
         fees.map(|place| options[place].fee).max().unwrap_or_default()
      };
      let Some(known) = known else {
         let fee = fees(&|_| true).max(0);
         made.level = self.result_level(given.method, &given.values, None)?;
         made.fee = fee;
         return Ok(());
      };
      let best = options[known].clone();
      // A heavier one that comes by chance may be taken instead.
      let others = fees(&|place| options[place].is_by_chance && order(place) > order(known));
      made.fee = best.fee.max(others);
      made.rule = Some(best.rule);
      made.species = best.species;
      made.group = best.group;
      made.level = best.level;
      Ok(())
   }

   /// Goes through the rules of a method in order.
   fn follow_rules(&self, given: &Given<'_>, made: &mut CombinePreview) -> Outcome<()> {
      let offers = made.chooser != RESULT_CHOOSERS[0];
      let mut uncertain_fee = 0;
      let mut matched = false;

      for (index, rule) in given.method.entries("rules").iter().enumerate() {
         let value = |key: &str| -> Outcome<Option<i64>> {
            match number(rule, key) {
               NO_EXPRESSION => Ok(None),
               expression => self.combine_value(expression, &given.values).map(Some),
            }
         };

         if value("when")? == Some(0) {
            continue;
         }

         let out_of = number(rule, "out_of");
         let chance = value("chance")?.unwrap_or(out_of);

         if chance <= 0 {
            continue;
         }

         let Some(result) = self.rule_result(given, rule)? else {
            continue;
         };
         let is_sure = chance >= out_of;

         if !is_sure {
            made.chances.push(index);
         }

         if let (true, RuleResult::Every(among)) = (offers, &result) {
            for species in among {
               let result = RuleResult::Species(*species);
               let option = self.option_of(given, (index, rule), &result, is_sure)?;
               offer(&mut made.options, option);
            }

            continue;
         }

         let option = self.option_of(given, (index, rule), &result, is_sure)?;
         offer(&mut made.options, option.clone());

         if offers {
            continue;
         }

         if !is_sure {
            matched = true;
            uncertain_fee = option.fee.max(uncertain_fee);
            continue;
         }

         made.level = option.level;
         made.fee = option.fee.max(uncertain_fee);
         made.rule = Some(index);
         made.species = option.species;
         made.group = option.group;
         return Ok(());
      }

      if offers {
         return self.settle(given, made);
      }

      if !matched {
         made.status = failed("refused");
         return Ok(());
      }

      // Only rules with a chance match: a draw gives one of them, or nothing.
      made.level = self.result_level(given.method, &given.values, None)?;
      made.fee = uncertain_fee;
      Ok(())
   }

   /// Checks the inputs, and reads them when they fit.
   fn read_inputs<'a>(
      &self,
      (index, method): (usize, &'a Json),
      inputs: &[CombineInput],
      context: &Json,
      game: &InputValues,
      made: &mut CombinePreview,
   ) -> Outcome<Option<Given<'a>>> {
      let count = inputs.len() as i64;

      if !(number(method, "min")..=number(method, "max")).contains(&count) {
         made.status = failed("wrong_count");
         return Ok(None);
      }

      let takes = method.entries("takes");
      let takes_item = |take: &Json| take.text("kind") == Some(SLOT_KINDS[1]);

      if takes
         .iter()
         .zip(inputs)
         .any(|(take, input)| takes_item(take) != input.is_item())
      {
         made.status = failed("bad_input");
         return Ok(None);
      }

      let mut items = Vec::new();
      let mut records = Vec::new();

      for input in inputs {
         items.push(match input {
            CombineInput::Item { name, .. } => self.given_item(name)?,
            CombineInput::Record(_) => 0,
         });
      }

      for input in inputs {
         records.push(match input.record() {
            Some(record) => self.record_values(record, context, game)?,
            None => InputValues::new(),
         });
      }

      for (slot, (take, rule)) in takes
         .iter()
         .zip(method.entries("slots"))
         .take(inputs.len())
         .enumerate()
      {
         let is_wrong_item =
            takes_item(take) && !is_true(take, "any") && !take.entries("items").contains(&items[slot].into());
         let rule = rule.as_integer().filter(|rule| *rule != NO_EXPRESSION);
         let is_unfit = is_wrong_item
            || match rule.and_then(|rule| self.transform.rules.get(rule as usize)) {
               Some(rule) => !self.rule_holds(rule, &records[slot])?,
               None => false,
            };

         if is_unfit {
            made.status = failed("unfit");
            made.slot = Some(slot);
            return Ok(None);
         }
      }

      let values = self.combine_inputs(method, inputs, context, game)?;

      for (slot, (take, input)) in takes.iter().zip(inputs).enumerate() {
         let wanted = match number(take, QUANTITY_KEY) {
            NO_EXPRESSION => 1,
            expression => self.combine_value(expression, &values)?,
         };
         let item = items[slot];
         let is_item = input.is_item();
         made
            .quantities
            .push(if is_item { wanted.clamp(1, MAX_QUANTITY) } else { 0 });
         // Slots that take one item share what there is of it.
         let taken = made.quantities.iter().zip(&items);
         let needed: i64 = taken
            .filter(|(_, own)| **own == item)
            .map(|(quantity, _)| quantity)
            .sum();

         if let CombineInput::Item { held: Some(held), .. } = input
            && needed > *held
         {
            made.status = failed("not_enough");
            made.slot = Some(slot);
            return Ok(None);
         }
      }

      let species = inputs
         .iter()
         .map(|input| input.record().map(|record| self.species_of(record)).transpose())
         .collect::<Outcome<Vec<Option<usize>>>>()?;
      Ok(Some(Given {
         method,
         index,
         values,
         species,
         records,
         items,
      }))
   }

   /// What a combination would give for some inputs, in the order of the slots.
   pub fn combine_preview(
      &self,
      name: &str,
      inputs: &[CombineInput],
      context: &Json,
      game: &InputValues,
   ) -> Outcome<CombinePreview> {
      let (index, method) = self.combine_method(name)?;
      let mut made = CombinePreview {
         status: STATUSES[0],
         chooser: method.text(RESULT_CHOOSER_KEY).unwrap_or_default().to_string(),
         ..CombinePreview::default()
      };
      let Some(given) = self.read_inputs((index, method), inputs, context, game, &mut made)? else {
         return Ok(made);
      };
      made.odds = match number(method, "odds") {
         NO_EXPRESSION => 1,
         expression => {
            let value = self.combine_value(expression, &given.values)?;
            self.combine_pipeline(ODDS_PIPELINE, &given, value, 1)?
         }
      };

      if made.odds <= 0 {
         made.status = failed("incompatible");
         return Ok(made);
      }

      self.follow_rules(&given, &mut made)?;
      let result = made.species.as_ref();
      let result = result.and_then(|name| self.species.iter().position(|own| name_of(own) == name));

      if let Some(result) = result {
         made.moves = self.move_candidates(method, result, inputs)?;

         if !method.entries(LISTS_KEY).is_empty() {
            made.lists = self.list_candidates(method, result, inputs, &given.values)?;
         }
      }

      Ok(made)
   }

   /// The numbers of the moves a record knows.
   pub(super) fn known_moves(&self, record: &Json) -> Outcome<Vec<i64>> {
      let names = self.names.entries("moves");
      let number = |own: &Json| match (own, names.iter().position(|name| name == own)) {
         (_, Some(place)) => Ok(place as i64),
         (Json::Text(_), None) => refuse!("{} is not in list", repr(own)),
         _ => crate::compilers::battle::growth::as_whole(own),
      };
      record.entries("moves").iter().map(number).collect()
   }
}

#[cfg(test)]
mod tests {
   use super::super::scope::INPUT_PARTS;
   use super::*;

   fn option(species: &str, weight: i64, is_by_chance: bool) -> CombineOption {
      CombineOption {
         rule: 0,
         species: Some(species.to_string()),
         group: None,
         level: 1,
         fee: 0,
         weight,
         is_by_chance,
      }
   }

   #[test]
   fn offers_each_species_once() {
      let mut options = Vec::new();
      offer(&mut options, option("A", 1, true));
      offer(&mut options, option("B", 0, false));
      offer(&mut options, option("A", 3, false));
      offer(&mut options, option("A", 5, false));
      assert_eq!(options, [option("A", 3, false)]);
   }

   #[test]
   fn a_candidate_becomes_the_result() {
      let values = InputValues::from([(format!("{CANDIDATE}.{}", INPUT_PARTS[0]), 4)]);
      assert_eq!(as_result(values).get("result.species"), Some(&4));
   }
}
