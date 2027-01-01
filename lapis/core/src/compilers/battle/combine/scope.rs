//! What the expressions of combinations, nurseries and calls can name.

use std::collections::HashSet;
use std::rc::Rc;

use super::{ENTRY, ENTRY_PARTS, ITEM_KEY, LISTS_KEY, MethodRecord, ValueExpression};
use crate::compilers::battle::common::{NONE16, constant_name, name_of, names_of, number, pair_of, part};
use crate::compilers::battle::field::{
   FLAG_RANGE, GAME_REFERENCE_KINDS, GameReference, PASSIVE_INPUT, is_written, move_word, passive_word,
};
use crate::compilers::battle::growth::{Growth, InputSource, RolePart, WhenScope};
use crate::compilers::battle::progression::sorted_names;
use crate::compilers::ruleset::{self, Constants, Names, Range, Ranges, interval};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// What the inputs together give.
pub const AGGREGATES: [&str; 5] = ["level_sum", "level_avg", "level_min", "level_max", "same_species"];

/// The input that is the number of records.
pub const COUNT_INPUT: &str = "count";

/// What every record gives besides its roles.
pub const INPUT_PARTS: [&str; 3] = ["species", "base", "type"];

/// The species a table's pick looks at.
pub const CANDIDATE: &str = "cand";

/// The species a combination makes.
pub const RESULT: &str = "result";

/// Before the word of a species.
pub const SPECIES_WORD: &str = "sp.";

/// Before the word of a type.
pub const TYPE_WORD: &str = "type.";

/// Most expressions of a battle's combinations.
const MAX_EXPRESSIONS: usize = NONE16 as usize - 1;

/// The word for having a type.
pub fn has_type_word(name: &str) -> String {
   format!("has_type.{}", constant_name(name).to_lowercase())
}

/// What the names of combinations come from.
#[derive(Clone, Copy)]
pub struct WordSource<'a> {
   /// The compiled species.
   pub species: &'a [Json],
   /// The species fields.
   pub species_fields: &'a [Json],
   /// The names of the types.
   pub types: &'a [String],
   /// The names of the moves.
   pub moves: &'a [String],
   /// The names of the passives.
   pub passives: &'a [String],
   /// The flags and variables expressions read.
   pub references: &'a [GameReference],
   /// The number of items.
   pub item_count: i64,
   /// The highest level.
   pub level_max: i64,
}

impl WordSource<'_> {
   /// The ranges of [`INPUT_PARTS`]; `least` is the lowest species number.
   fn part_ranges(&self, least: i64) -> [Range; 3] {
      let species = (least, self.species.len() as i64);
      [species, species, (0, (self.types.len() as i64 - 1).max(0))]
   }

   /// The words for species, types and the values of species fields.
   fn words(&self) -> Vec<(String, i64)> {
      let word = |prefix: &str, name: &str| format!("{prefix}{}", constant_name(name).to_lowercase());
      let species = (1..).zip(self.species);
      let species = species.map(|(number, own)| (word(SPECIES_WORD, name_of(own)), number));
      let types = (0..).zip(self.types);
      let types = types.map(|(number, name)| (word(TYPE_WORD, name), number));
      let mut words: Vec<(String, i64)> = species.chain(types).collect();

      for field in self.species_fields {
         let values = (0..).zip(field.entries("values"));
         words.extend(values.map(|(number, value)| {
            let value = value.as_text().unwrap_or_default();
            (format!("{}.{value}", name_of(field)), number)
         }));
      }

      words
   }
}

