//! How the record of a new creature is made: an entry for each role, in the order of the random draws.

use std::cell::RefCell;
use std::rc::Rc;

use indexmap::IndexMap;

use super::policies::{BATTLE_PLACE, LAYOUT_PROBLEM};
use super::species_field_places::with_names_replaced;
use super::{moved_place, place_in, set_or_remove};
use crate::battle::expressions::{ExpressionNames, functions};
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::compilers::battle::common::{U16_MAX, name_of, number};
use crate::compilers::battle::content::compile_species_fields;
use crate::compilers::battle::layout::{Layout, ROLES, is_retired};
use crate::compilers::battle::progression::{
   BOUND_LAST, BOUND_MAX, CONSTANT, DEFAULT_LEVEL_MAX, DERIVED, DERIVED_ELEMENT, GENERATED_BY_ENGINE,
   Generation, GenerationScope, LAST_ROLES, MAX_GENERATION, RANDOM_RANGE, SPECIES_PREFIX, UNSTORED_KINDS,
   WIDE_ORDERS, compile_generation, kind_of, role_inputs,
};
use crate::compilers::ruleset::{Constants, Ruleset};
use crate::error::Outcome;
use crate::json::{Json, plain, repr, repr_text};
use crate::python_text::{stripped, whole_number};
use crate::refuse;

/// The structure's key of the entries.
pub const GENERATION_KEY: &str = "generation";

const ROLE_KEY: &str = "role";
const RANGE_KEY: &str = "range";
const ORDER_KEY: &str = "order";

/// The kind of an entry whose draw depends on the species.
const SPECIES_KIND: &str = "passive_slot";

/// The kind of an entry with one draw, unless it has a single value.
const RANDOM_KIND: &str = "random";

/// How an entry gives its role a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
   /// A random number of a range.
   Random,
   /// The same number every time.
   Constant,
   /// An expression over the other roles.
   Derived,
}

impl Way {
   /// Every way.
   pub const ALL: [Self; 3] = [Self::Random, Self::Constant, Self::Derived];

   /// An entry's key of it.
   pub fn key(self) -> &'static str {
      match self {
         Self::Random => RANDOM_RANGE,
         Self::Constant => CONSTANT,
         Self::Derived => DERIVED,
      }
   }

   /// The way with a key.
   pub fn named(key: &str) -> Outcome<Self> {
      match Self::ALL.into_iter().find(|way| way.key() == key) {
         Some(way) => Ok(way),
         None => refuse!(
            "an entry fills its role by {}, got {}",
            Self::ALL.map(Self::key).join(", "),
            repr_text(key)
         ),
      }
   }

   /// How an entry fills its role; nothing for an entry with none or several ways.
   pub fn of(entry: &Json) -> Option<Self> {
      let mut ways = Self::ALL.into_iter().filter(|way| entry.has(way.key()));
      ways.next().filter(|_| ways.next().is_none())
   }

   /// An entry for a role with a value that says nothing yet.
   fn new_entry(self, role: &str) -> Json {
      let value = match self {
         Self::Random => {
            let bound = if LAST_ROLES.contains(&role) {
               BOUND_LAST
            } else {
               BOUND_MAX
            };
            Json::Array(vec![0.into(), bound.into()])
         }
         Self::Constant => 0.into(),
         Self::Derived => "0".into(),
      };
      Json::object([(ROLE_KEY, role.into()), (self.key(), value)])
   }
}

