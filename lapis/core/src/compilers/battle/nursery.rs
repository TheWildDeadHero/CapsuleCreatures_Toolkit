//! Eggs, and the nurseries where creatures stay.

use std::rc::Rc;

use super::combine::{Combinations, CombineScope, CombineSource, EGG, ExpressionKind, ScopeSlots};
use super::common::{
   NONE8, NONE16, U16_MAX, check_keys, integer_or, is_lower_name, joined, name_of, names_of, number, part,
};
use super::content::picture_key;
use super::field::is_text_up_to;
use super::growth::Growth;
use super::layout::{Layout, highest, name_hash, role_key};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// The structure's rules for eggs.
pub const EGGS_KEY: &str = "eggs";

/// The structure's only nursery.
pub const NURSERY_KEY: &str = "nursery";

/// The structure's nurseries when it names them.
pub const NURSERIES_KEY: &str = "nurseries";

/// The name of a nursery without one.
pub const DEFAULT_NURSERY_NAME: &str = "nursery";

/// Before a nursery's name in its save key.
const SAVE_KEY_PREFIX: &str = "nursery:";

/// Longest name of a nursery.
pub const MAX_NURSERY_NAME: usize = 24;

/// What a nursery's expressions call the creature that stays.
pub const STAY_RECORD: &str = "held";

/// What they know of its stay.
pub const STAY_PARTS: [&str; 4] = ["level", "levels_gained", "count", "slot"];

/// Whether something takes eggs.
pub const ALLOW_EGGS: &str = "allow_eggs";

/// What an egg is called when the structure does not say.
pub const DEFAULT_EGG_NAME: &str = "Egg";

/// Longest name of an egg.
pub const MAX_EGG_NAME_CHARS: usize = 10;

/// The scale of a nursery's odds.
pub const DEFAULT_ODDS_SCALE: i64 = 100;

/// Most steps of an egg cycle.
pub const MAX_CYCLE_STEPS: i64 = U16_MAX;

/// The steps of an egg cycle when a method does not say.
pub const DEFAULT_CYCLE_STEPS: i64 = 256;

/// The variable with the member that hatches.
pub const EGG_MEMBER_VARIABLE: &str = "egg_member";

/// The parts of a battle's data that can take eggs, with the flag of each.
const EGG_FLAGS: [(&str, i64); 4] = [("rules", 1), ("recruit", 2), ("lead", 4), ("transformation", 8)];

/// The flag of eggs from another game that hatch on the way.
pub const HATCHES_ON_TRANSFER: i64 = 16;

/// What happens with eggs that come from another game.
pub const TRANSFER_EGGS_KEY: &str = "transfer_eggs";

/// The choices for it.
pub const TRANSFER_EGGS: [&str; 2] = ["refuse", "hatch"];

/// The name every game's egg role is transferred by.
pub const EGG_TRANSFER_NAME: &str = "egg";

/// The flag of a nursery where creatures gain experience.
const GAINS: i64 = 1;

/// The flag of a nursery with a fee.
const HAS_FEE: i64 = 2;

/// The kind of a nursery's method.
pub const NURSERY_KIND: &str = "nursery";

/// The keys of the rules for eggs.
pub const EGG_KEYS: [&str; 8] = [
   "role",
   "counter",
   "cycles_field",
   "step_effect",
   "hatch_script",
   "name",
   "sprite",
   "sprite_field",
];

/// The keys of a nursery; a named one has all of them.
const NURSERY_KEYS: [&str; 7] = ["name", "slots", "method", "check", "odds_scale", "gain", "fee"];

/// A stored custom role with one value: its id and highest value.
pub(super) fn single_role(layout: &Layout, name: &Json, at: &str) -> Outcome<(i64, i64)> {
   let given = name.as_text().filter(|name| layout.is_custom(name));
   let Some(role) = given.and_then(|name| layout.role(name)) else {
      refuse!("{at}: {} is not a stored custom role of the layout", repr(name));
   };

   if role.count != 1 {
      refuse!("{at}: {} must be a custom role of one element", repr(name));
   }

   Ok((role.id, highest(role.width)))
}