/// What a slot's requirement can name: a growth rule's names, and those of combinations.
pub fn requirement_scope(when: &WhenScope, source: &WordSource<'_>) -> WhenScope {
   let mut scope = when.clone();
   let mut add = |name: &str, range: Range, input: InputSource| {
      if !scope.ranges.contains_key(name) && !scope.constants.contains_key(name) {
         scope.add(name, range, input);
      }
   };

   for name in source.moves {
      add(&move_word(name), FLAG_RANGE, InputSource::KnownMove);
   }

   add(
      PASSIVE_INPUT,
      (0, source.passives.len() as i64),
      InputSource::Passive,
   );

   for reference in source.references {
      add(&reference.input(), reference.range(), InputSource::GameState);
   }

   for (name, range) in INPUT_PARTS.into_iter().zip(source.part_ranges(1)) {
      add(name, range, InputSource::Part);
   }

   for name in source.types {
      add(&has_type_word(name), FLAG_RANGE, InputSource::HasType);
   }

   let passives = (1..).zip(source.passives);
   let mut words: indexmap::IndexMap<String, i64> = passives
      .map(|(number, name)| (passive_word(name), number))
      .collect();
   words.extend(source.words());

   for (word, value) in words {
      if !scope.ranges.contains_key(&word) {
         scope.constants.entry(word).or_insert(value);
      }
   }

   scope
}

/// Whether a slot's record gives an input of a requirement by itself.
pub fn is_slot_input(source: InputSource) -> bool {
   matches!(
      source,
      InputSource::Role
         | InputSource::Stat
         | InputSource::KnownMove
         | InputSource::Passive
         | InputSource::HasType
   )
}

/// What an expression is for: some moments have more to name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpressionKind {
   /// Only the inputs.
   Base,
   /// The species a pick looks at.
   Pick,
   /// The result and its level.
   Fee,
   /// The result, whose level is not known yet.
   Level,
   /// An entry of a list, and the result.
   Entry,
}

/// What a method's expressions can name.
pub struct CombineScope {
   roles: Vec<String>,
   item_roles: HashSet<String>,
   record: Rc<WhenScope>,
   type_words: HashSet<String>,
   /// The inputs with their ranges.
   ranges: Ranges,
   constants: Rc<Constants>,
   at: String,
   candidate: Ranges,
   result: Ranges,
   entry: Ranges,
   level_max: i64,
   most_records: i64,
}

/// The slots a scope is for.
pub struct ScopeSlots<'a> {
   /// The roles.
   pub roles: &'a [&'a str],
   /// Each one's place among those for records; nothing for an item slot.
   pub places: &'a [Option<usize>],
   /// The fewest slots that are filled.
   pub least: usize,
}

impl CombineScope {
   /// Collects the names of a method.
   pub fn of_method(
      method: &MethodRecord<'_>,
      growth: &Growth,
      record: Rc<WhenScope>,
      source: &WordSource<'_>,
      at: &str,
   ) -> Outcome<Self> {
      let slots = ScopeSlots {
         roles: &method.roles,
         places: &method.records,
         least: method.least as usize,
      };
      Self::new(&slots, growth, record, source, at)
   }

