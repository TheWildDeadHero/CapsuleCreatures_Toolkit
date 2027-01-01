//! Experience, how creatures learn, and how the engine makes the records of new ones.

use std::rc::Rc;

use indexmap::IndexMap;

use super::common::{check_keys, integer, joined, name_of, number, pair, part, position};
use super::layout::{Layout, highest, is_retired, role_id};
use super::turn::MAX_PARTIES;
use crate::compilers::ruleset::contract::BATTLE_CONSTANTS;
use crate::compilers::ruleset::{
   self, Constants, Expression, Names, Range, Ranges, Ruleset, check_range, clamp, evaluate, interval,
};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// The highest rank of a battle that gives none.
pub const DEFAULT_RANK_MAX: i64 = 1;

/// Highest reward: every party's together stays in 32 bits.
pub const MAX_REWARD: i64 = 0x7FFF_FFFF / MAX_PARTIES;

/// Most experience.
pub const MAX_EXPERIENCE: i64 = 0xFF_FFFF;

/// The lowest highest level.
pub const MIN_LEVEL_MAX: i64 = 2;

/// The highest highest level.
pub const MAX_LEVEL_MAX: i64 = 255;

/// The highest level of a battle that gives none.
pub const DEFAULT_LEVEL_MAX: i64 = MAX_LEVEL_MAX;

/// What happens when a creature with every move slot full learns a move.
pub const LEARN_ON_FULL: [&str; 3] = ["skip", "request", "replace_oldest"];

/// Which moves of its learnset a new creature knows.
pub const DEFAULT_MOVE_RULES: [&str; 2] = ["last_n_by_level", "first_n"];

/// Who shares experience.
pub const EXP_SHARES: [&str; 3] = ["faced", "active", "party"];

/// Which sides get experience.
pub const EXP_RECEIVERS: [&str; 2] = ["human_side", "opposing_sides"];

/// Which creatures count as another owner's.
pub const EXP_OUTSIDERS: [&str; 2] = ["never", OWNER_ID];

/// The role that says whose a creature is.
const OWNER_ID: &str = "owner_id";

/// The bound of a random range that is the role's highest value.
pub const BOUND_MAX: &str = "max";

/// The bound of a random range that is the last trait or passive slot.
pub const BOUND_LAST: &str = "last";

/// The roles that have a last value.
pub const LAST_ROLES: [&str; 2] = ["trait", "passive_selector"];

/// How a role of a new record gets its value.
pub const GENERATION_KINDS: [&str; 6] = [
   "random",
   "wide",
   CONSTANT,
   "passive_slot",
   DERIVED,
   "wide_low_first",
];

/// A role with one value for every creature.
pub const CONSTANT: &str = "constant";

/// A role computed from others.
pub const DERIVED: &str = "derived";

/// The key of a role with a random value.
pub const RANDOM_RANGE: &str = "random_range";

/// The orders two draws are put together in, and the kinds they make.
pub const WIDE_ORDERS: [(&str, &str); 2] = [("high_first", "wide"), ("low_first", "wide_low_first")];

/// What a role that is computed on read can be.
pub const UNSTORED_KINDS: [&str; 2] = [DERIVED, CONSTANT];

/// Before the name of a species field in a derived role's expression.
pub const SPECIES_PREFIX: &str = "species.";

/// The input of a derived role that is the position in the role.
pub const DERIVED_ELEMENT: &str = "element";

/// Most generation entries.
pub const MAX_GENERATION: usize = 32;

/// The roles the engine sets itself when it makes a record.
pub const GENERATED_BY_ENGINE: [&str; 4] = ["species_key", "level", "experience", "moves"];

/// Values of one draw.
const ONE_DRAW_SPAN: i64 = 1 << 16;

/// Values of two draws.
const TWO_DRAW_SPAN: i64 = 1 << 32;

/// The widest role an expression reads whole.
pub const MAX_WHOLE_BITS: i64 = 31;

/// Bits of a half of a wider role.
pub const HALF_BITS: i64 = 16;

/// The highest value of a half.
pub const HALF_MASK: i64 = 0xFFFF;

/// The constant that is the number of traits.
const TRAIT_COUNT: &str = "TRAIT_COUNT";

/// The keys of the learning rules.
const LEARN_KEYS: [&str; 2] = ["on_full", "default_moves"];

/// The keys of the experience rules.
const EXPERIENCE_KEYS: [&str; 3] = ["share", "receivers", "outsider"];

