//! The damage calculator: one hit with everything that changes it, and every step that gave its damage.

use std::collections::HashMap;

use crate::battle::damage::{Battler, DEFAULT_LEVEL, DamageCase, DamageTrace, PERCENT};
use crate::battle::rules::StatInput;
use crate::compilers::battle::common::NONE8;
use crate::compilers::battle::turn::MAX_POSITIONS;
use crate::json::Json;
use crate::studio::battle::{Desk, NONE_TEXT, choice_of, chosen, column, row};
use crate::studio::form::{CellForm, Element, Input, Row};

/// The choice of the passive a creature has anyway.
const OWN_PASSIVE: &str = "(species' first)";

/// The highest damage roll; the engine keeps it inside each roll's span.
const MOST_ROLL: i64 = 255;

/// How many fields stand beside each other.
const FIELDS_PER_ROW: usize = 3;

const ATTACKER: &str = "attacker";
const DEFENDER: &str = "defender";
const MOVE: &str = "move";
const LEVEL: &str = "level";
const DEFENDER_LEVEL: &str = "defender_level";
const ROLL: &str = "roll";
const WEATHER: &str = "weather";
const STATUS: &str = "status";
const PASSIVE: &str = "passive";
const ITEM: &str = "item";
const ATTACKER_TRAIT: &str = "attacker_trait";
const DEFENDER_TRAIT: &str = "defender_trait";
const GENES: &str = "genes";
const TRAINING: &str = "training";
const HP: &str = "hp";
const OFFENSE_STAGE: &str = "offense_stage";
const DEFENSE_STAGE: &str = "defense_stage";
const ATTACKER_VOLATILE: &str = "attacker_volatile";
const DEFENDER_VOLATILE: &str = "defender_volatile";
const ATTACKER_SIDE: &str = "attacker_side";
const DEFENDER_SIDE: &str = "defender_side";
const DEFENDER_ACTIVE: &str = "defender_active";
const CRITICAL: &str = "crit";
const SPREAD: &str = "spread";

