//! What items are in the bag: their pocket, their price, how they are used, and the effect logic of their use.

use super::effect_owners::{owner_reference, parse_statement};
use super::kinds::Kind;
use super::project::BattleProject;
use super::structure::listed;
use crate::compilers::battle::growth::as_whole;
use crate::compilers::battle::inventory::{ITEM_FIELDS, ITEM_TARGETS, ITEM_USES, MAX_PRICE, item_fields};
use crate::compilers::effects::{INDENT, format};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// The key of an item's pocket.
pub const POCKET_KEY: &str = "pocket";

/// The key of an item's price.
pub const PRICE_KEY: &str = "price";

/// The key of where an item is used.
pub const USE_KEY: &str = "use";

/// The key of what an item is used on.
pub const TARGET_KEY: &str = "target";

const KEY_KEY: &str = "key";
const CONSUMED_KEY: &str = "consumed";
const HOLDABLE_KEY: &str = "holdable";
const EGGS_KEY: &str = "allow_eggs";

/// The fields of an item that are true or false.
pub const FLAG_FIELDS: [&str; 4] = [KEY_KEY, CONSUMED_KEY, HOLDABLE_KEY, EGGS_KEY];

/// The hooks of an item's use: outside of battles and in them.
pub const USE_HOOKS: [&str; 2] = ["use_field", "use_battle"];

/// What an item without a use or a target has there.
const NOTHING: &str = "none";

/// The statement of a new use handler.
pub(super) const NEW_USE_BODY: &str = "fail;";

/// The kind of owner an item's effect logic has.
pub(super) const ITEM_OWNER: &str = "item";

/// The use hooks an item's use needs.
pub fn hooks_needed(usage: &str) -> Vec<&'static str> {
   let is_needed = match usage {
      "field" => [true, false],
      "battle" => [false, true],
      "both" => [true, true],
      _ => [false, false],
   };
   USE_HOOKS
      .into_iter()
      .zip(is_needed)
      .filter(|(_, needed)| *needed)
      .map(|(hook, _)| hook)
      .collect()
}

/// What an item has in a field it does not state.
fn default_of(field: &str, is_key: bool) -> Json {
   match field {
      POCKET_KEY => Json::Null,
      PRICE_KEY => 0.into(),
      USE_KEY | TARGET_KEY => NOTHING.into(),
      CONSUMED_KEY | HOLDABLE_KEY => (!is_key).into(),
      _ => false.into(),
   }
}

/// A handler written as a source has it inside its owner.
fn handler_text(owner: &Json, handler: &Json) -> Outcome<String> {
   let alone = Json::object([
      ("owner", owner.get("owner").cloned().unwrap_or_default()),
      ("handlers", Json::Array(vec![handler.clone()])),
   ]);
   let tree = Json::object([("owners", Json::Array(vec![alone]))]);
   let text = format(&tree).map_err(|problem| problem.into_refusal())?;
   let lines: Vec<&str> = text.trim_matches('\n').split('\n').collect();
   let inside = lines.get(1..lines.len() - 1).unwrap_or_default();
   let unindented = inside
      .iter()
      .map(|line| line.get(INDENT.len()..).unwrap_or_default());
   Ok(unindented.collect::<Vec<_>>().join("\n"))
}

impl BattleProject {
   /// Every bag field of an item with its value, stated or not.
   pub fn item_fields(&self, name: &str) -> Outcome<Vec<(&'static str, Json)>> {
      let entry = self.entry(Kind::Items, name)?.clone();
      let pockets: Vec<Json> = self
         .pocket_names()
         .into_iter()
         .map(|name| Json::object([("name", name.into())]))
         .collect();

      if let Ok(fields) = item_fields(&entry, &pockets, name) {
         let value = |field: &str| match field {
            POCKET_KEY => fields.get("pocket_name").cloned().unwrap_or_default(),
            field => fields.get(field).cloned().unwrap_or_default(),
         };
         return Ok(SHOWN_FIELDS.map(|field| (field, value(field))).to_vec());
      }

      let is_key = entry.get(KEY_KEY) == Some(&Json::Bool(true));
      let value = |field: &str| match field {
         KEY_KEY => is_key.into(),
         EGGS_KEY => (entry.get(EGGS_KEY) == Some(&Json::Bool(true))).into(),
         field => entry
            .get(field)
            .cloned()
            .unwrap_or_else(|| default_of(field, is_key)),
      };
      Ok(SHOWN_FIELDS.map(|field| (field, value(field))).to_vec())
   }

   /// One bag field of an item.
   pub fn item_field(&self, name: &str, field: &str) -> Outcome<Json> {
      let fields = self.item_fields(name)?;
      Ok(fields
         .into_iter()
         .find(|(own, _)| *own == field)
         .map(|(_, value)| value)
         .unwrap_or_default())
   }