/// The keys of a generation entry.
const GENERATION_KEYS: [&str; 6] = ["role", RANDOM_RANGE, CONSTANT, DERIVED, "range", "order"];

/// The names of the growth curves.
pub fn growth_names(source: Option<&Json>, at: &str) -> Outcome<Vec<String>> {
   match source
      .and_then(Json::as_object)
      .filter(|source| !source.is_empty())
   {
      Some(source) => Ok(source.keys().cloned().collect()),
      None => refuse!("{at}: growth must map names to expressions"),
   }
}

/// The experience of every level, by growth curve.
pub fn compile_growth(source: &Json, ruleset: &Ruleset, level_max: i64, at: &str) -> Outcome<Vec<Vec<i64>>> {
   let curves = source.as_object().into_iter().flatten();
   let table = |(name, text): (&String, &Json)| {
      let at = format!("{at}: growth.{name}");
      ruleset::growth_table(
         Some(text),
         &ruleset.constants,
         level_max,
         &at,
         (0, MAX_EXPERIENCE),
      )
   };
   curves.map(table).collect()
}

/// The position of a choice, or of its default when the key is missing.
fn choice(source: &Json, key: &str, missing: Option<usize>, options: &[&str], at: &str) -> Outcome<usize> {
   let given = source.get(key);
   let found = if given.is_none() {
      missing
   } else {
      position(options, given)
   };

   match found {
      Some(index) => Ok(index),
      None => refuse!(
         "{at}.{key}: must be one of {}, got {}",
         options.join(", "),
         repr(part(source, key))
      ),
   }
}

/// Refuses rules without a choice that has no default.
fn require_choice(source: &Json, key: &str, options: &[&str], at: &str) -> Outcome<()> {
   if !source.has(key) {
      refuse!("{at}.{key}: required (one of {}; no default)", options.join(", "));
   }

   Ok(())
}

/// The rules, or empty ones when there are none.
pub(super) fn source_or_empty(source: Option<&Json>) -> Json {
   source
      .filter(|source| !source.is_null())
      .cloned()
      .unwrap_or_else(|| Json::Object(Default::default()))
}

/// Compiles how creatures learn moves.
pub fn compile_learn(source: Option<&Json>, at: &str) -> Outcome<Json> {
   let source = source_or_empty(source);
   let at = format!("{at}: learn");
   check_keys(&source, &LEARN_KEYS, &at)?;
   require_choice(&source, "default_moves", &DEFAULT_MOVE_RULES, &at)?;
   let on_full = choice(&source, "on_full", Some(0), &LEARN_ON_FULL, &at)?;
   let default_moves = choice(&source, "default_moves", None, &DEFAULT_MOVE_RULES, &at)?;
   Ok(Json::object([
      ("on_full", on_full.into()),
      ("default_moves", default_moves.into()),
   ]))
}

/// Compiles who gets experience.
pub fn compile_exp_policy(source: Option<&Json>, layout: &Layout, at: &str) -> Outcome<Json> {
   let source = source_or_empty(source);
   let at = format!("{at}: exp_policy");
   check_keys(&source, &EXPERIENCE_KEYS, &at)?;
   require_choice(&source, "share", &EXP_SHARES, &at)?;
   let share = choice(&source, "share", None, &EXP_SHARES, &at)?;
   let receivers = choice(&source, "receivers", Some(0), &EXP_RECEIVERS, &at)?;
   let outsider = choice(&source, "outsider", Some(0), &EXP_OUTSIDERS, &at)?;

   if EXP_OUTSIDERS[outsider] == OWNER_ID && layout.role(OWNER_ID).is_none() {
      refuse!("{at}.outsider: \"owner_id\" compares the owner_id role, which the layout does not hold");
   }

   Ok(Json::object([
      ("share", share.into()),
      ("receivers", receivers.into()),
      ("outsider", outsider.into()),
   ]))
}

/// A role an expression reads, or a half of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleInput {
   /// The role.
   pub role: String,
   /// How far its value is shifted down.
   pub shift: i64,
   /// The highest value left.
   pub highest: i64,
}

