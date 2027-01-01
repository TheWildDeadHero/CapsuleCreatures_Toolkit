//! The battle's messages: the ones the engine says, and the battle's own, which its logic and its structure name.

use super::blank::new_battle;
use super::chart::CHART_KEY;
use super::project::BattleProject;
use super::structure::species_fields::per_owner;
use crate::compilers::battle::combine::{COMBINE_KEY, is_item_slot};
use crate::compilers::battle::common::{Texts, default_page, is_lower_name};
use crate::compilers::battle::field::STEP_EFFECTS_KEY;
use crate::compilers::battle::recruit::RECRUIT_KEY;
use crate::compilers::battle::texts::{
   MAX_MESSAGES, MESSAGE_ARGS, MESSAGE_BASE_ARGS, MESSAGES, OPTIONAL_MESSAGES, RETIRED_MESSAGES,
   compile_terms, declared_messages, game_messages,
};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::refuse;
use crate::texts::code_pages::page_for;

/// The key of the messages, and of the list effect logic names them from.
pub const MESSAGES_KEY: &str = "messages";

/// The key an entry of the structure names one message with.
const MESSAGE_KEY: &str = "message";

/// The words that follow a message's key in a message about a combination with items.
const ITEM_ARGUMENT: &str = "item";

/// The key of the messages a failed recruit breaks free with.
const BREAK_FREE_KEY: &str = "break_free";

/// The lists of conditions, with the word for one of their entries.
const CONDITION_LISTS: [(&str, &str); 5] = [
   ("status", "statuses"),
   ("weather", "weathers"),
   ("volatile", "volatiles"),
   ("side_condition", "side_conditions"),
   ("field_condition", "field_conditions"),
];

/// Who says a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageKind {
   /// The engine, in every battle.
   Required,
   /// The engine, where the data names it.
   Optional,
   /// The battle's own logic and structure.
   Game,
}

impl MessageKind {
   /// The kind of a message.
   pub fn of(key: &str) -> Self {
      match key {
         key if !MESSAGES.contains(&key) => Self::Game,
         key if OPTIONAL_MESSAGES.contains(&key) => Self::Optional,
         _ => Self::Required,
      }
   }

   /// Its word.
   pub fn word(self) -> &'static str {
      match self {
         Self::Required => "required",
         Self::Optional => "optional",
         Self::Game => "game",
      }
   }
}

/// A message of a battle.
#[derive(Clone, Debug, PartialEq)]
pub struct MessageRow {
   /// Its key.
   pub key: String,
   /// Who says it.
   pub kind: MessageKind,
   /// Its number; nothing for an optional one that is left out.
   pub id: Option<usize>,
   /// Its text, if the battle has one.
   pub text: Option<Json>,
   /// The placeholders it takes.
   pub arguments: Vec<String>,
}

/// The messages a battle can have of its own.
pub fn most_game_messages() -> usize {
   MAX_MESSAGES - MESSAGES.len()
}

/// Looks for a message by name, and renames it.
struct Follower<'a> {
   key: &'a str,
   new: Option<&'a str>,
   found: Vec<String>,
   is_changed: bool,
}