/// An entry with what it draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GenerationRow {
   /// The role it fills.
   pub role: String,
   /// How; nothing for an odd entry.
   pub way: Option<Way>,
   /// The bounds of a random range as they are written; null for others.
   pub bounds: (Json, Json),
   /// The order of the two draws of a wide range, when it is stated.
   pub order: Option<String>,
   /// Whether it takes two draws, so that it has an order.
   pub is_wide: bool,
   /// The number of a constant; null for others.
   pub value: Json,
   /// The expression of a derived one.
   pub expression: String,
   /// The range a derived one states.
   pub range: Option<Json>,
   /// How many draws it takes.
   pub draws: i64,
   /// The number of its first draw, from 1; nothing without draws.
   pub first: Option<i64>,
   /// Whether its draw depends on the species.
   pub is_of_species: bool,
   /// The engine's word for what it does; nothing while it is wrong.
   pub kind: Option<String>,
   /// What the engine says against it.
   pub problem: Option<String>,
}

impl GenerationRow {
   /// The entry in words, with its place.
   pub fn text(&self, index: usize) -> String {
      let how = match self.way {
         Some(Way::Random) => {
            let order = self
               .order
               .as_ref()
               .map(|order| format!(" {order}"))
               .unwrap_or_default();
            format!(
               "random [{}, {}]{order}",
               plain(&self.bounds.0),
               plain(&self.bounds.1)
            )
         }
         Some(Way::Constant) => format!("constant {}", plain(&self.value)),
         Some(Way::Derived) => {
            let range = self.range.as_ref().map(|range| format!(" in {}", repr(range)));
            format!("derived {}{}", self.expression, range.unwrap_or_default())
         }
         None => "?".to_string(),
      };
      let problem = self.problem.as_ref().filter(|problem| !problem.is_empty());
      let problem = problem.map(|problem| format!("; error: {problem}"));
      format!(
         "{index} {}: {how}; {}{}",
         self.role,
         self.draws_text(),
         problem.unwrap_or_default()
      )
   }

   fn draws_text(&self) -> String {
      let Some(first) = self.first else {
         return "no draw".to_string();
      };
      let last = first + self.draws - 1;
      let draws = if first == last {
         format!("draw {first}")
      } else {
         format!("draws {first}-{last}")
      };

      if self.is_of_species {
         format!("{draws} (when the species has two passives)")
      } else {
         draws
      }
   }
}

/// What entries are compiled with, gathered once.
struct Workshop {
   layout: Option<Layout>,
   ruleset: Ruleset,
   rules: Json,
   traits: i64,
   filled: Vec<String>,
   species_fields: Vec<Json>,
}

impl Workshop {
   fn compile(&self, source: Option<&Json>, layout: Option<&Layout>) -> Outcome<Generation> {
      let Some(layout) = layout else {
         refuse!("{LAYOUT_PROBLEM}");
      };
      let scope = GenerationScope {
         layout,
         ruleset: &self.ruleset,
         rules: &self.rules,
         traits: self.traits,
         filled: self.filled.iter().map(String::as_str).collect(),
         species_fields: &self.species_fields,
      };
      compile_generation(source, &scope, BATTLE_PLACE)
   }

   /// Compiles one entry on its own; it holds none when the entry draws nothing at all.
   fn entry(&self, entry: &Json) -> Outcome<Generation> {
      let mut layout = self.layout.clone();

      // The other roles that are computed on read need entries of their own: the whole list's check tells.
      if let Some(layout) = &mut layout {
         layout
            .unstored
            .retain(|role| Some(role.name.as_str()) == entry.text(ROLE_KEY));
      }

      let compiled = self.compile(Some(&Json::array([entry.clone()])), layout.as_ref());
      compiled.or_else(|problem| {
         refuse!(
            "{}",
            problem
               .message()
               .replace(&format!("{GENERATION_KEY}[0]"), GENERATION_KEY)
         )
      })
   }
}

/// How many draws a compiled entry takes.
fn draws_of(entry: &Json) -> i64 {
   let kind = kind_of(entry);
   let each = match kind {
      RANDOM_KIND if number(entry, "span") <= 1 => 0,
      RANDOM_KIND | SPECIES_KIND => 1,
      kind if is_wide(kind) => 2,
      _ => 0,
   };
   each * number(entry, "count").max(1)
}

