//! The resources of a battle: what creatures and their moves spend, in the order costs are paid.

use super::move_costs::{RESOURCES_KEY, formula_arguments};
use super::record::{MOVE_SLOTS_KEY, RoleKind};
use super::transformation::FORM_ROLE_KEY;
use super::turns::PhaseRow;
use super::{PLACE, moved_place, place_in, set_or_remove, swap};
use crate::battle::blank::NEW_RESOURCE_BASE;
use crate::battle::game_files::DEFAULT_TARGETS;
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::battle::renames::{REFERENCES_SHOWN, records_of, rename_key, shown_name};
use crate::battle::scenario_names::scenario_files;
use crate::battle::structure::species_fields::per_owner;
use crate::compilers::battle::common::{Texts, default_page, is_lower_name};
use crate::compilers::battle::layout::{DEFAULT_MOVE_SLOTS, Layout};
use crate::compilers::battle::limits::{PLATFORMS, PlatformLimits, platform_limits};
use crate::compilers::battle::resources::{
   BATTLER, EMPTY_RULES, FAINT, Formulas, MAX_FORMULAS, MOVE, MOVE_FIELDS, REGEN_RANGE, SCOPES,
   STORAGE_ROLES, compile_resources, storage_bits,
};
use crate::compilers::battle::stats::compile_stats;
use crate::compilers::battle::turn::compile_turn;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, format_ascii, plain, repr, repr_text};
use crate::refuse;
use crate::texts::code_pages::page_for;

mod checks;

use checks::check_scope;

/// What can be set of a resource besides its name and its scope.
pub const RESOURCE_FIELDS: [&str; 8] = [LABEL, STAT, BASE, MAX, RAISES, PERSIST, EMPTY, REGEN];

/// What an empty pool means for most resources.
pub const NO_EMPTY: &str = EMPTY_RULES[0];

const LABEL: &str = "label";
const SCOPE: &str = "scope";
const STAT: &str = "stat";
const BASE: &str = "base";
const MAX: &str = "max";
const RAISES: &str = "raises";
const PERSIST: &str = "persist";
const EMPTY: &str = "empty";

/// The key of what comes back at the end of a turn, and the phase that gives it.
const REGEN: &str = "regen";

const COST_KEY: &str = "cost";

/// The keys only a move's resource has.
const OF_MOVES: [&str; 3] = [BASE, MAX, RAISES];

/// The order of a resource's keys.
const KEY_ORDER: [&str; 10] = [
   "name", LABEL, SCOPE, STAT, BASE, MAX, RAISES, PERSIST, EMPTY, REGEN,
];

/// A resource as lists and the editor show it.
#[derive(Clone, Debug, PartialEq)]
pub struct ResourceRow {
   /// Its name.
   pub name: String,
   /// What players read.
   pub label: Json,
   /// Whose it is: a battler's or a move's.
   pub scope: String,
   /// A battler's stat that is the most of it.
   pub stat: Json,
   /// The moves' field that is the base of it.
   pub base: Json,
   /// The formula of the most of it.
   pub max: Json,
   /// The record role that raises the most of it.
   pub raises: Json,
   /// The record role it is kept in between battles.
   pub persist: Json,
   /// What an empty pool means.
   pub empty: String,
   /// What comes back at the end of a turn: a number or a formula.
   pub regen: Json,
   /// How many moves pay it.
   pub payers: usize,
}

impl ResourceRow {
   /// What a field holds; null when it is not there.
   pub fn field(&self, key: &str) -> Json {
      match key {
         LABEL => self.label.clone(),
         STAT => self.stat.clone(),
         BASE => self.base.clone(),
         MAX => self.max.clone(),
         RAISES => self.raises.clone(),
         PERSIST => self.persist.clone(),
         EMPTY => self.empty.as_str().into(),
         REGEN => self.regen.clone(),
         _ => Json::Null,
      }
   }

   /// Whether it is a move's.
   pub fn is_of_moves(&self) -> bool {
      self.scope == MOVE
   }

