//! What battlers and moves spend: hit points, energy, uses of a move.

use super::common::{
   I16_MAX, NONE8, NONE16, Texts, U8_MAX, U16_MAX, check_keys, integer, is_lower_name, joined, name_of,
   names_of, number, pair_of, part, plain, position,
};
use super::layout::{CUSTOM_ROLE_BASE, Layout, ROLES, highest};
use super::limits::PlatformLimits;
use super::turn::{REGEN_PHASE, has_phase};
use crate::compilers::ruleset::{Formula, Range, Ranges, Ruleset, interval};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// Whose a resource is.
pub const SCOPES: [&str; 2] = [BATTLER, MOVE];

/// A battler's resource.
pub const BATTLER: &str = "battler";

/// A move's resource.
pub const MOVE: &str = "move";

/// What an empty resource does.
pub const EMPTY_RULES: [&str; 2] = ["none", FAINT];

/// The resource without which a battler faints: hit points.
pub const FAINT: &str = "faint";

/// A resource without a role.
pub const NO_ROLE: i64 = 0xFF;

/// Lowest and highest number a resource restores per turn.
pub const REGEN_RANGE: (i64, i64) = (-I16_MAX - 1, I16_MAX);

/// Most formulas of resources.
pub const MAX_FORMULAS: usize = NONE8 as usize;

/// The engine's roles that hold resources, with whose they are.
pub const STORAGE_ROLES: [(&str, &str); 3] = [("current_hp", BATTLER), ("pp", MOVE), ("pp_ups", MOVE)];

/// What each kind of formula takes.
pub const FORMULA_INPUTS: [(&str, [&str; 2]); 3] = [
   ("max", ["base", "raises"]),
   ("regen", ["value", "max"]),
   ("cost", ["value", "max"]),
];

/// What a move costs when it does not say.
pub const DEFAULT_COST: i64 = 1;

/// The keys of a move that no resource can take as its base.
pub const MOVE_FIELDS: [&str; 11] = [
   "accuracy",
   "category",
   "cost",
   "crit_stage",
   "editor",
   "flags",
   "name",
   "power",
   "priority",
   "target",
   "type",
];

/// The keys of a resource.
const RESOURCE_KEYS: [&str; 10] = [
   "name", "label", "scope", "stat", "base", "max", "raises", "persist", "empty", "regen",
];

/// The highest amount a pool holds.
pub fn storage_max(scope: &str) -> i64 {
   if scope == MOVE { U8_MAX } else { U16_MAX }
}

/// The widest role a pool is saved in.
pub fn storage_bits(scope: &str) -> i64 {
   if scope == MOVE { 8 } else { 16 }
}

fn scope_of(resource: &Json) -> &str {
   resource.text("scope_name").unwrap_or_default()
}

fn is_faint(resource: &Json) -> bool {
   EMPTY_RULES.get(number(resource, "empty") as usize) == Some(&FAINT)
}

/// The ruleset that names a battle's formulas.
#[derive(Clone, Copy)]
pub struct Formulas<'a> {
   /// The ruleset.
   pub ruleset: &'a Ruleset,
   /// Its file's name.
   pub name: &'a str,
}

impl Formulas<'_> {
   fn check(&self, name: &str, purpose: &str, at: &str) -> Outcome<()> {
      let named = self.ruleset.named_formulas();
      let inputs = FORMULA_INPUTS
         .iter()
         .find(|(own, _)| *own == purpose)
         .map_or(String::new(), |(_, inputs)| inputs.join(", "));
      let Some(formula) = named.get(name) else {
         refuse!(
            "{at}: names a formula of {} with \"args\" ({inputs}); its named formulas: {}",
            self.name,
            joined(named.keys(), "none")
         );
      };

      if formula.inputs.len() != 2 {
         refuse!(
            "{at}: {}'s {name} takes {} args; a {purpose} formula takes ({inputs})",
            self.name,
            formula.inputs.len()
         );
      }

      Ok(())
   }

   /// A number, or the name of a formula: `(number, name)`.
   fn amount(&self, value: &Json, purpose: &str, range: (i64, i64), at: &str) -> Outcome<(i64, Json)> {
      if let Some(name) = value.as_text() {
         self.check(name, purpose, at)?;
         return Ok((0, value.clone()));
      }

      Ok((integer(value, range.0, range.1, at)?, Json::Null))
   }

   fn of(&self, name: Option<&str>) -> Option<&Formula> {
      self.ruleset.formulas.get(name?).map(|formula| &**formula)
   }
}