fn is_wide(kind: &str) -> bool {
   WIDE_ORDERS.iter().any(|(_, wide)| *wide == kind)
}

/// The names an expression reads.
fn names_in(text: &str) -> Vec<String> {
   let names = RefCell::new(Vec::new());
   with_names_replaced(text, |name| {
      names.borrow_mut().push(name.to_string());
      None
   });
   names.into_inner()
}

/// A bound of a random range, as the user gives it.
fn checked_bound(value: &Json) -> Outcome<Json> {
   let digits = value
      .as_text()
      .map(|text| stripped(text).trim_start_matches('-'))
      .filter(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()));
   let given = digits
      .and(value.as_text())
      .and_then(|text| whole_number(text, 10));

   if let Some(given) = given.and_then(|given| i64::try_from(given).ok()) {
      return Ok(given.into());
   }

   let is_bound = value.as_integer().is_some()
      || value
         .as_text()
         .is_some_and(|word| [BOUND_MAX, BOUND_LAST].contains(&word));

   if !is_bound {
      refuse!(
         "a bound is a number, {} or {}, got {}",
         repr_text(BOUND_MAX),
         repr_text(BOUND_LAST),
         repr(value)
      );
   }

   Ok(value.clone())
}

impl BattleProject {
   fn generation_workshop(&self) -> Workshop {
      let rules = self.value("rules");
      let rule = |key: &str, missing: i64| {
         let given = rules.as_ref().and_then(|rules| rules.get(key));
         given.cloned().unwrap_or(missing.into())
      };
      Workshop {
         layout: self.compile_record().ok(),
         ruleset: self.compile_ruleset().unwrap_or_default(),
         rules: Json::object([
            ("stat_cap", rule("stat_cap", U16_MAX)),
            ("level_max", rule("level_max", DEFAULT_LEVEL_MAX)),
         ]),
         traits: self.list(Kind::Traits.key()).len() as i64,
         filled: self.persist_roles(),
         species_fields: self.compiled_species_fields(),
      }
   }

   fn compiled_species_fields(&self) -> Vec<Json> {
      let source = self.value(super::species_fields::SPECIES_FIELDS_KEY);
      compile_species_fields(source.as_deref(), BATTLE_PLACE).unwrap_or_default()
   }

   /// The roles that keep a battler's resources: the engine fills them.
   pub fn persist_roles(&self) -> Vec<String> {
      let resources = self.list(super::move_costs::RESOURCES_KEY);
      let roles = resources.iter().filter_map(|resource| resource.text("persist"));
      roles.map(str::to_string).collect()
   }

   /// Whether the structure leaves the entries to the engine.
   pub fn has_default_generation(&self) -> bool {
      self
         .value(GENERATION_KEY)
         .is_none_or(|entries| entries.as_array().is_none())
   }

   /// The entries as they are written.
   pub fn generation_entries(&self) -> Vec<Json> {
      self.list(GENERATION_KEY).to_vec()
   }

   /// Compiles the entries on their own.
   pub fn check_generation(&self) -> Outcome<()> {
      let workshop = self.generation_workshop();
      let source = self.value(GENERATION_KEY).map(|source| source.clone());
      workshop
         .compile(source.as_ref(), workshop.layout.as_ref())
         .map(|_| ())
   }

   fn change_generation<T>(&self, change: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
      let was_fine = self.check_generation().is_ok();
      let result = change()?;

      if was_fine {
         self.check_generation()?;
      }

      Ok(result)
   }

   fn amend_generation<T>(&self, change: impl FnOnce(&mut Vec<Json>) -> T) -> T {
      self.amend(GENERATION_KEY, |data| change(data.list_or_new(GENERATION_KEY)))
   }

   fn generation_place(&self, index: i64) -> Outcome<usize> {
      let entries = self.list(GENERATION_KEY);
      let is_entry = |at: &usize| entries.get(*at).is_some_and(|entry| entry.as_object().is_some());

      match usize::try_from(index).ok().filter(is_entry) {
         Some(at) => Ok(at),
         None => refuse!("no generation entry {index} (0-{})", entries.len() as i64 - 1),
      }
   }