   /// Collects the names of some slots.
   pub fn new(
      slots: &ScopeSlots<'_>,
      growth: &Growth,
      record: Rc<WhenScope>,
      source: &WordSource<'_>,
      at: &str,
   ) -> Outcome<Self> {
      let when = &growth.scope;
      let most = slots.places.iter().flatten().count() as i64;
      let pairs = |prefix: &str, least: i64| -> Ranges {
         let parts = INPUT_PARTS.into_iter().zip(source.part_ranges(least));
         let fields = source.species_fields.iter();
         let fields = fields.map(|field| (name_of(field), (0, number(field, "max"))));
         parts
            .chain(fields)
            .map(|(name, range)| (format!("{prefix}.{name}"), range))
            .collect()
      };
      let mut scope = Self {
         roles: slots.roles.iter().map(|role| role.to_string()).collect(),
         item_roles: HashSet::new(),
         record,
         type_words: source.types.iter().map(|name| has_type_word(name)).collect(),
         ranges: Ranges::new(),
         constants: Rc::default(),
         at: at.to_string(),
         candidate: pairs(CANDIDATE, 1),
         result: pairs(RESULT, 1),
         entry: Ranges::new(),
         level_max: source.level_max,
         most_records: most,
      };

      for (role, place) in slots.roles.iter().zip(slots.places) {
         if place.is_none() {
            scope.item_roles.insert(role.to_string());
            scope.add(&format!("{role}.{ITEM_KEY}"), (0, source.item_count))?;
            continue;
         }

         for (name, part) in when.roles.values().flatten() {
            if matches!(part, RolePart::Whole | RolePart::High | RolePart::Low) {
               scope.add(&format!("{role}.{name}"), when.ranges[name])?;
            }
         }

         for (name, range) in INPUT_PARTS.into_iter().zip(source.part_ranges(0)) {
            scope.add(&format!("{role}.{name}"), range)?;
         }

         for field in source.species_fields {
            scope.add(&format!("{role}.{}", name_of(field)), (0, number(field, "max")))?;
         }
      }

      let least = slots.places[..slots.least].iter().flatten().count() as i64;
      scope.add(COUNT_INPUT, (least, most))?;

      for name in AGGREGATES {
         let highest = match name {
            "level_sum" => source.level_max * most,
            "same_species" => 1,
            _ => source.level_max,
         };
         scope.add(name, (0, highest))?;
      }

      for context in growth.transformation.entries("contexts") {
         scope.add(name_of(context), pair_of(part(context, "range")))?;
      }

      let mut constants = when.constants.clone();

      for (word, value) in source.words() {
         if scope.ranges.contains_key(&word) {
            continue;
         }

         if constants.get(&word).is_some_and(|other| *other != value) {
            refuse!("{at}: the word {} names two values; rename one", repr_text(&word));
         }

         constants.insert(word, value);
      }

      for (word, value) in &scope.record.constants {
         if !scope.ranges.contains_key(word) && !constants.contains_key(word) {
            constants.insert(word.clone(), *value);
         }
      }

      scope.constants = Rc::new(constants);
      Ok(scope)
   }

   /// Adds an input, which must be new.
   pub fn add(&mut self, name: &str, range: Range) -> Outcome<()> {
      if self.ranges.insert(name.to_string(), range).is_some() {
         refuse!(
            "{}: {} names two inputs (a record role and a species field, or a part); rename one",
            self.at,
            repr_text(name)
         );
      }

      Ok(())
   }

   /// Adds an input, or gives one another range.
   pub fn set(&mut self, name: &str, range: Range) {
      self.ranges.insert(name.to_string(), range);
   }

   /// Sets what the amount of a list's entry can name.
   pub fn set_entry(&mut self, values: Range, highest: i64) -> Outcome<()> {
      if self.roles.iter().any(|role| role == ENTRY) {
         refuse!(
            "{}: a method with {LISTS_KEY} has no slot role {} (a list's amount reads {ENTRY}.*)",
            self.at,
            repr_text(ENTRY)
         );
      }

      let records = self.most_records;
      let ranges = [
         values,
         (0, highest),
         (0, highest * records),
         (0, records),
         (0, highest),
      ];
      self.entry = ENTRY_PARTS
         .into_iter()
         .zip(ranges)
         .map(|(name, range)| (format!("{ENTRY}.{name}"), range))
         .collect();
      Ok(())
   }

   /// The range of a name that only expressions using it have: a stat or known move of a slot, a flag of the game or
   /// a type.
   fn read_name(&self, name: &str, kind: ExpressionKind) -> Option<Range> {
      let (head, tail) = name.split_once('.')?;

      if self.item_roles.contains(head) {
         return None;
      }

      if self.roles.iter().any(|role| role == head) {
         let source = self.record.sources.get(tail)?;
         return is_slot_input(*source).then(|| self.record.ranges[tail]);
      }

      let is_state = self.record.sources.get(name) == Some(&InputSource::GameState);

      if GAME_REFERENCE_KINDS.contains(&head) && is_state {
         return Some(self.record.ranges[name]);
      }

      let is_read = match kind {
         ExpressionKind::Pick => head == CANDIDATE,
         ExpressionKind::Level | ExpressionKind::Fee | ExpressionKind::Entry => head == RESULT,
         ExpressionKind::Base => false,
      };
      (is_read && self.type_words.contains(tail)).then_some(FLAG_RANGE)
   }