impl Follower<'_> {
   fn value(&mut self, value: &mut Json, place: impl FnOnce() -> String) {
      if value.as_text() != Some(self.key) {
         return;
      }

      self.found.push(place());

      if let Some(new) = self.new {
         *value = new.into();
         self.is_changed = true;
      }
   }

   /// The values of a record that names a message by moment.
   fn moments(&mut self, record: &mut Json, place: &str) {
      let moments = record.get_mut(MESSAGES_KEY).and_then(Json::as_object_mut);

      for (moment, value) in moments.into_iter().flatten() {
         self.value(value, || format!("{place}: {MESSAGES_KEY}.{moment}"));
      }
   }

   fn chart(&mut self, chart: &mut Json) {
      self.moments(chart, "chart");

      for tier in chart.list_mut("tiers").into_iter().flatten() {
         let name = repr(tier.get("name").unwrap_or(&Json::Null));

         if let Some(value) = tier.get_mut(MESSAGE_KEY) {
            self.value(value, || format!("chart: tier {name}"));
         }
      }
   }

   fn conditions(&mut self, kind: &str, conditions: &mut Json) {
      for condition in conditions.as_array_mut().into_iter().flatten() {
         let name = repr(condition.get("name").unwrap_or(&Json::Null));
         let texts = condition.get_mut("texts").and_then(Json::as_object_mut);

         for (slot, text) in texts.into_iter().flatten() {
            if let Some(value) = text.get_mut(MESSAGE_KEY) {
               self.value(value, || format!("{kind} {name}: text {slot}"));
            }
         }
      }
   }

   fn recruit(&mut self, recruit: &mut Json) {
      self.moments(recruit, RECRUIT_KEY);

      match recruit.get_mut(BREAK_FREE_KEY) {
         Some(Json::Array(several)) => {
            for (index, value) in several.iter_mut().enumerate() {
               self.value(value, || format!("{RECRUIT_KEY}: {BREAK_FREE_KEY}[{index}]"));
            }
         }
         Some(one) => self.value(one, || format!("{RECRUIT_KEY}: {BREAK_FREE_KEY}")),
         None => {}
      }
   }

   fn named_entries(&mut self, list: &str, entries: &mut Json) {
      for entry in entries.as_array_mut().into_iter().flatten() {
         if let Some(name) = entry.text("name").map(str::to_string) {
            self.moments(entry, &format!("{list} {name}"));
         }
      }
   }
}

impl BattleProject {
   /// The messages as the battle writes them.
   fn given_messages(&self) -> Json {
      self
         .value(MESSAGES_KEY)
         .filter(|messages| messages.as_object().is_some())
         .map(|messages| messages.clone())
         .unwrap_or_else(|| Json::object([]))
   }

   /// Whether the battle writes a message.
   pub fn has_message(&self, key: &str) -> bool {
      self.given_messages().has(key)
   }

   /// The text of a message, if the battle writes it.
   pub fn message(&self, key: &str) -> Option<Json> {
      self.given_messages().get(key).cloned()
   }

   /// The names of every message the battle writes, in its order.
   pub fn given_message_names(&self) -> Vec<String> {
      let given = self.given_messages();
      let given = given.as_object().into_iter().flatten();
      given.map(|(name, _)| name.clone()).collect()
   }

   /// Every message the battle's data can name: those it writes and those the engine always needs.
   pub fn message_keys(&self) -> Vec<String> {
      let names = declared_messages(&self.given_messages());
      names.into_iter().flatten().collect()
   }

   /// The messages of the battle's own.
   pub fn game_messages(&self) -> Vec<String> {
      let given = self.given_messages();
      game_messages(&given).into_iter().map(str::to_string).collect()
   }

   /// The placeholders a message takes.
   fn message_arguments(&self, key: &str) -> Vec<String> {
      let own = MESSAGE_ARGS.iter().filter(|(name, _)| *name == key);
      let mut arguments: Vec<&str> = MESSAGE_BASE_ARGS
         .into_iter()
         .chain(own.flat_map(|(_, own)| own.iter().copied()))
         .collect();
      let names_it = |method: &Json| {
         let takes_item = method
            .get("inputs")
            .is_some_and(|inputs| inputs.entries("slots").iter().any(is_item_slot));
         let messages = method.get(MESSAGES_KEY).and_then(Json::as_object);
         let mut messages = messages.into_iter().flatten();
         method.text("name").is_some() && takes_item && messages.any(|(_, own)| own.as_text() == Some(key))
      };

      if self.list(COMBINE_KEY).iter().any(names_it) && !arguments.contains(&ITEM_ARGUMENT) {
         arguments.push(ITEM_ARGUMENT);
      }

      arguments.sort_unstable();
      arguments.into_iter().map(str::to_string).collect()
   }