/// The role that keeps a pool or its raises.
fn storage_role(name: &Json, layout: &Layout, scope: &str, key: &str, at: &str) -> Outcome<i64> {
   let at = format!("{at}.{key}");
   let Some(text) = name.as_text() else {
      refuse!("{at}: names a record role");
   };
   let shown = repr_text(text);
   let Some(role) = layout.role(text) else {
      refuse!("{at}: the layout holds no role {shown}");
   };
   let is_engine = role.id < CUSTOM_ROLE_BASE;
   let own_scope = STORAGE_ROLES
      .iter()
      .find(|(own, _)| is_engine && *own == ROLES[role.id as usize].name)
      .map(|(_, scope)| *scope);

   if is_engine && own_scope != Some(scope) {
      let fits = STORAGE_ROLES.iter().filter(|(_, own)| *own == scope);
      refuse!(
         "{at}: {shown} is an engine role the engine fills itself; a {scope} resource names {} or a custom role",
         joined(fits.map(|(role, _)| role), "")
      );
   }

   let (wanted, why) = if scope == MOVE {
      (layout.move_slots, "one per move slot")
   } else {
      (1, "one")
   };

   if role.count != wanted {
      refuse!(
         "{at}: {shown} holds {} element(s); a {scope} resource needs {wanted} ({why})",
         role.count
      );
   }

   if role.width > storage_bits(scope) {
      refuse!(
         "{at}: {shown} is {} bits wide; a {scope} pool is stored in {}",
         role.width,
         storage_bits(scope)
      );
   }

   Ok(role.id)
}

/// Compiles the resources.
#[allow(clippy::too_many_arguments)]
pub fn compile_resources(
   entries: Option<&Json>,
   stats: &[Json],
   layout: &Layout,
   formulas: Formulas<'_>,
   turn: &Json,
   limits: &PlatformLimits,
   at: &str,
   texts: &Texts,
) -> Outcome<Vec<Json>> {
   let at = format!("{at}: resources");
   let Some(entries) = entries.and_then(Json::as_array).filter(|list| !list.is_empty()) else {
      refuse!(
         "{at}: a list of resources; a battle needs at least the battler resource with \"empty\": \"faint\" on the \
          pool stat (hit points)"
      );
   };
   let pool = stats
      .iter()
      .find(|stat| super::common::is_true(stat, "pool"))
      .map_or("", name_of);
   let mut resources: Vec<Json> = Vec::new();
   let mut roles_used: Vec<(i64, String)> = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let shown = if entry.as_object().is_some() {
         plain(entry.get("name"))
      } else {
         plain(Some(entry))
      };
      let place = format!("{at}[{index}] ({shown})");
      let mut resource = compile_resource(entry, &resources, stats, pool, formulas, &place, texts)?;
      let scope = scope_of(&resource).to_string();

      if scope == MOVE
         && let Some(raises) = entry.get("raises")
      {
         if resource.given("max").is_none() {
            refuse!("{place}.raises: raises only change a \"max\" formula of (base, raises)");
         }

         let role = storage_role(raises, layout, &scope, "raises", &place)?;
         resource.set("raises", role);
         resource.set("raises_name", raises.clone());
      }

      if let Some(persist) = entry.given("persist") {
         let role = storage_role(persist, layout, &scope, "persist", &place)?;
         resource.set("persist", role);
         resource.set("persist_name", persist.clone());
      }

      for key in ["persist", "raises"] {
         let role = number(&resource, key);

         if role == NO_ROLE {
            continue;
         }

         if let Some((_, other)) = roles_used.iter().find(|(own, _)| *own == role) {
            refuse!("{place}.{key}: the role is also {other}");
         }

         roles_used.push((role, format!("{}'s {key}", name_of(&resource))));
      }

      if let Some(regen) = entry.get("regen") {
         let (amount, formula) = formulas.amount(regen, "regen", REGEN_RANGE, &format!("{place}.regen"))?;
         resource.set("regen", amount);
         resource.set("regen_formula", formula);
      }

      if !is_faint(&resource) {
         let before = resources
            .iter()
            .filter(|own| scope_of(own) == scope && !is_faint(own))
            .count();
         resource.set("slot", before);
      }

      resources.push(resource);
   }

   check_counts(&resources, pool, turn, limits, &at)?;
   Ok(resources)
}