   /// The roles an entry can fill: the engine's, also those the record leaves out, and the game's own.
   pub fn generation_roles(&self) -> Vec<String> {
      let filled = self.persist_roles();
      let is_free =
         |name: &&str| !GENERATED_BY_ENGINE.contains(name) && !filled.iter().any(|own| own == name);
      let engine = ROLES
         .iter()
         .map(|role| role.name)
         .filter(|name| !is_retired(name));
      let layout = self.compile_record().ok();
      let custom = layout
         .iter()
         .flat_map(|layout| layout.custom.iter().chain(&layout.unstored));
      let custom = custom.map(|role| role.name.as_str());
      engine.chain(custom).filter(is_free).map(str::to_string).collect()
   }

   fn check_generation_role(&self, role: &str) -> Outcome<()> {
      let roles = self.generation_roles();

      if !roles.iter().any(|own| own == role) {
         refuse!(
            "no role {} a generation entry may fill ({})",
            repr_text(role),
            roles.join(", ")
         );
      }

      Ok(())
   }

   /// The names a derived entry's expression can read: roles, halves of wide ones, species fields, the element.
   pub fn derived_inputs(&self) -> Vec<String> {
      let Ok(layout) = self.compile_record() else {
         return Vec::new();
      };
      let fields = self.compiled_species_fields();
      let fields = fields
         .iter()
         .map(|field| format!("{SPECIES_PREFIX}{}", name_of(field)));
      let mut inputs: Vec<String> = role_inputs(&layout).into_keys().collect();
      inputs.extend(fields);
      inputs.push(DERIVED_ELEMENT.to_string());
      inputs
   }

   /// The constants a derived entry's expression can name; none while nothing compiles.
   pub fn derived_constants(&self) -> Constants {
      let roles = self.generation_roles();
      let compiled = roles.first().and_then(|role| {
         let entry = Way::Derived.new_entry(role);
         self.generation_workshop().entry(&entry).ok()
      });
      let formula = compiled.as_ref().and_then(|compiled| compiled.formulas.first());
      formula
         .map(|formula| Rc::unwrap_or_clone(formula.constants.clone()))
         .unwrap_or_default()
   }

   /// The names a derived entry's expression can use.
   pub fn derived_names(&self) -> ExpressionNames {
      ExpressionNames {
         inputs: self.derived_inputs(),
         constants: self.derived_constants().into_keys().collect(),
         functions: functions(),
      }
   }

   /// The entries in the order of their draws.
   pub fn generation_rows(&self) -> Vec<GenerationRow> {
      let workshop = self.generation_workshop();
      let mut next = 1;
      let mut rows = Vec::new();

      for entry in self.generation_entries() {
         let compiled = workshop.entry(&entry);
         let problem = compiled
            .as_ref()
            .err()
            .map(|problem| problem.message().to_string());
         let compiled = compiled
            .ok()
            .and_then(|compiled| compiled.entries.into_iter().next());
         let draws = compiled.as_ref().map_or(0, draws_of);
         let kind = compiled.as_ref().map(kind_of);
         let bounds = match entry.entries(RANDOM_RANGE) {
            [low, high] => (low.clone(), high.clone()),
            _ => (Json::Null, Json::Null),
         };
         rows.push(GenerationRow {
            role: entry.get(ROLE_KEY).map_or("None".to_string(), plain),
            way: Way::of(&entry),
            bounds,
            order: entry
               .given(ORDER_KEY)
               .map(plain)
               .filter(|order| !order.is_empty()),
            is_wide: kind.is_some_and(is_wide),
            value: entry.get(CONSTANT).cloned().unwrap_or_default(),
            expression: entry.get(DERIVED).map(plain).unwrap_or_default(),
            range: entry
               .get(RANGE_KEY)
               .filter(|range| range.as_array().is_some())
               .cloned(),
            draws,
            first: (draws > 0).then_some(next),
            is_of_species: kind == Some(SPECIES_KIND),
            kind: kind.map(str::to_string),
            problem,
         });
         next += draws;
      }

      rows
   }