/// The position of a record of the structure by name.
fn record_position(records: &[Json], name: &Json, what: &str, at: &str) -> Outcome<usize> {
   let found = records
      .iter()
      .position(|own| Some(name_of(own)) == name.as_text());
   match found {
      Some(index) => Ok(index),
      None => refuse!(
         "{at}: {} is not a {what} ({})",
         repr(name),
         joined(names_of(records), "none declared")
      ),
   }
}

/// The position of a step effect by name.
pub(super) fn step_position(steps: &[Json], name: &Json, at: &str) -> Outcome<usize> {
   record_position(steps, name, "step effect", at)
}

/// Whether a part of the manifest takes eggs.
fn takes_eggs(source: &Json, at: &str) -> Outcome<bool> {
   yes_or_no(source, ALLOW_EGGS, at)
}

fn yes_or_no(source: &Json, key: &str, at: &str) -> Outcome<bool> {
   match source.get(key).map_or(Some(false), Json::as_bool) {
      Some(value) => Ok(value),
      None => refuse!("{at}.{key}: true or false"),
   }
}

/// The bits of the entries of a list that take eggs.
fn egg_mask(battle: &Json, key: &str, at: &str) -> Outcome<i64> {
   let mut mask = 0;

   for (index, entry) in battle.entries(key).iter().enumerate() {
      if takes_eggs(entry, &format!("{at}: {key}[{index}]"))? {
         mask |= 1 << index;
      }
   }

   Ok(mask)
}

/// Checks that the egg role's counter holds the steps of every egg.
fn check_counter(
   combinations: &Combinations,
   species: &[Json],
   cycles: &str,
   counter: (&Json, i64),
   at: &str,
) -> Outcome<()> {
   let cycles = species.iter().map(|own| number(part(own, "fields"), cycles));
   let most = cycles.max().unwrap_or(0);
   let (counter, highest) = counter;

   for method in egg_methods(combinations) {
      let cycle_steps = number(method, "cycle_steps");
      let steps = most * cycle_steps;

      if steps > highest {
         refuse!(
            "{at}.counter: {} holds up to {highest}; {} seeds up to {most} x {cycle_steps} = {steps} steps",
            repr(counter),
            repr_text(name_of(method))
         );
      }
   }

   Ok(())
}

/// The methods that give eggs.
fn egg_methods(combinations: &Combinations) -> impl Iterator<Item = &Json> {
   let methods = combinations.methods.iter();
   methods.filter(|method| method.text("delivery") == Some(EGG))
}