   fn checked_item_field(&self, field: &str, value: Json) -> Outcome<Json> {
      let is_among = |words: &[&str]| value.as_text().is_some_and(|word| words.contains(&word));

      match field {
         PRICE_KEY => match as_whole(&value) {
            Ok(price) => return Ok(price.into()),
            Err(_) => refuse!("price: a whole number 0-{MAX_PRICE} (got {})", repr(&value)),
         },
         POCKET_KEY if !value.is_null() => {
            let pockets = self.pocket_names();

            if !pockets.iter().any(|name| Some(name.as_str()) == value.as_text()) {
               refuse!("pocket: one of {} (got {})", listed(&pockets), repr(&value));
            }
         }
         USE_KEY if !is_among(&ITEM_USES) => {
            refuse!("use: one of {} (got {})", ITEM_USES.join(", "), repr(&value))
         }
         TARGET_KEY if !is_among(&ITEM_TARGETS) => {
            refuse!(
               "target: one of {} (got {})",
               ITEM_TARGETS.join(", "),
               repr(&value)
            )
         }
         field if FLAG_FIELDS.contains(&field) && value.as_bool().is_none() => {
            refuse!("{field}: true or false (got {})", repr(&value))
         }
         _ => {}
      }

      Ok(value)
   }

   /// Sets a bag field of an item; a use gets the handlers it needs, and what equals the default is left out.
   pub fn set_item_field(&self, name: &str, field: &str, value: Json) -> Outcome<()> {
      if !ITEM_FIELDS.contains(&field) {
         refuse!(
            "an item's bag field is one of {} (got {})",
            ITEM_FIELDS.join(", "),
            repr_text(field)
         );
      }

      self.entry(Kind::Items, name)?;
      let value = self.checked_item_field(field, value)?;
      self.guarded(|| {
         self.amend_entry(Kind::Items, name, |entry| entry.set(field, value.clone()))?;

         if field == USE_KEY {
            let present = self.use_logic(name)?;

            for hook in hooks_needed(value.as_text().unwrap_or_default()) {
               if present.iter().any(|(own, text)| *own == hook && text.is_none()) {
                  self.add_handler(name, hook, &format!("Item {field}"))?;
               }
            }
         }

         self.amend_entry(Kind::Items, name, |entry| {
            let is_key = entry.get(KEY_KEY) == Some(&Json::Bool(true));

            for field in ITEM_FIELDS {
               if entry.get(field) == Some(&default_of(field, is_key)) {
                  entry.remove(field);
               }
            }
         })
      })
   }

   /// The handlers of an item's use, by hook, as text.
   pub fn use_logic(&self, name: &str) -> Outcome<Vec<(&'static str, Option<String>)>> {
      let mut found = USE_HOOKS.map(|hook| (hook, None)).to_vec();
      let Ok(owner) = self.owner_tree(&owner_reference(ITEM_OWNER, name)) else {
         return Ok(found);
      };

      for handler in owner.entries("handlers") {
         if let Some((_, text)) = found
            .iter_mut()
            .find(|(hook, _)| handler.text("on") == Some(hook))
         {
            *text = Some(handler_text(&owner, handler)?);
         }
      }

      Ok(found)
   }

   /// Adds a handler to an item's use, which grows to have it.
   pub fn add_use_handler(&self, name: &str, hook: &str, label: &str) -> Outcome<()> {
      if !USE_HOOKS.contains(&hook) {
         refuse!(
            "a use hook is one of {} (got {})",
            USE_HOOKS.join(", "),
            repr_text(hook)
         );
      }

      if self
         .use_logic(name)?
         .iter()
         .any(|(own, text)| *own == hook && text.is_some())
      {
         refuse!("item {} has `on {hook}` already", repr_text(name));
      }

      let usage = self.item_field(name, USE_KEY)?;
      let needed = hooks_needed(usage.as_text().unwrap_or_default());

      if !needed.contains(&hook) {
         let has_all = |usage: &&str| {
            let hooks = hooks_needed(usage);
            hooks.contains(&hook) && hooks.len() == needed.len() + 1
         };
         let grown = ITEM_USES.into_iter().find(has_all).unwrap_or(NOTHING);
         self.amend_entry(Kind::Items, name, |entry| entry.set(USE_KEY, grown))?;
      }

      self.add_handler(name, hook, label)
   }

   fn add_handler(&self, name: &str, hook: &str, label: &str) -> Outcome<()> {
      if !self.has_logic(ITEM_OWNER, name)? {
         self.add_owner(ITEM_OWNER, name, None, label)?;
      }

      let reference = owner_reference(ITEM_OWNER, name);
      let mut owner = self.owner_tree(&reference)?;
      let body = Json::Array(vec![parse_statement(NEW_USE_BODY)?]);
      owner
         .list_or_new("handlers")
         .push(Json::object([("on", hook.into()), ("body", body)]));
      self.set_owner_tree(&reference, &owner, label)
   }
}

/// The bag fields in the order they are shown.
const SHOWN_FIELDS: [&str; 8] = [
   POCKET_KEY,
   PRICE_KEY,
   USE_KEY,
   TARGET_KEY,
   KEY_KEY,
   CONSUMED_KEY,
   HOLDABLE_KEY,
   EGGS_KEY,
];