   fn text(&self, index: usize) -> String {
      let mut parts = vec![self.scope.clone()];

      if self.scope == BATTLER {
         parts.push(format!("stat {}", plain(&self.stat)));
      } else {
         parts.push(format!("base {}", plain(&self.base)));

         for key in [MAX, RAISES] {
            let value = self.field(key);

            if !value.is_null() {
               parts.push(format!("{key} {}", plain(&value)));
            }
         }
      }

      parts.push(if self.persist.is_null() {
         "refilled each battle".to_string()
      } else {
         format!("persist {}", plain(&self.persist))
      });

      if self.empty != NO_EMPTY {
         parts.push(format!("empty {}", self.empty));
      }

      if !self.regen.is_null() {
         parts.push(format!("regen {}", plain(&self.regen)));
      }

      parts.push(format!("{} move(s) pay it", self.payers));
      format!(
         "{index} {}: {} {}",
         self.name,
         format_ascii(&self.label),
         parts.join(", ")
      )
   }
}

/// How many resources a platform takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceBudget {
   /// The platform.
   pub target: String,
   /// The battlers' resources there are.
   pub battler: i64,
   /// The most of them.
   pub most_battler: i64,
   /// The moves' resources there are.
   pub of_moves: i64,
   /// The most of them.
   pub most_of_moves: i64,
}

impl ResourceBudget {
   /// Whether there are more than the platform takes.
   pub fn is_over(&self) -> bool {
      self.battler > self.most_battler || self.of_moves > self.most_of_moves
   }
}

/// What a new resource is.
#[derive(Clone, Copy, Debug, Default)]
pub struct NewResource<'a> {
   /// Its name.
   pub name: &'a str,
   /// Whose it is.
   pub scope: &'a str,
   /// What players read; its name without one.
   pub label: Option<&'a str>,
   /// A battler's stat; the first free one without one.
   pub stat: Option<&'a str>,
   /// The moves' field; its name without one.
   pub base: Option<&'a str>,
   /// Its place in the list; the end without one.
   pub index: Option<i64>,
}

/// The resources as the engine reads them, with what they are checked against.
pub(super) struct ResourcesAlone {
   pub resources: Vec<Json>,
   pub layout: Layout,
   pub stats: Vec<Json>,
}

fn is_named(resource: &Json, name: &str) -> bool {
   resource.text("name") == Some(name)
}

fn is_faint(resource: &Json) -> bool {
   resource.text(EMPTY) == Some(FAINT)
}

/// The fewest resources of a scope the platforms take.
fn most_resources<T: AsRef<str>>(scope: &str, targets: &[T]) -> Outcome<i64> {
   let mut most = i64::MAX;

   for target in targets {
      let limits = platform_limits(Some(target.as_ref()))?;
      most = most.min(if scope == MOVE {
         limits.move_resources
      } else {
         limits.battler_resources
      });
   }

   Ok(most)
}

/// Puts a resource's keys in their order.
fn put_in_order(resource: &mut Json) {
   let mut ordered = Json::object([]);

   for key in KEY_ORDER {
      if let Some(value) = resource.get(key) {
         ordered.set(key, value.clone());
      }
   }

   for (key, value) in resource.as_object().into_iter().flatten() {
      if !KEY_ORDER.contains(&key.as_str()) {
         ordered.set(key, value.clone());
      }
   }

   *resource = ordered;
}

/// Whether a scenario's record gives a value of a resource.
fn gives(record: &Json, name: &str) -> bool {
   match record.get(RESOURCES_KEY) {
      Some(Json::Array(names)) => names.iter().any(|own| own.as_text() == Some(name)),
      Some(given) => given.has(name),
      None => false,
   }
}

impl BattleProject {
   /// The names of the resources, of one scope or all.
   pub fn resource_names(&self, scope: Option<&str>) -> Vec<String> {
      let own = self.listed_resources();
      let fitting = own
         .iter()
         .filter(|own| scope.is_none_or(|scope| own.text(SCOPE) == Some(scope)));
      fitting
         .filter_map(|own| own.text("name").map(str::to_string))
         .collect()
   }