fn compile_resource(
   entry: &Json,
   before: &[Json],
   stats: &[Json],
   pool: &str,
   formulas: Formulas<'_>,
   at: &str,
   texts: &Texts,
) -> Outcome<Json> {
   check_keys(entry, &RESOURCE_KEYS, at)?;
   let name = part(entry, "name");
   let Some(name) = name.as_text().filter(|name| is_lower_name(name)) else {
      refuse!("{at}.name: a lower-case identifier, got {}", repr(name));
   };

   if before.iter().any(|own| name_of(own) == name) {
      refuse!("{at}: resource {} is declared twice", repr_text(name));
   }

   let Some(scope) = position(&SCOPES, entry.get("scope")) else {
      refuse!(
         "{at}.scope: one of {}, got {}",
         SCOPES.join(", "),
         repr(part(entry, "scope"))
      );
   };
   let empty = match entry.get("empty") {
      None => Some(0),
      rule => position(&EMPTY_RULES, rule),
   };
   let Some(empty) = empty else {
      refuse!(
         "{at}.empty: one of {}, got {}",
         EMPTY_RULES.join(", "),
         repr(part(entry, "empty"))
      );
   };
   let label = entry.get("label").unwrap_or(part(entry, "name"));
   let label = texts.text(label, &format!("{at}.label"))?;
   let (mut stat, mut base, mut max) = (NONE8, Json::Null, Json::Null);

   if SCOPES[scope] == BATTLER {
      if let Some(key) = ["base", "max", "raises"].into_iter().find(|key| entry.has(key)) {
         refuse!("{at}.{key}: only a move resource has a {key}");
      }

      let stat_names = names_of(stats);
      let Some(own) = position(&stat_names, entry.get("stat")) else {
         refuse!(
            "{at}.stat: the stat that is its maximum, one of {}",
            stat_names.join(", ")
         );
      };
      stat = own as i64;

      if EMPTY_RULES[empty] == FAINT && stat_names[own] != pool {
         refuse!(
            "{at}: the faint resource is the pool stat's ({}): hit points",
            repr_text(pool)
         );
      }
   } else {
      if entry.has("stat") {
         refuse!("{at}.stat: a move resource's maximum is its \"max\" formula of the move's base");
      }

      if EMPTY_RULES[empty] == FAINT {
         refuse!("{at}.empty: only a battler resource faints its battler");
      }

      base = part(entry, "base").clone();
      let is_free = |name: &&str| is_lower_name(name) && !MOVE_FIELDS.contains(name);

      if base.as_text().filter(is_free).is_none() {
         let taken = MOVE_FIELDS.iter().filter(|field| **field != "editor");
         refuse!(
            "{at}.base: the move field holding its base (a lower-case identifier that is not one of {}), got {}",
            joined(taken, ""),
            repr(&base)
         );
      }

      if before.iter().any(|own| part(own, "base") == &base) {
         refuse!("{at}.base: another resource reads the move field {}", repr(&base));
      }

      if let Some(formula) = entry.get("max") {
         let place = format!("{at}.max");
         formulas.check(formula.as_text().unwrap_or_default(), "max", &place)?;
         max = formula.clone();
      }
   }

   Ok(Json::object([
      ("name", name.into()),
      ("label", label),
      ("scope", scope.into()),
      ("scope_name", SCOPES[scope].into()),
      ("empty", empty.into()),
      ("stat", stat.into()),
      ("base", base),
      ("max", max),
      ("raises", NO_ROLE.into()),
      ("raises_name", Json::Null),
      ("persist", NO_ROLE.into()),
      ("persist_name", Json::Null),
      ("regen", 0.into()),
      ("regen_formula", Json::Null),
      ("slot", NONE8.into()),
   ]))
}

fn check_counts(
   resources: &[Json],
   pool: &str,
   turn: &Json,
   limits: &PlatformLimits,
   at: &str,
) -> Outcome<()> {
   let faint = resources.iter().filter(|own| is_faint(own)).count();

   if faint != 1 {
      refuse!(
         "{at}: exactly one battler resource has \"empty\": \"faint\" (the pool stat's {}: hit points); found {faint}",
         repr_text(pool)
      );
   }

   let count = |scope: &str| resources.iter().filter(|own| scope_of(own) == scope).count() as i64;
   let (battler, moves) = (count(BATTLER), count(MOVE));

   if battler > limits.battler_resources {
      refuse!(
         "{at}: {battler} battler resources; this platform's engine holds {} (hit points included)",
         limits.battler_resources
      );
   }

   if moves > limits.move_resources {
      refuse!(
         "{at}: {moves} move resources; this platform's engine holds {}",
         limits.move_resources
      );
   }

   let restored: Vec<&str> = resources
      .iter()
      .filter(|own| number(own, "regen") != 0 || own.given("regen_formula").is_some())
      .map(name_of)
      .collect();

   if !restored.is_empty() && !has_phase(turn, REGEN_PHASE) {
      refuse!(
         "{at}: {} regenerate(s) at the end of the turn: the turn's end_of_turn needs a {{\"run\": \"regen\"}} phase",
         restored.join(", ")
      );
   }

   Ok(())
}