   /// Adds an entry for a role, at a place or at the end. Gives its place.
   pub fn add_generation_entry(&self, role: &str, way: Way, index: Option<i64>) -> Outcome<usize> {
      self.check_generation_role(role)?;
      let count = self.list(GENERATION_KEY).len();

      if count >= MAX_GENERATION {
         refuse!("at most {MAX_GENERATION} generation entries (the engine's limit)");
      }

      let at = place_in(count, index);
      self.change_generation(|| {
         self.amend_generation(|entries| entries.insert(at, way.new_entry(role)));
         Ok(at)
      })
   }

   /// Removes an entry: its role keeps the value a record starts with.
   pub fn remove_generation_entry(&self, index: i64) -> Outcome<()> {
      let at = self.generation_place(index)?;
      self.change_generation(|| {
         self.amend_generation(|entries| entries.remove(at));
         Ok(())
      })
   }

   /// Moves an entry to another place. Tells whether it moved.
   pub fn move_generation_entry_to(&self, index: i64, to: usize) -> Outcome<bool> {
      let at = self.generation_place(index)?;

      if to == at || to >= self.list(GENERATION_KEY).len() {
         return Ok(false);
      }

      self.change_generation(|| {
         self.amend_generation(|entries| {
            let entry = entries.remove(at);
            entries.insert(to, entry);
         });
         Ok(true)
      })
   }

   /// Moves an entry earlier or later. Tells whether there was room.
   pub fn move_generation_entry(&self, index: i64, distance: isize) -> Outcome<bool> {
      let at = self.generation_place(index)?;

      let count = self.list(GENERATION_KEY).len();

      match moved_place(at, distance, count) {
         Some(to) => self.move_generation_entry_to(index, to),
         None => Ok(false),
      }
   }

   /// Changes one entry.
   fn change_generation_entry(&self, index: i64, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      let at = self.generation_place(index)?;
      self.change_generation(|| {
         self.amend_generation(|entries| change(&mut entries[at]));
         Ok(())
      })
   }

   /// Checks that an entry fills its role in some way.
   fn check_way(&self, index: i64, way: Way, what: &str) -> Outcome<()> {
      let at = self.generation_place(index)?;

      if Way::of(&self.list(GENERATION_KEY)[at]) != Some(way) {
         refuse!("entry {index} is not {what}");
      }

      Ok(())
   }

   /// Checks an entry on its own: a list that did not compile before is not checked as a whole.
   fn check_generation_entry(&self, index: i64) -> Outcome<Generation> {
      let at = self.generation_place(index)?;
      let entry = self.list(GENERATION_KEY)[at].clone();
      self.generation_workshop().entry(&entry)
   }

   /// Sets the role an entry fills.
   pub fn set_generation_role(&self, index: i64, role: &str) -> Outcome<()> {
      self.check_generation_role(role)?;
      self.change_generation_entry(index, |entry| entry.set(ROLE_KEY, role))
   }

   /// Sets how an entry fills its role, starting with a value that says nothing yet.
   pub fn set_generation_way(&self, index: i64, way: Way) -> Outcome<()> {
      self.change_generation_entry(index, |entry| {
         if Way::of(entry) != Some(way) {
            let role = entry.get(ROLE_KEY).map_or("None".to_string(), plain);
            *entry = way.new_entry(&role);
         }
      })
   }

