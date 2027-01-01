//! What moves pay in the battle's resources, and the bases their own resources have.

use crate::battle::game_files::DEFAULT_TARGETS;
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::compilers::battle::common::U16_MAX;
use crate::compilers::battle::growth::as_whole;
use crate::compilers::battle::layout::Layout;
use crate::compilers::battle::resources::{DEFAULT_COST, FAINT, FORMULA_INPUTS, MOVE, pool_cap, storage_max};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// The structure's key of the resources.
pub const RESOURCES_KEY: &str = "resources";

/// A move's key of what it pays.
const COST_KEY: &str = "cost";

/// The values a formula for a part of a resource takes.
pub(super) fn formula_arguments(part: &str) -> [&'static str; 2] {
   let inputs = FORMULA_INPUTS.iter().find(|(own, _)| *own == part);
   inputs.map(|(_, inputs)| *inputs).unwrap_or_default()
}

/// What a move pays of a resource.
#[derive(Clone, Debug, PartialEq)]
pub struct CostRow {
   /// The resource.
   pub resource: String,
   /// Whose resource it is: a battler's or a move's.
   pub scope: String,
   /// The amount: a number, or the name of a formula.
   pub amount: Json,
   /// Whether the move states no cost, so that it pays the usual one.
   pub is_default: bool,
   /// Whether it is the move of last resort, which pays nothing.
   pub is_fallback: bool,
}

/// The base of a move's own resource.
#[derive(Clone, Debug, PartialEq)]
pub struct BaseRow {
   /// The resource.
   pub resource: String,
   /// The move's field that holds it.
   pub field: String,
   /// The number, if the move gives one.
   pub value: Option<Json>,
}

impl BattleProject {
   /// The resources that are records.
   pub(super) fn listed_resources(&self) -> Vec<Json> {
      let resources = self.list(RESOURCES_KEY);
      resources
         .iter()
         .filter(|own| own.as_object().is_some())
         .cloned()
         .collect()
   }

   /// A resource.
   pub(super) fn resource_entry(&self, name: &str) -> Outcome<Json> {
      let resources = self.listed_resources();
      let names: Vec<&str> = resources.iter().filter_map(|own| own.text("name")).collect();

      match resources.iter().find(|own| own.text("name") == Some(name)) {
         Some(own) => Ok(own.clone()),
         None => refuse!(
            "no resource {} (resources: {})",
            repr_text(name),
            super::listed(&names)
         ),
      }
   }

   /// The move a creature uses when it can use none of its own.
   fn fallback_move(&self) -> Option<String> {
      let rules = self.value("rules");
      rules.and_then(|rules| rules.text("fallback_move").map(str::to_string))
   }

   /// What a move without a cost of its own pays.
   pub(super) fn usual_cost(&self) -> Json {
      let own = self.listed_resources();
      let of_moves = own.iter().filter(|own| own.text("scope") == Some(MOVE));
      let mut cost = Json::object([]);
      of_moves
         .filter_map(|own| own.text("name"))
         .for_each(|name| cost.set(name, DEFAULT_COST));
      cost
   }

   /// What a move pays, resource by resource.
   pub fn move_costs(&self, name: &str) -> Outcome<Vec<CostRow>> {
      let stated = self
         .entry(Kind::Moves, name)?
         .get(COST_KEY)
         .filter(|cost| cost.as_object().is_some())
         .cloned();
      let is_default = stated.is_none();
      let given = stated.unwrap_or_else(|| self.usual_cost());
      let is_fallback = self.fallback_move().as_deref() == Some(name);
      let row = |own: &Json| {
         let resource = own.text("name")?.to_string();
         let amount = given.get(&resource).filter(|_| !is_fallback).cloned();
         Some(CostRow {
            scope: own.text("scope").unwrap_or_default().to_string(),
            amount: amount.unwrap_or(0.into()),
            is_default,
            is_fallback,
            resource,
         })
      };
      Ok(self.listed_resources().iter().filter_map(row).collect())
   }

   /// The bases of the moves' own resources, with the numbers of a move.
   pub fn move_bases(&self, name: Option<&str>) -> Outcome<Vec<BaseRow>> {
      let entry = match name {
         Some(name) => Some(self.entry(Kind::Moves, name)?.clone()),
         None => None,
      };
      let row = |own: &Json| {
         let field = own.text("base").filter(|_| own.text("scope") == Some(MOVE))?;
         Some(BaseRow {
            resource: own.text("name")?.to_string(),
            field: field.to_string(),
            value: entry.as_ref().and_then(|entry| entry.get(field)).cloned(),
         })
      };
      Ok(self.listed_resources().iter().filter_map(row).collect())
   }