/// Compiles the rules for eggs; `null` when there are none.
pub fn compile_eggs(
   source: &CombineSource<'_>,
   steps: &[Json],
   combinations: &Combinations,
   structure_at: &str,
) -> Outcome<Json> {
   let battle = source.battle;
   let Some(eggs) = battle.given(EGGS_KEY) else {
      if let Some(method) = egg_methods(combinations).next() {
         refuse!(
            "{structure_at}: combine_methods {} delivers eggs: the structure needs its {EGGS_KEY} section",
            repr_text(name_of(method))
         );
      }

      return Ok(Json::Null);
   };
   let at = format!("{structure_at}: {EGGS_KEY}");
   check_keys(eggs, &EGG_KEYS, &at)?;
   let fields = source.words.species_fields;
   let field = |key: &str| {
      let name = part(eggs, key);
      record_position(fields, name, "species field", &format!("{at}.{key}"))
   };
   let (role, _) = single_role(source.layout, part(eggs, "role"), &format!("{at}.role"))?;
   let counter = part(eggs, "counter");
   let (counter_role, counter_max) = single_role(source.layout, counter, &format!("{at}.counter"))?;

   if part(eggs, "role") == counter {
      refuse!("{at}: role and counter must be two roles");
   }

   let cycles = field("cycles_field")?;
   let step = part(eggs, "step_effect");
   let step_effect = step_position(steps, step, &format!("{at}.step_effect"))?;
   let cycles_name = name_of(&fields[cycles]);
   check_counter(
      combinations,
      source.words.species,
      cycles_name,
      (counter, counter_max),
      &at,
   )?;
   let script = part(eggs, "hatch_script");

   if !script.is_null() && script.as_text().is_none() {
      refuse!("{at}.hatch_script: a script name (or leave it out)");
   }

   let default_name = DEFAULT_EGG_NAME.into();
   let name = eggs.get("name").unwrap_or(&default_name);

   if !is_text_up_to(name, MAX_EGG_NAME_CHARS) {
      refuse!("{at}.name: 1 to {MAX_EGG_NAME_CHARS} letters");
   }

   let sprite = part(eggs, "sprite");

   if !sprite.is_null() && sprite.as_text().is_none_or(str::is_empty) {
      refuse!("{at}.sprite: an asset name (or leave it out)");
   }

   let sprite_field = match eggs.given("sprite_field") {
      Some(_) => field("sprite_field")? as i64,
      None => NONE8,
   };
   let mut flags = 0;

   for (key, flag) in EGG_FLAGS {
      if takes_eggs(part(battle, key), &format!("{structure_at}: {key}"))? {
         flags |= flag;
      }
   }

   flags |= transfer_flags(battle, structure_at)?;
   let actions = egg_mask(battle, "field_actions", structure_at)?;
   let steps = egg_mask(battle, "step_effects", structure_at)?;
   Ok(Json::object([
      ("role", role.into()),
      ("role_name", part(eggs, "role").clone()),
      ("counter", counter_role.into()),
      ("counter_name", counter.clone()),
      ("counter_max", counter_max.into()),
      ("cycles_field", cycles.into()),
      ("cycles_name", cycles_name.into()),
      ("step_effect", step_effect.into()),
      ("step_name", step.clone()),
      ("hatch_script", script.clone()),
      ("name", name.clone()),
      ("name_text", source.texts.text(name, &format!("{at}.name"))?),
      (
         "sprite",
         picture_key(Some(sprite), &format!("{at}.sprite"))?.into(),
      ),
      ("sprite_name", sprite.clone()),
      ("sprite_field", sprite_field.into()),
      ("sprite_field_name", part(eggs, "sprite_field").clone()),
      ("flags", flags.into()),
      ("field_actions", actions.into()),
      ("step_effects", steps.into()),
   ]))
}

/// The flag for eggs that come from another game.
pub fn transfer_flags(battle: &Json, at: &str) -> Outcome<i64> {
   let rule = battle
      .get(TRANSFER_EGGS_KEY)
      .map_or(Some(TRANSFER_EGGS[0]), Json::as_text);

   match rule.filter(|rule| TRANSFER_EGGS.contains(rule)) {
      Some(rule) if rule == TRANSFER_EGGS[1] => Ok(HATCHES_ON_TRANSFER),
      Some(_) => Ok(0),
      None => refuse!("{at}: {TRANSFER_EGGS_KEY}: one of {}", TRANSFER_EGGS.join(", ")),
   }
}

/// Checks that no other role has the key every game's egg role is transferred by.
pub fn check_egg_transfer(layout: &Layout, eggs: &Json, at: &str) -> Outcome<()> {
   let Some(role_name) = eggs.text("role_name") else {
      return Ok(());
   };
   let key = role_key(EGG_TRANSFER_NAME);
   let clash = layout
      .custom
      .iter()
      .find(|role| role.name != role_name && role_key(&role.name) == key);

   if let Some(role) = clash {
      refuse!(
         "{at}: monster_layout: the custom role {} has the egg role's transfer key (the name {}); rename it or make it \
          the egg role",
         repr_text(&role.name),
         repr_text(EGG_TRANSFER_NAME)
      );
   }

   Ok(())
}

/// Gives the egg role the key every game's egg role is transferred by, whatever it is called.
pub fn key_egg_role(layout: &mut Layout, eggs: &Json) {
   let name = eggs.text("role_name");

   for role in layout
      .custom
      .iter_mut()
      .filter(|role| Some(role.name.as_str()) == name)
   {
      role.transfer_key = role_key(EGG_TRANSFER_NAME);
   }
}

/// A nursery in the structure.
#[derive(Clone, Debug)]
pub struct NurserySource<'a> {
   /// Its name.
   pub name: &'a str,
   /// Its rules.
   pub rules: &'a Json,
   /// Where it is, for messages.
   pub at: String,
}