   /// The resources, in the order costs are paid.
   pub fn resource_rows(&self) -> Vec<ResourceRow> {
      let usual = self.usual_cost();
      let moves = self.list(Kind::Moves.key());
      let costs: Vec<&Json> = moves
         .iter()
         .filter(|own| own.as_object().is_some())
         .map(|own| {
            own.get(COST_KEY)
               .filter(|cost| cost.as_object().is_some())
               .unwrap_or(&usual)
         })
         .collect();
      let row = |own: &Json| {
         let value = |key: &str| own.get(key).cloned().unwrap_or_default();
         let name = own.get("name").map(plain).unwrap_or("None".to_string());
         let pays = |cost: &&&Json| cost.get(&name).is_some_and(Json::is_true);
         ResourceRow {
            label: own.get(LABEL).cloned().unwrap_or(name.as_str().into()),
            scope: plain(&value(SCOPE)),
            stat: value(STAT),
            base: value(BASE),
            max: value(MAX),
            raises: value(RAISES),
            persist: value(PERSIST),
            empty: own.get(EMPTY).map_or(NO_EMPTY.to_string(), plain),
            regen: value(REGEN),
            payers: costs.iter().filter(pays).count(),
            name,
         }
      };
      self.listed_resources().iter().map(row).collect()
   }

   /// How many resources there are and how many each platform takes.
   pub fn resource_budget(&self, targets: &[String]) -> Outcome<Vec<ResourceBudget>> {
      let battler = self.resource_names(Some(BATTLER)).len() as i64;
      let of_moves = self.resource_names(Some(MOVE)).len() as i64;
      let budget = |target: &String| {
         let limits = platform_limits(Some(target))?;
         Ok(ResourceBudget {
            target: target.clone(),
            battler,
            most_battler: limits.battler_resources,
            of_moves,
            most_of_moves: limits.move_resources,
         })
      };
      targets.iter().map(budget).collect()
   }

   /// How many formulas the resources and the costs name.
   pub fn resource_formula_count(&self) -> usize {
      let mut names: Vec<String> = Vec::new();
      let mut add = |value: Option<&Json>| {
         if let Some(name) = value.and_then(Json::as_text)
            && !names.iter().any(|own| own == name)
         {
            names.push(name.to_string());
         }
      };

      for own in self.listed_resources() {
         add(own.get(MAX));
         add(own.get(REGEN));
      }

      for own in self.list(Kind::Moves.key()).iter() {
         let cost = own.get(COST_KEY).and_then(Json::as_object);
         cost
            .into_iter()
            .flatten()
            .for_each(|(_, amount)| add(Some(amount)));
      }

      names.len()
   }

   /// The resources as text, a line each, and how many each platform takes.
   pub fn resource_lines(&self, targets: &[String]) -> Outcome<Vec<String>> {
      let rows = self.resource_rows();
      let mut lines: Vec<String> = rows.iter().enumerate().map(|(at, row)| row.text(at)).collect();
      lines.extend(self.resource_budget(targets)?.iter().map(|own| {
         format!(
            "{}/{} battler, {}/{} move {}",
            own.battler, own.most_battler, own.of_moves, own.most_of_moves, own.target
         )
      }));
      lines.push(format!(
         "{}/{MAX_FORMULAS} resource formulas",
         self.resource_formula_count()
      ));
      Ok(lines)
   }

   /// Compiles the resources without the rest of the battle; `targets` limit how many there can be.
   pub(super) fn compile_resources_alone<T: AsRef<str>>(&self, targets: &[T]) -> Outcome<ResourcesAlone> {
      let ruleset = self.compile_ruleset()?;
      let path = self.ruleset().path().to_path_buf();
      let name = path.file_name().unwrap_or_default().to_string_lossy();
      let texts = Texts {
         page: page_for(self.battle().path()).or_else(|_| default_page())?,
         terms: None,
         field: None,
      };
      let given = self.merged();
      let mut most_stats = 0;

      for platform in PLATFORMS {
         most_stats = most_stats.max(platform_limits(Some(platform))?.stats);
      }

      let stats = compile_stats(given.get("stats"), &ruleset, &name, most_stats, PLACE, &texts)?;
      let layout = self
         .compile_record()
         .map_err(|problem| StudioError::new(format!("the record layout does not compile: {problem}")))?;
      let turn = compile_turn(given.get("turn"), PLACE)?;
      let limits = PlatformLimits {
         battler_resources: most_resources(BATTLER, targets)?,
         move_resources: most_resources(MOVE, targets)?,
         ..platform_limits(None)?
      };
      let formulas = Formulas {
         ruleset: &ruleset,
         name: &name,
      };
      let own = given.get(RESOURCES_KEY);
      let resources = compile_resources(own, &stats, &layout, formulas, &turn, &limits, PLACE, &texts)?;
      Ok(ResourcesAlone {
         resources,
         layout,
         stats,
      })
   }