/// What a field is called.
enum Title {
   /// The game's word for a concept.
   Word(&'static str),
   /// The game's word for a concept, of the defender.
   OfDefender(&'static str),
   Text(&'static str),
}

/// The fields as they are shown.
const FIELDS: [(&str, Title); 22] = [
   (ATTACKER, Title::Text("Attacker")),
   (DEFENDER, Title::Text("Defender")),
   (MOVE, Title::Word("move")),
   (LEVEL, Title::Word("level")),
   (DEFENDER_LEVEL, Title::OfDefender("level")),
   (ROLL, Title::Text("Roll")),
   (WEATHER, Title::Word("weather")),
   (STATUS, Title::Word("status")),
   (PASSIVE, Title::Word("passive")),
   (ITEM, Title::Word("item")),
   (ATTACKER_TRAIT, Title::Word("trait")),
   (DEFENDER_TRAIT, Title::OfDefender("trait")),
   (GENES, Title::Word("genes")),
   (TRAINING, Title::Word("training")),
   (HP, Title::Text("HP %")),
   (OFFENSE_STAGE, Title::Text("Offense stage")),
   (DEFENSE_STAGE, Title::Text("Defense stage")),
   (ATTACKER_VOLATILE, Title::Text("Attacker volatile")),
   (DEFENDER_VOLATILE, Title::Text("Defender volatile")),
   (ATTACKER_SIDE, Title::Text("Attacker side")),
   (DEFENDER_SIDE, Title::Text("Defender side")),
   (DEFENDER_ACTIVE, Title::Text("Defender side battlers")),
];

/// The fields that can hold nothing, with the list each names an entry of.
const OPTIONAL: [(&str, &str); 9] = [
   (WEATHER, "weathers"),
   (STATUS, "statuses"),
   (ITEM, "items"),
   (ATTACKER_TRAIT, "traits"),
   (DEFENDER_TRAIT, "traits"),
   (ATTACKER_VOLATILE, "volatiles"),
   (DEFENDER_VOLATILE, "volatiles"),
   (ATTACKER_SIDE, "side_conditions"),
   (DEFENDER_SIDE, "side_conditions"),
];

const TRACE_COLUMNS: [&str; 5] = ["Step", "Variable", "Before", "Value", "What it does"];

/// A name that is picked.
#[derive(Clone, Debug, Default)]
struct Pick {
   options: Vec<String>,
   value: String,
}

/// A number that is set.
#[derive(Clone, Copy, Debug)]
struct Amount {
   value: i64,
   range: (i64, i64),
}

/// The calculator.
pub struct Calculator {
   picks: HashMap<&'static str, Pick>,
   amounts: HashMap<&'static str, Amount>,
   is_critical: bool,
   is_spread: bool,
   result: Option<Result<DamageTrace, String>>,
   /// The state of the battle's documents the result is of.
   seen: Vec<u64>,
}

impl Pick {
   /// Takes new options; what was picked stays while it is one of them.
   fn offer(&mut self, options: Vec<String>, first: Option<&String>) {
      if !options.contains(&self.value) {
         self.value = first.cloned().unwrap_or_default();
      }

      self.options = options;
   }
}

impl Amount {
   fn new(value: i64, lowest: i64, highest: i64) -> Self {
      Self {
         value,
         range: (lowest, highest),
      }
   }

   fn fit(&mut self, range: (i64, i64)) {
      self.range = range;
      self.value = self.value.min(range.1).max(range.0);
   }
}

fn names_of(names: &Json, list: &str) -> Vec<String> {
   let names = names.entries(list).iter();
   names
      .filter_map(|name| name.as_text().map(str::to_string))
      .collect()
}

impl Default for Calculator {
   fn default() -> Self {
      let amounts = [
         (LEVEL, Amount::new(DEFAULT_LEVEL, 1, DEFAULT_LEVEL)),
         (DEFENDER_LEVEL, Amount::new(0, 0, DEFAULT_LEVEL)),
         (ROLL, Amount::new(0, 0, MOST_ROLL)),
         (GENES, Amount::new(0, 0, 0)),
         (TRAINING, Amount::new(0, 0, 0)),
         (HP, Amount::new(PERCENT, 1, PERCENT)),
         (OFFENSE_STAGE, Amount::new(0, 0, 0)),
         (DEFENSE_STAGE, Amount::new(0, 0, 0)),
         (DEFENDER_ACTIVE, Amount::new(1, 1, MAX_POSITIONS as i64)),
      ];
      Self {
         picks: HashMap::new(),
         amounts: HashMap::from(amounts),
         is_critical: false,
         is_spread: false,
         result: None,
         seen: Vec::new(),
      }
   }
}

impl Calculator {
   fn offer(&mut self, id: &'static str, options: Vec<String>, first: usize) {
      let fallback = options.get(first).or(options.first()).cloned();
      self
         .picks
         .entry(id)
         .or_default()
         .offer(options, fallback.as_ref());
   }

   fn fit(&mut self, id: &str, range: (i64, i64)) {
      if let Some(amount) = self.amounts.get_mut(id) {
         amount.fit(range);
      }
   }

   /// Follows the battle data, and computes again when it changed.
   pub fn refresh(&mut self, desk: &Desk) {
      let now = desk.project.revisions();

      if self.seen == now {
         return;
      }

      self.seen = now;
      let most_level = desk.project.level_max();
      self.fit(LEVEL, (1, most_level));
      self.fit(DEFENDER_LEVEL, (0, most_level));
      let inputs = desk.project.stat_inputs();

      for (id, input) in [(GENES, StatInput::Gene), (TRAINING, StatInput::Training)] {
         let held = inputs.iter().find(|(own, _)| *own == input);
         self.fit(id, (0, held.map_or(0, |(_, most)| *most)));
      }

      // While the data does not compile, the last choices stay.
      if let Ok(compiled) = desk.project.compile(None) {
         let species = names_of(&compiled.names, "species");
         let moves = names_of(&compiled.names, "moves");
         let is_damaging = |index: &usize| {
            let category = compiled.moves.get(*index).and_then(|own| own.integer("category"));
            let category = category.and_then(|own| compiled.categories.get(usize::try_from(own).ok()?));
            category.is_some_and(|category| category.integer("offense") != Some(NONE8))
         };
         let moves = moves.into_iter().enumerate();
         let moves = moves
            .filter(|(index, _)| is_damaging(index))
            .map(|(_, name)| name);
         self.offer(MOVE, moves.collect(), 0);
         self.offer(ATTACKER, species.clone(), 0);
         self.offer(DEFENDER, species, 1);

         for (id, list) in OPTIONAL {
            let mut options = vec![NONE_TEXT.to_string()];
            options.extend(names_of(&compiled.names, list));
            self.offer(id, options, 0);
         }

         let mut passives = vec![OWN_PASSIVE.to_string()];
         passives.extend(names_of(&compiled.names, "passives"));
         self.offer(PASSIVE, passives, 0);
      }

      self.calculate(desk);
   }

   fn picked(&self, id: &str) -> Option<String> {
      let value = &self.picks.get(id)?.value;
      chosen(value)
         .filter(|value| *value != OWN_PASSIVE)
         .map(str::to_string)
   }

   fn amount(&self, id: &str) -> i64 {
      self.amounts.get(id).map_or(0, |amount| amount.value)
   }

   fn case(&self) -> DamageCase {
      let picked = |id: &str| self.picked(id);
      let all = |id: &str| picked(id).into_iter().collect();
      let level = self.amount(LEVEL);
      let attacker = Battler {
         species: picked(ATTACKER).unwrap_or_default(),
         level,
         own_trait: picked(ATTACKER_TRAIT),
         passive: picked(PASSIVE),
         status: picked(STATUS),
         item: picked(ITEM),
         volatiles: all(ATTACKER_VOLATILE),
         side_conditions: all(ATTACKER_SIDE),
         side_active: None,
      };
      let defender = Battler {
         species: picked(DEFENDER).unwrap_or_default(),
         level: match self.amount(DEFENDER_LEVEL) {
            0 => level,
            own => own,
         },
         own_trait: picked(DEFENDER_TRAIT),
         volatiles: all(DEFENDER_VOLATILE),
         side_conditions: all(DEFENDER_SIDE),
         side_active: Some(self.amount(DEFENDER_ACTIVE)),
         ..Battler::default()
      };
      DamageCase {
         attacker,
         defender,
         move_name: picked(MOVE).unwrap_or_default(),
         roll: self.amount(ROLL),
         is_critical: self.is_critical,
         is_spread: self.is_spread,
         weather: picked(WEATHER),
         genes: self.amount(GENES),
         training: self.amount(TRAINING),
         hp_percent: self.amount(HP),
         offense_stage: self.amount(OFFENSE_STAGE),
         defense_stage: self.amount(DEFENSE_STAGE),
      }
   }

   fn calculate(&mut self, desk: &Desk) {
      let name = self.picked(MOVE).unwrap_or_default();

      if let Some((offense, defense)) = desk.project.move_stage_ranges(&name) {
         self.fit(OFFENSE_STAGE, offense);
         self.fit(DEFENSE_STAGE, defense);
      }

      let case = self.case();
      let is_ready = !case.attacker.species.is_empty() && !case.move_name.is_empty();
      self.result = is_ready.then(|| {
         desk
            .project
            .damage_trace(&case)
            .map_err(|problem| problem.to_string())
      });
   }

   fn field(&self, desk: &Desk, id: &'static str, title: &Title) -> Option<Element> {
      let label = match title {
         Title::Word(concept) => desk.word(concept),
         Title::OfDefender(concept) => format!("Defender {}", desk.word(concept)),
         Title::Text(text) => text.to_string(),
      };

      if let Some(amount) = self.amounts.get(id) {
         let (lowest, highest) = amount.range;
         let is_held = ![GENES, TRAINING].contains(&id) || highest > 0;
         let number = Element::number(id, label, amount.value, lowest, highest);
         let number = if id == DEFENDER_LEVEL {
            number.lowest_as("same")
         } else {
            number
         };
         return is_held.then_some(number);
      }

      let empty = Pick::default();
      let pick = self.picks.get(id).unwrap_or(&empty);
      Some(choice_of(id, &label, &pick.value, &pick.options))
   }

   /// Everything it shows.
   pub fn form(&self, desk: &Desk) -> Element {
      let fields: Vec<Element> = FIELDS
         .iter()
         .filter_map(|(id, title)| self.field(desk, id, title))
         .collect();
      let mut elements: Vec<Element> = fields
         .chunks(FIELDS_PER_ROW)
         .enumerate()
         .map(|(at, fields)| row(&format!("calculator.{at}"), fields.to_vec()))
         .collect();
      elements.push(row(
         "calculator.checks",
         vec![
            Element::check(CRITICAL, "Critical hit", self.is_critical),
            Element::check(SPREAD, "Spread", self.is_spread),
         ],
      ));
      let (damage, inputs, steps) = match &self.result {
         None => (String::new(), String::new(), Vec::new()),
         Some(Err(problem)) => (format!("No result: {problem}"), String::new(), Vec::new()),
         Some(Ok(trace)) => (damage_text(trace), inputs_text(trace), trace_rows(trace)),
      };
      let columns = TRACE_COLUMNS.map(|title| (title, CellForm::Text));
      elements.push(Element::heading("damage", damage));
      elements.push(Element::text("inputs", inputs));
      elements.push(Element::table("trace", "", columns, steps).growing());
      column("calculator", elements).growing()
   }

   /// Takes what the user did with one of its elements. Tells whether it was one.
   pub fn input(&mut self, desk: &Desk, id: &str, input: &Input) -> bool {
      if let Some(amount) = self.amounts.get_mut(id) {
         let (lowest, highest) = amount.range;
         amount.value = input.number().unwrap_or(amount.value).min(highest).max(lowest);
      } else if let Some(pick) = self.picks.get_mut(id) {
         pick.value = input.text().unwrap_or(&pick.value).to_string();
      } else {
         match id {
            CRITICAL => self.is_critical = input.flag(),
            SPREAD => self.is_spread = input.flag(),
            _ => return false,
         }
      }

      self.calculate(desk);
      true
   }
}

fn damage_text(trace: &DamageTrace) -> String {
   let mut text = format!("Damage {}", trace.damage);

   if let Some(tier) = &trace.decisive {
      text.push_str(&format!(" (decisive type tier {tier}: no pipeline runs)"));
   }

   if trace.hit_type != trace.own_type {
      text.push_str(&format!(
         "; hits as {} (move_type point; its own type: {})",
         trace.hit_type, trace.own_type
      ));
   }

   text
}

fn inputs_text(trace: &DamageTrace) -> String {
   let inputs = trace.inputs.iter().map(|(name, value)| format!("{name} {value}"));
   format!("Inputs: {}", inputs.collect::<Vec<_>>().join(", "))
}

fn trace_rows(trace: &DamageTrace) -> Vec<Row> {
   let rows = trace.steps.iter().enumerate().map(|(at, step)| {
      let cells = [
         step.index.to_string(),
         step.variable.clone(),
         step.before.map_or(String::new(), |before| before.to_string()),
         step.value.to_string(),
         step.text.clone(),
      ];
      Row::new(at.to_string(), cells)
   });
   rows.collect()
}