/// The structure's nurseries: the only one, or those it names.
pub fn nursery_sources<'a>(battle: &'a Json, at: &str) -> Outcome<Vec<NurserySource<'a>>> {
   let only = battle.given(NURSERY_KEY);
   let Some(several) = battle.given(NURSERIES_KEY) else {
      let source = |rules: &'a Json| NurserySource {
         name: DEFAULT_NURSERY_NAME,
         rules,
         at: format!("{at}: {NURSERY_KEY}"),
      };
      return Ok(only.map(source).into_iter().collect());
   };

   if only.is_some() {
      refuse!("{at}: {NURSERY_KEY} or {NURSERIES_KEY}, not both");
   }

   let Some(several) = several.as_array().filter(|several| !several.is_empty()) else {
      refuse!("{at}: {NURSERIES_KEY}: a list of one or more nurseries");
   };
   let mut sources: Vec<NurserySource<'a>> = Vec::new();

   for (index, rules) in several.iter().enumerate() {
      let at = format!("{at}: {NURSERIES_KEY}[{index}]");
      check_keys(rules, &NURSERY_KEYS, &at)?;
      let name = rules
         .text("name")
         .filter(|name| name.len() <= MAX_NURSERY_NAME && is_lower_name(name));
      let Some(name) = name else {
         refuse!("{at}.name: 1 to {MAX_NURSERY_NAME} lower-case letters, digits and _ (a letter first)");
      };

      if sources.iter().any(|other| other.name == name) {
         refuse!("{at}.name: {} is the name of two nurseries", repr_text(name));
      }

      sources.push(NurserySource { name, rules, at });
   }

   Ok(sources)
}

/// Every expression of the nurseries, right or wrong.
pub fn nursery_texts(battle: &Json) -> Vec<&str> {
   let only = battle.get(NURSERY_KEY).into_iter();
   let sources = only.chain(battle.entries(NURSERIES_KEY));
   sources
      .flat_map(|source| ["gain", "fee"].map(|key| source.get(key)))
      .filter_map(|value| value?.text("value"))
      .collect()
}

/// Compiles the nurseries of a battle.
pub struct NurseryScope<'a> {
   /// What combinations are compiled with.
   pub source: &'a CombineSource<'a>,
   /// The compiled growth.
   pub growth: &'a Growth,
   /// The compiled step effects.
   pub steps: &'a [Json],
   /// Most slots of a nursery.
   pub most_slots: i64,
   /// Most nurseries.
   pub most_nurseries: i64,
}