   /// The ruleset's formulas a resource can use: those with two inputs.
   pub fn resource_formulas(&self) -> Vec<String> {
      let ruleset = self.ruleset().data();
      let formulas = ruleset.get("formulas").and_then(Json::as_object);
      let has_two = |formula: &Json| {
         formula
            .list("args")
            .is_some_and(|args| args.len() == formula_arguments(COST_KEY).len())
      };
      formulas
         .into_iter()
         .flatten()
         .filter(|(_, formula)| has_two(formula))
         .map(|(name, _)| name.clone())
         .collect()
   }

   /// A ruleset's formula for a part of a resource; refused when there is none of that name.
   pub(super) fn checked_formula(&self, name: &str, part: &str) -> Outcome<String> {
      let formulas = self.resource_formulas();

      if !formulas.iter().any(|own| own == name) {
         refuse!(
            "a {part} formula is a named formula of the ruleset with \"args\" ({}); named formulas of two args: {}",
            formula_arguments(part).join(", "),
            super::listed(&formulas)
         );
      }

      Ok(name.to_string())
   }

   /// An amount as it is written: a number in a range, or a formula.
   pub(super) fn checked_amount(&self, amount: &Json, part: &str, range: (i64, i64)) -> Outcome<Json> {
      let (lowest, highest) = range;
      let mut amount = amount.clone();

      if let Some(text) = amount.as_text().map(str::trim) {
         match as_whole(&text.into()) {
            Ok(number) => amount = number.into(),
            Err(_) => return Ok(self.checked_formula(text, part)?.into()),
         }
      }

      if !amount
         .as_integer()
         .is_some_and(|amount| (lowest..=highest).contains(&amount))
      {
         refuse!(
            "a {part} amount is a whole number from {lowest} to {highest} or a named formula (got {})",
            repr(&amount)
         );
      }

      Ok(amount)
   }

   /// The most a creature can have of a battler's resource; nothing while the battle does not tell.
   fn resource_cap(&self, name: &str) -> Option<i64> {
      let of = |resources: &[Json], layout: &Layout, stat_cap: i64, stats: &[Json]| {
         let own = resources.iter().find(|own| own.text("name") == Some(name))?;
         Some(pool_cap(own, layout, stat_cap, stats))
      };

      if let Ok(whole) = self.compile(None) {
         return of(
            &whole.resources,
            &whole.layout,
            whole.rules.integer("stat_cap")?,
            &whole.stats,
         );
      }

      let stat_cap = self.value("rules").and_then(|rules| rules.integer("stat_cap"));
      let own = self.compile_resources_alone(&DEFAULT_TARGETS).ok()?;
      of(
         &own.resources,
         &own.layout,
         stat_cap.unwrap_or(U16_MAX),
         &own.stats,
      )
   }

   /// Sets what a move pays of a resource (without an amount, the usual), inside a step of the battle. A cost like the
   /// usual one is left out.
   pub fn set_move_cost(&self, name: &str, resource: &str, amount: Option<&Json>) -> Outcome<()> {
      let entry = self.entry(Kind::Moves, name)?.clone();
      let own = self.resource_entry(resource)?;
      let scope = own.text("scope").unwrap_or_default();

      if self.fallback_move().as_deref() == Some(name) {
         refuse!("{name} is rules.fallback_move: it pays nothing, so it states no cost");
      }

      let amount = match amount {
         None if scope == MOVE => DEFAULT_COST.into(),
         None => 0.into(),
         Some(amount) => self.checked_amount(amount, COST_KEY, (0, storage_max(scope)))?,
      };

      if own.text("empty") == Some(FAINT)
         && let Some(number) = amount.as_integer()
         && let Some(most) = self.resource_cap(resource)
         && number >= most
      {
         refuse!(
            "a {resource} cost must stay below the most {resource} ({most}): paying never faints the user"
         );
      }

      let usual = self.usual_cost();
      let stated = entry.get(COST_KEY).filter(|cost| cost.as_object().is_some());
      let mut cost = stated.unwrap_or(&usual).clone();
      cost.set(resource, amount);
      let names: Vec<String> = self
         .listed_resources()
         .iter()
         .filter_map(|own| own.text("name").map(str::to_string))
         .collect();
      let mut written = Json::object([]);

      for name in &names {
         let paid = cost
            .get(name)
            .filter(|paid| !paid.is_null() && **paid != 0.into());

         if let Some(paid) = paid {
            written.set(name, paid.clone());
         }
      }

      for (name, paid) in cost.as_object().into_iter().flatten() {
         if !names.contains(name) {
            written.set(name, paid.clone());
         }
      }

      let written = (written != usual).then_some(written);
      self.guarded(|| self.change_field(Kind::Moves, name, COST_KEY, written))
   }

   /// Takes a move's own cost away, so that it pays the usual one. Tells whether it had one.
   pub fn reset_move_cost(&self, name: &str) -> Outcome<bool> {
      self.amend_entry(Kind::Moves, name, |entry| {
         entry.remove(COST_KEY).is_some_and(|cost| !cost.is_null())
      })
   }
}