   fn change_resources<T>(&self, change: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
      let targets = self.targets()?;
      self.guarded_section(|| self.compile_resources_alone(&targets).map(drop), change)
   }

   fn amend_resource(&self, name: &str, change: impl FnOnce(&mut Json)) {
      self.amend(RESOURCES_KEY, |data| {
         if let Some(own) = records_of(data, RESOURCES_KEY).find(|own| is_named(own, name)) {
            change(own);
         }
      });
   }

   /// The stat hit points are.
   fn pool_stat(&self) -> Option<String> {
      let stats = self.list("stats");
      let pool = stats
         .iter()
         .find(|stat| stat.get("pool") == Some(&Json::Bool(true)))?;
      pool.text("name").map(str::to_string)
   }

   /// The first stat no resource has, besides hit points.
   fn free_stat(&self) -> Option<String> {
      let own = self.listed_resources();
      let pool = self.pool_stat();
      let is_free = |stat: &String| {
         pool.as_ref() != Some(stat) && own.iter().all(|own| own.text(STAT) != Some(stat.as_str()))
      };
      self.stat_keys().into_iter().find(is_free)
   }

   /// The record roles a resource of a scope can be kept in or raised by. Those of `current` are among them.
   pub fn resource_role_choices(&self, scope: &str, current: Option<&str>) -> Vec<String> {
      let slots = || {
         let layout = self.value("monster_layout");
         let slots = layout.and_then(|layout| layout.integer(MOVE_SLOTS_KEY));
         slots.unwrap_or(DEFAULT_MOVE_SLOTS)
      };
      let count = if scope == MOVE { slots() } else { 1 };
      let own = self.listed_resources();
      let others = own
         .iter()
         .filter(|own| current.is_none_or(|name| !is_named(own, name)));
      let mut taken: Vec<String> = others
         .flat_map(|own| [PERSIST, RAISES].map(|key| own.text(key)))
         .flatten()
         .map(str::to_string)
         .collect();
      let form = self.value("transformation");
      taken.extend(form.and_then(|own| own.text(FORM_ROLE_KEY).map(str::to_string)));
      let is_choice = |row: &super::record::RoleRow| {
         let is_storage = row.kind == RoleKind::Engine && STORAGE_ROLES.contains(&(row.name.as_str(), scope));
         let is_narrow = row
            .width
            .as_integer()
            .is_some_and(|width| width <= storage_bits(scope));
         (is_storage || row.kind == RoleKind::Custom)
            && row.count.as_integer() == Some(count)
            && is_narrow
            && !taken.contains(&row.name)
      };
      let rows = self.role_rows().into_iter();
      rows.filter(is_choice).map(|row| row.name).collect()
   }

   /// Gives every move without a base field a new one. The old field is renamed, or goes when there is no new one.
   fn change_bases(&self, field: Option<&str>, old: Option<&str>, value: Option<i64>) {
      self.amend(Kind::Moves.key(), |battle| {
         for own in records_of(battle, Kind::Moves.key()) {
            if let Some(old) = old.filter(|old| own.has(old)) {
               match field {
                  Some(field) => {
                     rename_key(Some(own), old, Some(field));
                  }
                  None => {
                     own.remove(old);
                  }
               }
            } else if let (Some(field), Some(value)) = (field, value)
               && !own.has(field)
            {
               own.set(field, value);
            }
         }
      });
   }

   /// Adds a resource, inside a step of the battle. Every move gets its base field. Gives its place.
   pub fn add_resource(&self, new: &NewResource<'_>) -> Outcome<usize> {
      let name = self.checked_resource_name(new.name, None)?;
      check_scope(new.scope)?;
      let targets = self.targets()?;
      let most = most_resources(new.scope, &targets)?;

      if self.resource_names(Some(new.scope)).len() as i64 >= most {
         refuse!("at most {most} {} resources on {}", new.scope, targets.join(", "));
      }

      let label = new.label.map(str::trim).filter(|label| !label.is_empty());
      let mut resource = Json::object([
         ("name", name.as_str().into()),
         (LABEL, label.unwrap_or(&name).into()),
         (SCOPE, new.scope.into()),
      ]);
      let mut base = None;

      if new.scope == BATTLER {
         let stat = new.stat.map(str::to_string).or_else(|| self.free_stat());
         resource.set(STAT, self.refuse_unknown_stat(stat.as_deref())?);
      } else {
         let field = self.checked_base(new.base.unwrap_or(&name), None)?;
         resource.set(BASE, field.as_str());
         base = Some(field);
      }

      self.change_resources(|| {
         let at = self.amend(RESOURCES_KEY, |data| {
            let own = data.list_or_new(RESOURCES_KEY);
            let at = place_in(own.len(), new.index);
            own.insert(at, resource);
            at
         });

         if let Some(field) = &base {
            self.change_bases(Some(field), None, Some(NEW_RESOURCE_BASE));
         }

         Ok(at)
      })
   }