   /// Sets the range of a random entry: numbers, "max" or "last".
   pub fn set_generation_range(&self, index: i64, low: &Json, high: &Json) -> Outcome<()> {
      let range = Json::Array(vec![checked_bound(low)?, checked_bound(high)?]);
      self.check_way(index, Way::Random, "a random range")?;
      self.change_generation_entry(index, |entry| entry.set(RANDOM_RANGE, range))
   }

   /// Sets which half of a wide random number is drawn first; nothing for the engine's own order.
   pub fn set_generation_order(&self, index: i64, order: Option<&str>) -> Outcome<()> {
      let orders = WIDE_ORDERS.map(|(order, _)| order);

      if let Some(order) = order.filter(|order| !orders.contains(order)) {
         refuse!(
            "a draw order is one of {}, got {}",
            orders.join(", "),
            repr_text(order)
         );
      }

      self.check_way(index, Way::Random, "a random range")?;
      self.change_generation_entry(index, |entry| {
         set_or_remove(entry, ORDER_KEY, order.map(Json::from))
      })?;
      let compiled = self.check_generation_entry(index)?;
      let is_wide = compiled
         .entries
         .first()
         .is_some_and(|entry| is_wide(kind_of(entry)));

      if order.is_some() && !is_wide {
         refuse!("entry {index}: only a wide random range (two draws) has a draw order");
      }

      Ok(())
   }

   /// Sets the number of a constant entry.
   pub fn set_generation_constant(&self, index: i64, value: i64) -> Outcome<()> {
      self.check_way(index, Way::Constant, "a constant")?;
      self.change_generation_entry(index, |entry| entry.set(CONSTANT, value))
   }

   /// Sets the expression of a derived entry and its range; without one, the role's values.
   pub fn set_generation_expression(&self, index: i64, text: &str, range: Option<(i64, i64)>) -> Outcome<()> {
      let text = stripped(text);

      if text.is_empty() {
         refuse!("a derived entry needs an expression");
      }

      self.check_way(index, Way::Derived, "derived")?;
      self.change_generation_entry(index, |entry| {
         entry.set(DERIVED, text);
         set_or_remove(
            entry,
            RANGE_KEY,
            range.map(|(low, high)| Json::array([low, high])),
         );
      })?;
      self.check_generation_entry(index).map(|_| ())
   }

   /// Leaves the entries to the engine. Tells whether the structure had some.
   pub fn reset_generation(&self) -> bool {
      let removed = self.amend(GENERATION_KEY, |data| data.remove(GENERATION_KEY));
      removed.is_some_and(|removed| !removed.is_null())
   }

   /// The values expressions read of a species: those of the compiled battle, or the ones written while it does not
   /// compile. Without a species, the fields' defaults.
   pub fn species_inputs(&self, species: Option<&str>) -> IndexMap<String, i64> {
      let compiled = species.zip(self.compile(None).ok());
      let known = compiled.and_then(|(name, battle)| {
         let own = battle.species.iter().find(|own| own.text("name") == Some(name))?;
         let record = Json::object([("species_key", number(own, "key").into())]);
         battle.record_inputs(&record).ok()
      });

      if let Some(mut known) = known {
         known.retain(|name, _| name.starts_with(SPECIES_PREFIX));
         return known;
      }

      let entry = species.and_then(|name| self.entry(Kind::Species, name).ok());
      let given = entry.as_ref().and_then(|entry| entry.get("fields"));
      let value = |field: &Json| {
         let own = given.and_then(|given| given.integer(name_of(field)));
         let name = format!("{SPECIES_PREFIX}{}", name_of(field));
         (name, own.unwrap_or(number(field, "default")))
      };
      self.compiled_species_fields().iter().map(value).collect()
   }