/// What a move costs.
pub fn compile_cost(
   entry: &Json,
   resources: &[Json],
   formulas: Formulas<'_>,
   at: &str,
) -> Outcome<Vec<Json>> {
   let made = |resource: usize, amount: i64, formula: Json| {
      Json::object([
         ("resource", resource.into()),
         ("amount", amount.into()),
         ("formula", formula),
      ])
   };
   let Some(cost) = entry.get("cost") else {
      let own = resources.iter().enumerate();
      let own = own.filter(|(_, resource)| scope_of(resource) == MOVE);
      return Ok(own
         .map(|(index, _)| made(index, DEFAULT_COST, Json::Null))
         .collect());
   };
   let at = format!("{at}.cost");
   let Some(given) = cost.as_object() else {
      refuse!("{at}: an object {{resource: amount or formula}}");
   };
   let names = names_of(resources);

   if let Some(name) = given.keys().find(|name| !names.contains(&name.as_str())) {
      refuse!(
         "{at}: unknown resource {} (resources: {})",
         repr_text(name),
         names.join(", ")
      );
   }

   let mut costs = Vec::new();

   for (index, resource) in resources.iter().enumerate() {
      let name = name_of(resource);
      let Some(value) = given.get(name) else {
         continue;
      };
      let range = (0, storage_max(scope_of(resource)));
      let (amount, formula) = formulas.amount(value, "cost", range, &format!("{at}.{name}"))?;

      if amount != 0 || !formula.is_null() {
         costs.push(made(index, amount, formula));
      }
   }

   Ok(costs)
}

/// The base of each move resource of a move.
pub fn move_bases(entry: &Json, resources: &[Json], at: &str) -> Outcome<Vec<i64>> {
   let mut bases = Vec::new();

   for resource in resources.iter().filter(|own| scope_of(own) == MOVE) {
      let base = resource.text("base").unwrap_or_default();
      let Some(value) = entry.get(base) else {
         refuse!(
            "{at}: needs {} (the base of the move resource {}; no default)",
            repr_text(base),
            repr_text(name_of(resource))
         );
      };
      bases.push(integer(value, 0, U8_MAX, &format!("{at}.{base}"))?);
   }

   Ok(bases)
}

/// The keys of a move that are bases of resources.
pub fn base_fields(resources: &[Json]) -> Vec<&str> {
   resources.iter().filter_map(|own| own.text("base")).collect()
}

/// The highest value of a role a resource names.
fn role_top(layout: &Layout, resource: &Json, key: &str) -> Option<i64> {
   let role = layout.role(resource.text(key)?)?;
   Some(highest(role.width))
}

/// The base a move gives a resource.
fn base_of(resource: &Json, compiled_move: &Json) -> i64 {
   let slot = number(resource, "slot") as usize;
   let base = compiled_move.entries("base").get(slot);
   base.and_then(Json::as_integer).unwrap_or_default()
}

/// The lowest and highest base the moves give a resource.
fn base_range(resource: &Json, moves: &[Json]) -> Range {
   let bases = moves.iter().map(|own| base_of(resource, own));
   (
      bases.clone().min().unwrap_or_default(),
      bases.max().unwrap_or_default(),
   )
}

/// The most a pool can hold.
pub fn pool_cap(resource: &Json, layout: &Layout, stat_cap: i64, stats: &[Json]) -> i64 {
   let stat = stats.get(number(resource, "stat") as usize);
   let cap = if scope_of(resource) == MOVE {
      storage_max(MOVE)
   } else if let Some(bounds) = stat.and_then(|stat| stat.given("bounds")) {
      pair_of(bounds).1.min(U16_MAX)
   } else {
      stat_cap.min(U16_MAX)
   };
   role_top(layout, resource, "persist_name").map_or(cap, |top| cap.min(top))
}