/// The roles a derived role's expression reads: those with one value, wide ones as two halves.
pub fn role_inputs(layout: &Layout) -> IndexMap<String, RoleInput> {
   let mut inputs = IndexMap::new();

   for name in layout.role_names() {
      let Some(role) = layout.role(name).filter(|role| role.count == 1) else {
         continue;
      };
      let input = |shift: i64, highest: i64| RoleInput {
         role: name.to_string(),
         shift,
         highest,
      };

      if role.width > MAX_WHOLE_BITS {
         inputs.insert(format!("{name}_hi"), input(HALF_BITS, HALF_MASK));
         inputs.insert(format!("{name}_lo"), input(0, HALF_MASK));
      } else {
         inputs.insert(name.to_string(), input(0, highest(role.width)));
      }
   }

   inputs
}

/// The formula of a derived role.
#[derive(Clone, Debug)]
pub struct DerivedFormula {
   /// Its tree.
   pub tree: Expression,
   /// Its text.
   pub text: String,
   /// The range its value is kept in.
   pub range: Range,
   /// The range its value can have before.
   pub bounds: Range,
   /// The inputs it reads, sorted.
   pub used: Vec<String>,
   /// The constants it can name.
   pub constants: Rc<Constants>,
}

impl DerivedFormula {
   /// The value for some inputs.
   pub fn run(&self, values: &mut IndexMap<String, i64>, element: i64) -> Outcome<i64> {
      values.insert(DERIVED_ELEMENT.to_string(), element);
      Ok(clamp(
         evaluate(&self.tree, values, &self.constants, None)?,
         self.range,
      ))
   }

   fn to_json(&self) -> Json {
      Json::object([
         ("expr", self.text.as_str().into()),
         ("range", pair(self.range)),
         ("bounds", pair(self.bounds)),
         ("used", Json::array(self.used.iter().map(String::as_str))),
      ])
   }
}

/// How the roles of new records get their values.
#[derive(Clone, Debug, Default)]
pub struct Generation {
   /// An entry per role.
   pub entries: Vec<Json>,
   /// The formulas of the derived ones, by their `derived` number.
   pub formulas: Vec<DerivedFormula>,
}

impl Generation {
   /// The entries with their formulas, as a value.
   pub fn to_json(&self) -> Json {
      Json::array(self.entries.iter().map(|entry| {
         let mut shown = entry.clone();

         if let Some(formula) = self.formula(entry) {
            shown.set("formula", formula.to_json());
         }

         shown
      }))
   }

   /// The formula of an entry, when it is derived.
   pub fn formula(&self, entry: &Json) -> Option<&DerivedFormula> {
      let is_derived = kind_of(entry) == DERIVED;
      self
         .formulas
         .get(number(entry, DERIVED) as usize)
         .filter(|_| is_derived)
   }
}

/// The kind of a compiled entry.
pub fn kind_of(entry: &Json) -> &'static str {
   GENERATION_KINDS[number(entry, "kind") as usize]
}

/// The number of a kind.
fn kind_number(kind: &str) -> i64 {
   GENERATION_KINDS
      .iter()
      .position(|own| *own == kind)
      .unwrap_or_default() as i64
}

/// The names in a tree, sorted.
pub(super) fn sorted_names(tree: &Expression) -> Vec<String> {
   let mut names: Vec<String> = tree.variables().into_iter().map(str::to_string).collect();
   names.sort_unstable();
   names
}

/// The ruleset's constants with the battle's own.
pub(super) fn battle_constants(ruleset: &Ruleset, rules: &Json) -> Constants {
   let mut constants = (*ruleset.constants).clone();

   for (name, rule) in BATTLE_CONSTANTS {
      constants.insert(name.to_string(), number(rules, rule));
   }

   constants
}

/// What generation entries are compiled with.
pub struct GenerationScope<'a> {
   /// The record's layout.
   pub layout: &'a Layout,
   /// The ruleset.
   pub ruleset: &'a Ruleset,
   /// The compiled rules.
   pub rules: &'a Json,
   /// How many traits there are.
   pub traits: i64,
   /// More roles the engine fills in: those resources are kept in.
   pub filled: Vec<&'a str>,
   /// The species fields.
   pub species_fields: &'a [Json],
}

/// A role of a generation entry.
struct Target<'a> {
   name: &'a str,
   id: i64,
   count: i64,
   highest: i64,
}

/// A bound of a random range.
#[derive(Clone, Copy, PartialEq)]
enum Bound {
   Number(i64),
   LastSlot,
}