   /// The moves that state a cost of a resource.
   fn resource_payers(&self, name: &str) -> Vec<String> {
      let moves = self.list(Kind::Moves.key());
      let paying = moves
         .iter()
         .filter(|own| own.get(COST_KEY).is_some_and(|cost| cost.has(name)));
      paying.map(|own| format!("move {}", shown_name(own))).collect()
   }

   /// Removes a resource and the moves' base field of it, inside a step of the battle. Refused while something names
   /// it, and for the hit points.
   pub fn remove_resource(&self, name: &str) -> Outcome<()> {
      let own = self.resource_entry(name)?;

      if is_faint(&own) {
         refuse!("{name} is the faint resource (hit points): every battle needs it");
      }

      let mut users = self.resource_payers(name);
      users.extend(per_owner(&self.logic_references(
         &[RESOURCES_KEY],
         name,
         None,
         "",
      )?));

      if !users.is_empty() {
         users.truncate(REFERENCES_SHOWN);
         refuse!(
            "resource {} is still used by: {}",
            repr_text(name),
            users.join(", ")
         );
      }

      let before = self.ruleset_problem();
      self.change_resources(|| {
         if let Some(base) = own.text(BASE).filter(|_| own.text(SCOPE) == Some(MOVE)) {
            self.change_bases(None, Some(base), None);
         }

         self.amend(RESOURCES_KEY, |data| {
            let resources = data.list_or_new(RESOURCES_KEY);

            if let Some(at) = resources.iter().position(|own| is_named(own, name)) {
               resources.remove(at);
            }
         });
         Ok(())
      })?;
      self.check_ruleset_kept(&format!("resource {}", repr_text(name)), before.as_deref())
   }

   /// Moves a resource up or down the order costs are paid in, inside a step of the battle. Tells whether there was
   /// room.
   pub fn move_resource(&self, name: &str, distance: isize) -> Outcome<bool> {
      self.resource_entry(name)?;
      let (from, count) = {
         let own = self.list(RESOURCES_KEY);
         let from = own.iter().position(|own| is_named(own, name));
         (from.unwrap_or_default(), own.len())
      };
      let Some(to) = moved_place(from, distance, count) else {
         return Ok(false);
      };
      self.change_resources(|| {
         self.amend(RESOURCES_KEY, |data| {
            swap(data.list_or_new(RESOURCES_KEY), from, to);
         });
         Ok(true)
      })
   }

   /// Renames a resource and what names it, inside a step of the battle. Gives how many places followed.
   pub fn rename_resource(&self, old: &str, new: &str) -> Outcome<usize> {
      let own = self.resource_entry(old)?;
      let new = self.checked_resource_name(new, Some(old))?;

      if new == old {
         return Ok(0);
      }

      let has_own_base = own.text(SCOPE) == Some(MOVE) && own.text(BASE) == Some(old);

      if has_own_base {
         self.checked_base(&new, Some(old))?;
      }

      self.change_resources(|| {
         self.amend_resource(old, |own| {
            own.set("name", new.as_str());

            if has_own_base {
               own.set(BASE, new.as_str());
            }
         });
         let mut count = self.amend(Kind::Moves.key(), |battle| {
            let moves = records_of(battle, Kind::Moves.key());
            moves
               .map(|own| usize::from(rename_key(own.get_mut(COST_KEY), old, Some(&new))))
               .sum::<usize>()
         });

         if has_own_base {
            self.change_bases(Some(&new), Some(old), None);
            count += self
               .list(Kind::Moves.key())
               .iter()
               .filter(|own| own.has(&new))
               .count();
         }

         let logic = self.logic_references(&[RESOURCES_KEY], old, Some(&new), "Rename resource")?;
         Ok(count + per_owner(&logic).len())
      })
   }