/// The most a move's pool can be, from its base and raises.
fn move_max(resource: &Json, moves: &[Json], formulas: Formulas<'_>, layout: &Layout) -> Outcome<i64> {
   let bases = base_range(resource, moves);
   let Some(formula) = formulas.of(resource.text("max")) else {
      return Ok(bases.1);
   };
   let raises = role_top(layout, resource, "raises_name").unwrap_or_default();
   let ranges: Ranges = formula.inputs.iter().cloned().zip([bases, (0, raises)]).collect();
   let place = format!("{} max", name_of(resource));
   let (_, high) = interval(&formula.tree, &ranges, &formulas.ruleset.constants, &place, None)?;
   Ok(high.min(formula.range.1))
}

/// The most a pool holds with the battle's data.
fn pool_top(
   resource: &Json,
   moves: &[Json],
   formulas: Formulas<'_>,
   layout: &Layout,
   stats: &[Json],
) -> Outcome<i64> {
   if scope_of(resource) == MOVE {
      return Ok(move_max(resource, moves, formulas, layout)?.min(storage_max(MOVE)));
   }

   let stat = &stats[number(resource, "stat") as usize];
   Ok(pair_of(part(stat, "bounds")).1.min(storage_max(BATTLER)))
}

/// Checks that the role a pool is saved in holds all of it.
pub fn check_persist_roles(
   resources: &[Json],
   moves: &[Json],
   formulas: Formulas<'_>,
   layout: &Layout,
   stats: &[Json],
   at: &str,
) -> Outcome<()> {
   for (index, resource) in resources.iter().enumerate() {
      let Some(role) = resource.text("persist_name") else {
         continue;
      };
      let need = pool_top(resource, moves, formulas, layout, stats)?;
      let width = layout.role(role).map_or(0, |role| role.width);

      if need <= highest(width) {
         continue;
      }

      let why = if scope_of(resource) == BATTLER {
         let stat = &stats[number(resource, "stat") as usize];
         format!("its stat {} reaches {need}", repr_text(name_of(stat)))
      } else {
         match resource.text("max") {
            Some(formula) => format!("its max formula {} reaches {need}", repr_text(formula)),
            None => format!("its largest base reaches {need}"),
         }
      };
      refuse!(
         "{at}: resources[{index}] ({}).persist: the role {} is {width} bits wide (up to {}); {why}, so the \
          write-back would truncate it",
         name_of(resource),
         repr_text(role),
         highest(width)
      );
   }

   Ok(())
}

/// The most a move's own pool holds, and why.
fn move_pool_top(
   resource: &Json,
   compiled_move: &Json,
   formulas: Formulas<'_>,
   layout: &Layout,
) -> Outcome<(i64, String)> {
   let cap = pool_cap(resource, layout, storage_max(MOVE), &[]);
   let base = base_of(resource, compiled_move);
   let Some(formula) = resource.text("max") else {
      let field = resource.text("base").unwrap_or_default();
      return Ok((
         base.min(cap),
         format!("the move's base {} is {base}", repr_text(field)),
      ));
   };
   let top = move_max(resource, std::slice::from_ref(compiled_move), formulas, layout)?;
   Ok((
      top.min(cap),
      format!(
         "its max formula {} of the move's base {base} and the raises",
         repr_text(formula)
      ),
   ))
}

/// Checks that every move's cost can be paid.
#[allow(clippy::too_many_arguments)]
pub fn check_costs(
   resources: &[Json],
   moves: &[Json],
   layout: &Layout,
   rules: &Json,
   stats: &[Json],
   at: &str,
   entries: &[Json],
   formulas: Formulas<'_>,
) -> Outcome<()> {
   let fallback = number(rules, "fallback_move");

   if fallback != NONE16
      && let Some(entry) = entries.get(fallback as usize)
      && let Some(cost) = part(entry, "cost").as_object()
      && cost.values().any(|amount| *amount != Json::Integer(0))
   {
      refuse!(
         "{at}: moves[{fallback}] ({}) is rules.fallback_move, which pays nothing: give it no cost",
         name_of(entry)
      );
   }

   for (index, own) in moves.iter().enumerate() {
      if index as i64 == fallback {
         continue;
      }

      for cost in own
         .entries("cost")
         .iter()
         .filter(|cost| cost.given("formula").is_none())
      {
         let resource = &resources[number(cost, "resource") as usize];
         let name = name_of(resource);
         let (top, why) = if scope_of(resource) == MOVE {
            move_pool_top(resource, own, formulas, layout)?
         } else {
            let stat = &stats[number(resource, "stat") as usize];
            let top = pool_cap(resource, layout, number(rules, "stat_cap"), stats);
            (top, format!("its stat {}", repr_text(name_of(stat))))
         };
         let amount = number(cost, "amount");
         let faints = is_faint(resource);

         if amount > top || (faints && amount >= top) {
            let rule = if faints {
               "paying never faints the user, so the pool must hold more than the cost"
            } else {
               "the move is usable only while the pool holds at least the cost"
            };
            refuse!(
               "{at}: moves[{index}].cost.{name}: {amount} can never be paid: the {name} pool holds at most {top} \
                ({why}), and {rule}"
            );
         }
      }
   }

   Ok(())
}