impl GenerationScope<'_> {
   fn role<'a>(&self, entry: &'a Json, at: &str) -> Outcome<Target<'a>> {
      let Some(name) = entry.text("role") else {
         refuse!("{at}.role: names a record role");
      };

      if GENERATED_BY_ENGINE.contains(&name) || self.filled.contains(&name) {
         refuse!(
            "{at}.role: {} is set by the engine when it makes a record ({})",
            repr_text(name),
            joined(GENERATED_BY_ENGINE.iter().chain(&self.filled), "")
         );
      }

      let (id, count) = match (self.layout.any_role(name), role_id(name)) {
         (Some(role), _) => (role.id, role.count),
         (None, Some(id)) if !is_retired(name) => (id as i64, self.layout.counts[id]),
         _ => refuse!(
            "{at}.role: {} is neither an engine role nor a custom role of the layout",
            repr_text(name)
         ),
      };
      Ok(Target {
         name,
         id,
         count,
         highest: self.layout.highest_value(name),
      })
   }

   fn bound(&self, value: &Json, role: &Target<'_>, at: &str) -> Outcome<Bound> {
      match value.as_text() {
         Some(BOUND_MAX) => Ok(Bound::Number(role.highest)),
         Some(BOUND_LAST) => match role.name {
            "trait" => Ok(Bound::Number(self.traits - 1)),
            name if LAST_ROLES.contains(&name) => Ok(Bound::LastSlot),
            _ => refuse!(
               "{at}: {} is the last value of {}",
               repr_text(BOUND_LAST),
               LAST_ROLES.join(" or ")
            ),
         },
         _ => Ok(Bound::Number(integer(value, 0, role.highest, at)?)),
      }
   }

   /// Sets the kind and values of a role with a random value. False when no trait can be drawn.
   fn set_random(&self, entry: &Json, role: &Target<'_>, made: &mut Json, at: &str) -> Outcome<bool> {
      let place = format!("{at}.{RANDOM_RANGE}");
      let Some([low, high]) = entry
         .get(RANDOM_RANGE)
         .and_then(Json::as_array)
         .map(Vec::as_slice)
      else {
         refuse!("{place}: [lo, hi]");
      };
      let lowest = self.bound(low, role, &format!("{place}[0]"))?;
      let highest = self.bound(high, role, &format!("{place}[1]"))?;

      if highest == Bound::LastSlot {
         if lowest != Bound::Number(0) {
            refuse!("{place}: the passive slots start at 0");
         }

         made.set("kind", kind_number("passive_slot"));
      } else if role.name == "trait" && high.as_text() == Some(BOUND_LAST) && self.traits == 0 {
         return Ok(false);
      } else {
         let (Bound::Number(lowest), Bound::Number(highest)) = (lowest, highest) else {
            refuse!("{place}: [lo, hi] with lo <= hi");
         };

         if lowest > highest {
            refuse!("{place}: [lo, hi] with lo <= hi");
         }

         let span = highest - lowest + 1;
         made.set("value", lowest);

         if span <= ONE_DRAW_SPAN {
            made.set("kind", kind_number("random"));
            made.set("span", span);
         } else if span & (span - 1) == 0 && span <= TWO_DRAW_SPAN {
            let given = entry.get("order").map_or(Some(WIDE_ORDERS[0].0), Json::as_text);
            let order = WIDE_ORDERS.iter().find(|(own, _)| Some(*own) == given);
            let Some((_, kind)) = order else {
               refuse!(
                  "{at}.order: one of {}, got {}",
                  joined(WIDE_ORDERS.map(|(own, _)| own), ""),
                  repr(part(entry, "order"))
               );
            };
            made.set("kind", kind_number(kind));
            made.set("span", span - 1);
         } else {
            refuse!(
               "{place}: more than {ONE_DRAW_SPAN} values must be a power of two of them (two draws), got {span}"
            );
         }
      }

      let kind = GENERATION_KINDS[number(made, "kind") as usize];

      if entry.has("order") && !WIDE_ORDERS.iter().any(|(_, wide)| *wide == kind) {
         refuse!("{at}.order: only a wide random_range (two draws) has a draw order");
      }

      Ok(true)
   }

   fn derived(
      &self,
      entry: &Json,
      role: &Target<'_>,
      ranges: &mut Ranges,
      constants: &Rc<Constants>,
      at: &str,
   ) -> Outcome<DerivedFormula> {
      let range = match entry.get("range") {
         None => (0, role.highest),
         given => check_range(given, constants, &format!("{at}.range"))?,
      };

      if range.0 < 0 || range.1 > role.highest {
         refuse!(
            "{at}.range: must lie within [0, {}] (the role's values)",
            role.highest
         );
      }

      ranges.insert(DERIVED_ELEMENT.to_string(), (0, (role.count - 1).max(0)));
      let inputs: Vec<String> = ranges.keys().cloned().collect();
      let names = Names {
         inputs: &inputs,
         constants,
         functions: &[],
      };
      let at = format!("{at}.{DERIVED}");
      let tree = ruleset::parse(entry.get(DERIVED), names, &at)?;
      let bounds = interval(&tree, ranges, constants, &at, None)?;
      Ok(DerivedFormula {
         text: entry.text(DERIVED).unwrap_or_default().to_string(),
         range,
         bounds,
         used: sorted_names(&tree),
         constants: constants.clone(),
         tree,
      })
   }
}