impl NurseryScope<'_> {
   /// Whether a nursery has a gain or fee, and its own expression.
   fn value(
      &self,
      nursery: &NurserySource<'_>,
      key: &str,
      combinations: &mut Combinations,
      structure_at: &str,
   ) -> Outcome<(bool, i64)> {
      let rules = nursery.rules;
      let given = part(rules, key);

      if given.as_object().is_none() {
         return Ok((yes_or_no(rules, key, &nursery.at)?, NONE16));
      }

      let at = format!("{}.{key}", nursery.at);
      check_keys(given, &["value"], &at)?;
      let slots = ScopeSlots {
         roles: &[STAY_RECORD],
         places: &[Some(0)],
         least: 1,
      };
      let record = match &combinations.scope {
         Some(scope) => scope.clone(),
         None => Rc::new(self.growth.scope.clone()),
      };
      let words = &self.source.words;
      let mut scope = CombineScope::new(&slots, self.growth, record, words, structure_at)?;
      let ranges = [
         (0, words.level_max),
         (0, words.level_max),
         (1, self.most_slots),
         (0, self.most_slots - 1),
      ];

      for (name, range) in STAY_PARTS.into_iter().zip(ranges) {
         scope.set(name, range);
      }

      let expression = scope.compile(
         part(given, "value"),
         ExpressionKind::Base,
         &mut combinations.expressions,
         &format!("{} {key}", nursery.name),
         &format!("{at}.value"),
      )?;
      Ok((true, expression))
   }

   fn compile_one(
      &self,
      nursery: &NurserySource<'_>,
      combinations: &mut Combinations,
      structure_at: &str,
   ) -> Outcome<Json> {
      let (rules, at) = (nursery.rules, &nursery.at);
      let given = part(rules, "method");
      let is_nursery = |method: &&Json| method.text("kind") == Some(NURSERY_KIND);
      let found = combinations
         .methods
         .iter()
         .position(|method| Some(name_of(method)) == given.as_text() && is_nursery(&method));
      let Some(index) = found else {
         let kinds = combinations.methods.iter().filter(is_nursery).map(name_of);
         refuse!(
            "{at}.method: a combination method of kind {} ({})",
            repr_text(NURSERY_KIND),
            joined(kinds, "none declared")
         );
      };
      let method = &combinations.methods[index];
      let (least, most) = (number(method, "min"), number(method, "max"));
      let slots = integer_or(
         rules,
         "slots",
         most,
         (least, self.most_slots),
         &format!("{at}.slots"),
      )?;

      if slots < most {
         refuse!(
            "{at}.slots: {slots} slots; {} takes up to {most} inputs",
            repr(given)
         );
      }

      let check = step_position(self.steps, part(rules, "check"), &format!("{at}.check"))?;
      let scale = integer_or(
         rules,
         "odds_scale",
         DEFAULT_ODDS_SCALE,
         (1, U16_MAX),
         &format!("{at}.odds_scale"),
      )?;
      let (gains, gain) = self.value(nursery, "gain", combinations, structure_at)?;
      let (has_fee, fee) = self.value(nursery, "fee", combinations, structure_at)?;
      let flags = if gains { GAINS } else { 0 } | if has_fee { HAS_FEE } else { 0 };
      Ok(Json::object([
         ("name", nursery.name.into()),
         (
            "key",
            name_hash(&format!("{SAVE_KEY_PREFIX}{}", nursery.name)).into(),
         ),
         ("slots", slots.into()),
         ("method", index.into()),
         ("method_name", given.clone()),
         ("check", check.into()),
         ("check_name", part(rules, "check").clone()),
         ("odds_scale", scale.into()),
         ("gain", gains.into()),
         ("fee", has_fee.into()),
         ("gain_expr", gain.into()),
         ("fee_expr", fee.into()),
         ("flags", flags.into()),
      ]))
   }

   /// Compiles the nurseries into the combinations.
   pub fn compile(&self, combinations: &mut Combinations, structure_at: &str) -> Outcome<()> {
      let battle = self.source.battle;
      let sources = nursery_sources(battle, structure_at)?;

      if sources.len() as i64 > self.most_nurseries {
         refuse!(
            "{structure_at}: {NURSERIES_KEY}: {} nurseries (at most {} on this platform)",
            sources.len(),
            self.most_nurseries
         );
      }

      let is_named = battle.has(NURSERIES_KEY);
      let keys = if is_named {
         &NURSERY_KEYS[..]
      } else {
         &NURSERY_KEYS[1..]
      };

      for source in &sources {
         check_keys(source.rules, keys, &source.at)?;
         let made = self.compile_one(source, combinations, structure_at)?;
         let key = number(&made, "key");

         if combinations
            .nurseries
            .iter()
            .any(|other| number(other, "key") == key)
         {
            refuse!(
               "{}.name: {} has another nursery's save key; rename one",
               source.at,
               repr_text(source.name)
            );
         }

         combinations.nurseries.push(made);
      }

      combinations.has_named_nurseries = is_named;
      check_nursery_methods(combinations, structure_at)
   }
}

/// Checks that a nursery runs every method that needs one.
fn check_nursery_methods(combinations: &Combinations, at: &str) -> Outcome<()> {
   for method in &combinations.methods {
      let name = name_of(method);
      let mut nurseries = combinations.nurseries.iter();
      let is_run = nurseries.any(|nursery| nursery.text("method_name") == Some(name));

      if method.text("kind") == Some(NURSERY_KIND) && !is_run {
         refuse!(
            "{at}: combine_methods {} is a nursery method: the structure's {NURSERY_KEY} must run it (or one of its \
             {NURSERIES_KEY})",
            repr_text(name)
         );
      }
   }

   Ok(())
}