   /// Makes a resource a battler's or a move's, inside a step of the battle. What only the other has goes. Tells
   /// whether it changed.
   pub fn set_resource_scope(&self, name: &str, scope: &str) -> Outcome<bool> {
      let own = self.resource_entry(name)?;
      check_scope(scope)?;

      if own.text(SCOPE) == Some(scope) {
         return Ok(false);
      }

      if is_faint(&own) {
         refuse!("{name} is the faint resource: it is a battler resource");
      }

      let most = most_resources(scope, &DEFAULT_TARGETS)?;

      if self.resource_names(Some(scope)).len() as i64 >= most {
         refuse!("at most {most} {scope} resources");
      }

      let (key, value) = if scope == MOVE {
         (BASE, self.checked_base(name, Some(name))?)
      } else {
         match self.free_stat() {
            Some(stat) => (STAT, stat),
            None => {
               refuse!("every stat is another resource's maximum (or the pool stat): add a stat first")
            }
         }
      };
      self.change_resources(|| {
         self.amend_resource(name, |own| {
            for key in [STAT, PERSIST].into_iter().chain(OF_MOVES) {
               own.remove(key);
            }

            own.set(SCOPE, scope);
            own.set(key, value.as_str());
            put_in_order(own);
         });

         if scope == MOVE {
            self.change_bases(Some(&value), None, Some(NEW_RESOURCE_BASE));
         } else if let Some(base) = own.text(BASE) {
            self.change_bases(None, Some(base), None);
         }

         Ok(true)
      })
   }

   /// Sets one of [`RESOURCE_FIELDS`], inside a step of the battle; null puts the usual value back. Another base field
   /// renames the moves' field, and a turn without a phase for what comes back gets one.
   pub fn set_resource(&self, name: &str, key: &str, value: &Json) -> Outcome<()> {
      let own = self.resource_entry(name)?;

      if !RESOURCE_FIELDS.contains(&key) {
         refuse!(
            "unknown resource key {} (keys: {}; the name: rename, the scope: scope)",
            repr_text(key),
            RESOURCE_FIELDS.join(", ")
         );
      }

      let scope = own.text(SCOPE);
      let owner = match key {
         STAT => Some(BATTLER),
         key if OF_MOVES.contains(&key) => Some(MOVE),
         _ => None,
      };

      if let Some(owner) = owner.filter(|owner| !value.is_null() && scope != Some(owner)) {
         refuse!("only a {owner} resource has a {key}");
      }

      let value = self.checked_resource_value(&own, key, value)?;
      let faint = self
         .listed_resources()
         .iter()
         .find(|own| is_faint(own))
         .and_then(|own| own.text("name").map(str::to_string));
      self.change_resources(|| {
         self.amend_resource(name, |own| {
            set_or_remove(own, key, Some(value.clone()).filter(|value| !value.is_null()));
            put_in_order(own);
         });

         match key {
            BASE => self.change_bases(value.as_text(), own.text(BASE), Some(NEW_RESOURCE_BASE)),
            EMPTY if !value.is_null() => {
               if let Some(other) = faint.filter(|other| other != name) {
                  self.amend_resource(&other, |own| {
                     own.remove(EMPTY);
                  });
               }
            }
            REGEN if !value.is_null() => {
               let has_phase = |row: &PhaseRow| row.run == REGEN;

               if !self.turn_phases().iter().any(has_phase) {
                  self.add_phase(REGEN, None)?;
               }
            }
            _ => {}
         }

         Ok(())
      })
   }

   /// The places of the game's scenarios that give a value of a resource.
   pub fn scenarios_with_resource(&self, name: &str) -> Vec<String> {
      let mut found = Vec::new();

      for path in scenario_files(self.battle().path()) {
         let Ok(data) = json::load(&path) else {
            continue;
         };
         let file = self.relative_name(&path);

         for (party, own) in data.entries("parties").iter().enumerate() {
            for (member, own) in own.entries("members").iter().enumerate() {
               if gives(own, name) {
                  found.push(format!("bench {file} party {party} member {member}"));
               }
            }
         }

         for (poke, own) in data.entries("pokes").iter().enumerate() {
            if gives(own, name) {
               found.push(format!("bench {file} poke {poke}"));
            }
         }
      }

      found
   }
}