/// Compiles how the roles of new records get their values.
pub fn compile_generation(
   source: Option<&Json>,
   scope: &GenerationScope<'_>,
   at: &str,
) -> Outcome<Generation> {
   let at = format!("{at}: generation");
   let given = source.filter(|source| !source.is_null());
   let entries = given.map_or(Some(&[][..]), |given| given.as_array().map(Vec::as_slice));
   let Some(entries) = entries.filter(|entries| entries.len() <= MAX_GENERATION) else {
      refuse!("{at}: a list of at most {MAX_GENERATION} entries");
   };
   let mut constants = battle_constants(scope.ruleset, scope.rules);

   if constants.contains_key(TRAIT_COUNT) {
      refuse!("{at}: the ruleset's constant {TRAIT_COUNT} clashes with the generation's own");
   }

   constants.insert(TRAIT_COUNT.to_string(), scope.traits);
   let constants = Rc::new(constants);
   let mut ranges: Ranges = role_inputs(scope.layout)
      .into_iter()
      .map(|(name, input)| (name, (0, input.highest)))
      .collect();
   let fields = scope.species_fields.iter();
   ranges.extend(fields.map(|field| {
      (
         format!("{SPECIES_PREFIX}{}", name_of(field)),
         (0, number(field, "max")),
      )
   }));
   let mut generation = Generation::default();

   for (index, entry) in entries.iter().enumerate() {
      let at = format!("{at}[{index}]");
      check_keys(entry, &GENERATION_KEYS, &at)?;
      let ways: Vec<&str> = [RANDOM_RANGE, CONSTANT, DERIVED]
         .into_iter()
         .filter(|way| entry.has(way))
         .collect();
      let [way] = ways[..] else {
         refuse!("{at}: give exactly one of random_range, constant or derived");
      };

      if entry.has("range") && way != DERIVED {
         refuse!("{at}.range: only a derived entry declares its range");
      }

      if entry.has("order") && way != RANDOM_RANGE {
         refuse!("{at}.order: only a wide random_range has a draw order");
      }

      let role = scope.role(entry, &at)?;
      let mut made = Json::object([
         ("role", role.name.into()),
         ("id", role.id.into()),
         ("count", role.count.into()),
         ("value", 0.into()),
         ("span", 0.into()),
         (DERIVED, 0.into()),
      ]);

      match way {
         CONSTANT => {
            let place = format!("{at}.{CONSTANT}");
            made.set("kind", kind_number(CONSTANT));
            made.set("value", integer(part(entry, CONSTANT), 0, role.highest, &place)?);
         }
         RANDOM_RANGE => {
            if !scope.set_random(entry, &role, &mut made, &at)? {
               continue;
            }
         }
         _ => {
            let formula = scope.derived(entry, &role, &mut ranges, &constants, &at)?;
            made.set("kind", kind_number(DERIVED));
            made.set(DERIVED, generation.formulas.len());
            made.set("formula", formula.to_json());
            generation.formulas.push(formula);
         }
      }

      generation.entries.push(made);
   }

   check_unstored(&generation.entries, scope.layout, &at)?;
   Ok(generation)
}

/// Checks that the roles that are computed on read have something to compute.
fn check_unstored(entries: &[Json], layout: &Layout, at: &str) -> Outcome<()> {
   for role in &layout.unstored {
      let kinds: Vec<&str> = entries
         .iter()
         .filter(|entry| entry.text("role") == Some(&role.name))
         .map(kind_of)
         .collect();

      if !matches!(kinds[..], [kind] if UNSTORED_KINDS.contains(&kind)) {
         refuse!(
            "{at}: the unstored role {} is computed on read: give it exactly one {} entry (it has {})",
            repr_text(&role.name),
            UNSTORED_KINDS.join(" or "),
            joined(kinds, "none")
         );
      }
   }

   Ok(())
}