   /// Every message in the order of the numbers: the engine's, then the battle's own.
   pub fn messages(&self) -> Vec<MessageRow> {
      let given = self.given_messages();
      let ids = declared_messages(&given);
      let keys = MESSAGES.into_iter().chain(game_messages(&given));
      let row = |(at, key): (usize, &str)| MessageRow {
         key: key.to_string(),
         kind: MessageKind::of(key),
         id: ids[at].is_some().then_some(at),
         text: given.get(key).cloned(),
         arguments: self.message_arguments(key),
      };
      keys.enumerate().map(row).collect()
   }

   /// The optional messages of the engine the battle leaves out.
   pub fn absent_messages(&self) -> Vec<&'static str> {
      let given = self.given_messages();
      OPTIONAL_MESSAGES
         .into_iter()
         .filter(|key| !given.has(key))
         .collect()
   }

   /// What the engine's texts are written with: the game's code page and the battle's words.
   pub(in crate::battle) fn engine_texts(&self) -> Outcome<Texts> {
      let page = page_for(self.battle().path()).or_else(|_| default_page())?;
      let given = self
         .value("terms")
         .map_or_else(|| Json::object([]), |terms| terms.clone());
      let terms = compile_terms(&given, "terms").or_else(|_| compile_terms(&Json::object([]), "terms"))?;
      Ok(Texts {
         page,
         terms: Some(terms),
         field: None,
      })
   }

   /// What the engine says about a message's text; nothing when it is fine.
   pub fn message_problem(&self, key: &str, text: &Json) -> Option<String> {
      if text.as_text().is_none() {
         return Some("a message is a text".to_string());
      }

      let encode = || {
         let texts = self.engine_texts()?;
         let arguments = self.message_arguments(key);
         let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
         texts.encode_with_terms(text, &format!("{MESSAGES_KEY}.{key}"), &arguments)
      };
      encode().err().map(|problem| problem.message().to_string())
   }

   /// Checks a key for a message of the battle's own; its present key is free to keep.
   fn check_message_key(&self, key: &str, current: Option<&str>) -> Outcome<()> {
      if !is_lower_name(key) {
         refuse!(
            "a message of the battle's own needs a lower-case identifier for its key, got {}",
            repr_text(key)
         );
      }

      if let Some((_, why)) = RETIRED_MESSAGES.iter().find(|(retired, _)| *retired == key) {
         refuse!("{why}");
      }

      if MESSAGES.contains(&key) {
         refuse!(
            "{} is an engine message (add an optional one with its own key)",
            repr_text(key)
         );
      }

      if Some(key) != current && self.has_message(key) {
         refuse!("there is already a message {}", repr_text(key));
      }

      Ok(())
   }

   /// The places of the structure that name a message. With a new key, they get it.
   fn follow_message(&self, key: &str, new: Option<&str>) -> Vec<String> {
      let mut follower = Follower {
         key,
         new,
         found: Vec::new(),
         is_changed: false,
      };
      let conditions = CONDITION_LISTS.map(|(_, list)| list);
      let sections =
         [CHART_KEY]
            .into_iter()
            .chain(conditions)
            .chain([RECRUIT_KEY, STEP_EFFECTS_KEY, COMBINE_KEY]);

      for section in sections {
         let Some(mut value) = self.value(section).map(|value| value.clone()) else {
            continue;
         };
         follower.is_changed = false;

         match section {
            CHART_KEY => follower.chart(&mut value),
            RECRUIT_KEY => follower.recruit(&mut value),
            STEP_EFFECTS_KEY | COMBINE_KEY => follower.named_entries(section, &mut value),
            _ => {
               let kind = CONDITION_LISTS.iter().find(|(_, list)| *list == section);
               follower.conditions(kind.map_or(section, |(kind, _)| kind), &mut value);
            }
         }

         if follower.is_changed {
            self.amend(section, |data| data.set(section, value));
         }
      }

      follower.found
   }

   /// What names a message, in effect logic and in the structure.
   pub fn message_users(&self, key: &str) -> Outcome<Vec<String>> {
      let mut users = per_owner(&self.logic_references(&[MESSAGES_KEY], key, None, "")?);
      users.extend(self.follow_message(key, None));
      Ok(users)
   }

   fn write_message(&self, key: &str, text: Json) -> Outcome<()> {
      if let Some(problem) = self.message_problem(key, &text) {
         refuse!("{problem}");
      }

      self.amend_messages(|messages| messages.set(key, text))
   }

   fn amend_messages(&self, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      self.amend(MESSAGES_KEY, |data| {
         if data
            .get(MESSAGES_KEY)
            .is_some_and(|messages| messages.as_object().is_none())
         {
            return Err(StudioError::new(
               "the battle's messages must be an object {key: text}",
            ));
         }

         change(data.object_or_new(MESSAGES_KEY));
         Ok(())
      })
   }

   /// Sets a message's text, inside a step of the battle.
   pub fn set_message(&self, key: &str, text: &str) -> Outcome<()> {
      if !MESSAGES.contains(&key) && !self.has_message(key) {
         refuse!(
            "no message {} (add a message of the battle's own first)",
            repr_text(key)
         );
      }

      self.write_message(key, text.into())
   }

   /// Adds an optional message of the engine or one of the battle's own; without a text it gets the template's. Gives
   /// its key.
   pub fn add_message(&self, key: &str, text: Option<&str>) -> Outcome<String> {
      let key = key.trim();

      if MESSAGES.contains(&key) {
         if MessageKind::of(key) == MessageKind::Required || self.has_message(key) {
            refuse!("the data already has the message {}", repr_text(key));
         }
      } else {
         self.check_message_key(key, None)?;

         if self.game_messages().len() >= most_game_messages() {
            refuse!(
               "a battle declares at most {} messages of its own (message ids up to {})",
               most_game_messages(),
               MAX_MESSAGES - 1
            );
         }
      }

      let template = || {
         let battle = new_battle();
         let text = battle.get(MESSAGES_KEY).and_then(|messages| messages.text(key));
         text.unwrap_or_default().to_string()
      };
      self.write_message(key, text.map_or_else(template, str::to_string).into())?;
      Ok(key.to_string())
   }

   /// Removes a message nothing names.
   pub fn remove_message(&self, key: &str) -> Outcome<()> {
      if !self.has_message(key) {
         refuse!("no message {}", repr_text(key));
      }

      if MessageKind::of(key) == MessageKind::Required {
         refuse!(
            "{} is a message the engine always says (it cannot be removed)",
            repr_text(key)
         );
      }

      let users = self.message_users(key)?;

      if !users.is_empty() {
         refuse!(
            "the message {} is still used by: {}",
            repr_text(key),
            users.join(", ")
         );
      }

      self.amend_messages(|messages| {
         messages.remove(key);
      })
   }

   /// Gives a message of the battle's own another key; what names it follows. Gives the places that did.
   pub fn rename_message(&self, old: &str, new: &str) -> Outcome<Vec<String>> {
      let new = new.trim();

      if !self.has_message(old) || MessageKind::of(old) != MessageKind::Game {
         refuse!(
            "{} is not a message of the battle's own (engine messages keep their keys)",
            repr_text(old)
         );
      }

      if new == old {
         return Ok(Vec::new());
      }

      self.check_message_key(new, Some(old))?;
      let mut followed = self.logic_references(&[MESSAGES_KEY], old, Some(new), "Rename message")?;
      followed.extend(self.follow_message(old, Some(new)));
      self.amend_messages(|messages| {
         if let Json::Object(own) = messages {
            let renamed = |(key, text)| (if key == old { new.to_string() } else { key }, text);
            *own = std::mem::take(own).into_iter().map(renamed).collect();
         }
      })?;
      Ok(followed)
   }
}