   /// The inputs of an expression.
   fn view(&self, kind: ExpressionKind, text: &str) -> Ranges {
      let mut ranges = self.ranges.clone();
      let mut extend = |more: &Ranges| ranges.extend(more.iter().map(|(name, range)| (name.clone(), *range)));
      let level = Ranges::from_iter([(format!("{RESULT}.level"), (1, self.level_max))]);

      match kind {
         ExpressionKind::Base => {}
         ExpressionKind::Pick => extend(&self.candidate),
         ExpressionKind::Level => extend(&self.result),
         ExpressionKind::Fee => {
            extend(&self.result);
            extend(&level);
         }
         ExpressionKind::Entry => {
            extend(&self.result);
            extend(&level);
            extend(&self.entry);
         }
      }

      for name in dotted_names(text) {
         if ranges.contains_key(name) || self.constants.contains_key(name) {
            continue;
         }

         if let Some(range) = self.read_name(name, kind) {
            ranges.insert(name.to_string(), range);
         }
      }

      ranges
   }

   /// Compiles an expression and returns its number.
   pub fn compile(
      &self,
      text: &Json,
      kind: ExpressionKind,
      expressions: &mut Vec<ValueExpression>,
      owner: &str,
      at: &str,
   ) -> Outcome<i64> {
      let Some(shown) = text.as_text().filter(|_| is_written(text)) else {
         refuse!("{at}: an expression (the ruleset language)");
      };
      let ranges = self.view(kind, shown);
      let inputs: Vec<String> = ranges.keys().cloned().collect();
      let names = Names {
         inputs: &inputs,
         constants: &self.constants,
         functions: &[],
      };
      let tree = ruleset::parse_text(shown, names, at)?;
      let range = interval(&tree, &ranges, &self.constants, at, None)?;
      expressions.push(ValueExpression {
         used: sorted_names(&tree),
         tree,
         text: shown.to_string(),
         range,
         owner: owner.to_string(),
         constants: self.constants.clone(),
      });

      if expressions.len() > MAX_EXPRESSIONS {
         refuse!("{at}: more than {MAX_EXPRESSIONS} combination expressions");
      }

      Ok(expressions.len() as i64 - 1)
   }
}

/// The names with dots in a text.
fn dotted_names(text: &str) -> Vec<&str> {
   let is_word = |c: char| c.is_alphanumeric() || c == '_';
   let word_end = |from: usize| {
      text[from..]
         .find(|c| !is_word(c))
         .map_or(text.len(), |length| from + length)
   };
   let mut names = Vec::new();
   let mut start = 0;

   while let Some(offset) = text[start..].find(|c: char| c.is_ascii_alphabetic() || c == '_') {
      start += offset;
      let mut end = word_end(start);
      let mut is_dotted = false;

      while text[end..].starts_with('.') && word_end(end + 1) > end + 1 {
         end = word_end(end + 1);
         is_dotted = true;
      }

      if is_dotted {
         names.push(&text[start..end]);
      }

      start = end;
   }

   names
}

/// The names of the species fields, for messages.
pub fn field_names(fields: &[Json], otherwise: &str) -> String {
   crate::compilers::battle::common::joined(names_of(fields), otherwise)
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn finds_dotted_names() {
      assert_eq!(dotted_names("a.b + 1x.y*c - d. e.f.g"), ["a.b", "x.y", "e.f.g"]);
      assert!(dotted_names("level + 1.").is_empty());
   }
}