/// Refuses a formula whose input does not take every value it gets.
fn covers(formula: &Formula, input: usize, need: Range, ruleset_name: &str, purpose: &str) -> Outcome<()> {
   let name = &formula.inputs[input];
   let have = formula.ranges.get(name).copied().unwrap_or_default();

   if have.0 > need.0 || have.1 < need.1 {
      refuse!(
         "{ruleset_name}: {} ({purpose}): input {} must cover [{}, {}] (the engine passes values in that range); it \
          declares [{}, {}]",
         formula.name,
         repr_text(name),
         need.0,
         need.1,
         have.0,
         have.1
      );
   }

   Ok(())
}

/// Refuses a formula whose values leave what the engine stores.
fn within(formula: &Formula, range: Range, ruleset_name: &str, purpose: &str) -> Outcome<()> {
   if formula.range.0 < range.0 || formula.range.1 > range.1 {
      refuse!(
         "{ruleset_name}: {} ({purpose}): range must lie within [{}, {}]",
         formula.name,
         range.0,
         range.1
      );
   }

   Ok(())
}

/// Checks every formula the resources and costs name.
pub fn check_formulas(
   resources: &[Json],
   moves: &[Json],
   formulas: Formulas<'_>,
   layout: &Layout,
   stat_cap: i64,
   stats: &[Json],
) -> Outcome<()> {
   for resource in resources {
      let cap = pool_cap(resource, layout, stat_cap, stats);
      let name = name_of(resource);

      if let Some(formula) = formulas.of(resource.text("max")) {
         let purpose = format!("{name} max");
         let raises = role_top(layout, resource, "raises_name").unwrap_or_default();
         covers(formula, 0, base_range(resource, moves), formulas.name, &purpose)?;
         covers(formula, 1, (0, raises), formulas.name, &purpose)?;
         within(formula, (0, storage_max(MOVE)), formulas.name, &purpose)?;
      }

      if let Some(formula) = formulas.of(resource.text("regen_formula")) {
         let purpose = format!("{name} regen");
         let most = storage_max(scope_of(resource));
         covers(formula, 0, (0, cap), formulas.name, &purpose)?;
         covers(formula, 1, (0, cap), formulas.name, &purpose)?;
         within(formula, (-most, most), formulas.name, &purpose)?;
      }
   }

   for cost in moves.iter().flat_map(|own| own.entries("cost")) {
      let Some(formula) = formulas.of(cost.text("formula")) else {
         continue;
      };
      let resource = &resources[number(cost, "resource") as usize];
      let purpose = format!("a {} cost", name_of(resource));
      let cap = pool_cap(resource, layout, stat_cap, stats);
      covers(formula, 0, (0, cap), formulas.name, &purpose)?;
      covers(formula, 1, (0, cap), formulas.name, &purpose)?;
      within(
         formula,
         (0, storage_max(scope_of(resource))),
         formulas.name,
         &purpose,
      )?;
   }

   Ok(())
}

/// The formulas the resources and costs name, each once.
pub fn formula_names(resources: &[Json], moves: &[Json]) -> Outcome<Vec<String>> {
   let of_resources = resources
      .iter()
      .flat_map(|own| [own.text("max"), own.text("regen_formula")]);
   let of_moves = moves
      .iter()
      .flat_map(|own| own.entries("cost"))
      .map(|cost| cost.text("formula"));
   let mut names: Vec<String> = Vec::new();

   for name in of_resources.chain(of_moves).flatten() {
      if !names.iter().any(|own| own == name) {
         names.push(name.to_string());
      }
   }

   if names.len() > MAX_FORMULAS {
      refuse!(
         "{} distinct resource formulas; the engine numbers at most {MAX_FORMULAS} ({NONE8} is \"no formula\")",
         names.len()
      );
   }

   Ok(names)
}