   /// The value of a derived entry for some values of its inputs; the others are 0, or the species'.
   pub fn preview_generation(
      &self,
      index: i64,
      values: impl IntoIterator<Item = (String, i64)>,
      element: i64,
      species: Option<&str>,
   ) -> Outcome<i64> {
      let entries = self.generation_entries();
      let entry = usize::try_from(index).ok().and_then(|at| entries.get(at));
      let Some(entry) = entry.filter(|entry| Way::of(entry) == Some(Way::Derived)) else {
         refuse!("entry {index} is not a derived entry");
      };
      let compiled = self.generation_workshop().entry(entry)?;
      let Some(formula) = compiled.formulas.first() else {
         refuse!("the entry draws nothing");
      };
      let inputs = self
         .derived_inputs()
         .into_iter()
         .filter(|name| name != DERIVED_ELEMENT);
      let mut given: IndexMap<String, i64> = inputs.map(|name| (name, 0)).collect();
      given.extend(self.species_inputs(species));
      given.extend(values);
      formula.run(&mut given, element)
   }

   // -- roles that change --------------------------------------------------------------------------------------------

   /// The derived entries that read a role.
   pub(super) fn generation_readers(&self, role: &str) -> Vec<String> {
      let inputs = self
         .compile_record()
         .map(|layout| inputs_of(&layout, role))
         .unwrap_or_default();
      let reads = |entry: &Json| {
         let names = entry.text(DERIVED).map(names_in).unwrap_or_default();
         Way::of(entry) == Some(Way::Derived) && names.iter().any(|name| inputs.contains(name))
      };
      let entries = self.generation_entries().into_iter().enumerate();
      entries
         .filter(|(_, entry)| reads(entry))
         .map(|(at, entry)| {
            let filled = entry.get(ROLE_KEY).map_or("None".to_string(), plain);
            format!("{GENERATION_KEY}[{at}] ({filled})")
         })
         .collect()
   }

   /// How the entries that fill a role do it.
   pub(super) fn generation_ways(&self, role: &str) -> Vec<Option<Way>> {
      let entries = self.generation_entries();
      let own = entries.iter().filter(|entry| entry.text(ROLE_KEY) == Some(role));
      own.map(Way::of).collect()
   }

   /// Follows the new name of a role; `before` is the layout with the old one.
   pub(super) fn rename_generation_role(&self, old: &str, new: &str, before: Option<&Layout>) {
      if self.has_default_generation() {
         return;
      }

      let inputs = before.map(|layout| inputs_of(layout, old)).unwrap_or_default();
      self.amend_generation(|entries| {
         for entry in entries {
            if entry.text(ROLE_KEY) == Some(old) {
               entry.set(ROLE_KEY, new);
            }

            let rename = |name: &str| {
               let is_own = inputs.iter().any(|own| own == name);
               is_own.then(|| format!("{new}{}", &name[old.len()..]))
            };
            let changed = entry
               .text(DERIVED)
               .and_then(|text| with_names_replaced(text, rename));

            if let Some(changed) = changed {
               entry.set(DERIVED, changed);
            }
         }
      });
   }

   /// Takes a role out of the entries: refused while an expression reads it. The entries of an engine role stay, so
   /// that the other draws keep their order.
   pub(super) fn drop_generation_role(&self, role: &str, is_custom: bool) -> Outcome<()> {
      let readers = self.generation_readers(role);

      if !readers.is_empty() {
         refuse!(
            "role {} is read by the derived expression of {}",
            repr_text(role),
            readers.join(", ")
         );
      }

      if is_custom && !self.has_default_generation() {
         self.amend_generation(|entries| entries.retain(|entry| entry.text(ROLE_KEY) != Some(role)));
      }

      Ok(())
   }
}

/// The names expressions read a role by.
fn inputs_of(layout: &Layout, role: &str) -> Vec<String> {
   let inputs = role_inputs(layout).into_iter();
   inputs
      .filter(|(_, input)| input.role == role)
      .map(|(name, _)| name)
      .collect()
}

/// The ways a role that is computed on read can be filled.
pub fn is_unstored_way(way: Option<Way>) -> bool {
   way.is_some_and(|way| UNSTORED_KINDS.contains(&way.key()))
}
