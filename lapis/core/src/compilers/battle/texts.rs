//! A battle's messages and terms.

use super::common::{Texts, codes, is_lower_name, joined, part};
use crate::compilers::text_encoder::TERM_FORMS;
use indexmap::IndexMap;

use crate::error::Outcome;
use crate::json::{Json, JsonObject, repr_text};
use crate::refuse;

/// Engine message keys at their message ids (the ones the engine says itself, and optional ones that keep their ids).
pub const MESSAGES: [&str; 48] = [
   "appeared",
   "party_challenge",
   "send_out",
   "party_sends",
   "come_back",
   "used_move",
   "missed",
   "no_effect",
   "super_effective",
   "not_very_effective",
   "critical",
   "hit_count",
   "fainted",
   "stat_up",
   "stat_up2",
   "stat_down",
   "stat_down2",
   "stat_max",
   "stat_min",
   "confused",
   "confusion_hit",
   "confusion_end",
   "became_confused",
   "already_confused",
   "flinched",
   "protected",
   "protect_start",
   "recoil",
   "drained",
   "healed",
   "hp_full",
   "failed",
   "no_target",
   "passive",
   "item_used",
   "absorbed",
   "exp_gained",
   "level_up",
   "learned",
   "not_learned",
   "got_away",
   "cant_escape",
   "escape_blocked",
   "party_defeated",
   "reward",
   "out_of_creatures",
   "no_usable_move",
   "blocked",
];

/// Engine messages the engine never says itself (only effect logic's `say`, the chart's and tiers' messages and
/// condition texts name them, so they are a game's choice): a manifest may leave them out, and then cannot name
/// them. A battle may also declare messages of its own ([`game_messages`]).
pub const OPTIONAL_MESSAGES: [&str; 15] = [
   "super_effective",
   "not_very_effective",
   "hit_count",
   "confused",
   "confusion_hit",
   "confusion_end",
   "became_confused",
   "already_confused",
   "flinched",
   "protected",
   "protect_start",
   "recoil",
   "drained",
   "healed",
   "hp_full",
];

/// The effect catalog's name of an optional message the manifest leaves out (not an identifier: `say` cannot name
/// it; the list keeps every message at its id).
pub const ABSENT_MESSAGE: &str = "";

/// Most messages: their ids are one byte, whose highest number means none.
pub const MAX_MESSAGES: usize = 0xff;

/// Message keys that are gone, with what replaced them (refused with this migration message).
pub const RETIRED_MESSAGES: [(&str, &str); 1] = [(
   "no_pp",
   "the message no_pp is no_usable_move now (a move is usable when its cost can be paid; tools/battle_resources.py migrates a battle)",
)];

/// Concepts of the terms section and their neutral defaults (the one form; the many form follows [`plural_of`]).
pub const TERMS: [(&str, &str); 21] = [
   ("party", "Party"),
   ("presenter", "Presenter"),
   ("creature", "Creature"),
   ("species", "Species"),
   ("move", "Move"),
   ("type", "Type"),
   ("category", "Category"),
   ("trait", "Trait"),
   ("passive", "Passive"),
   ("item", "Held item"),
   ("status", "Status"),
   ("weather", "Weather"),
   ("format", "Format"),
   ("stat", "Stat"),
   ("level", "Level"),
   ("exp", "EXP"),
   ("reward", "Reward"),
   ("growth", "Growth"),
   ("genes", "Genes"),
   ("training", "Training"),
   ("awaken", "Awakening"),
];

/// Key of the terms section naming its plural rule (not a concept).
pub const PLURAL_KEY: &str = "plural";

/// Plural rules a terms section may name ([`PLURAL_KEY`]): "english" (the default; [`plural_of`]) derives a many form a
/// concept does not give; "same" takes the one form (languages and games without plural forms).
pub const PLURAL_RULES: [&str; 2] = ["english", "same"];

/// Last words whose English plural is not regular (lower case; the many form keeps the word's capitals).
pub const IRREGULAR_PLURALS: [(&str, &str); 19] = [
   ("species", "species"),
   ("series", "series"),
   ("genes", "genes"),
   ("training", "training"),
   ("weather", "weather"),
   ("money", "money"),
   ("data", "data"),
   ("info", "info"),
   ("fish", "fish"),
   ("sheep", "sheep"),
   ("deer", "deer"),
   ("child", "children"),
   ("person", "people"),
   ("man", "men"),
   ("woman", "women"),
   ("mouse", "mice"),
   ("goose", "geese"),
   ("foot", "feet"),
   ("tooth", "teeth"),
];

/// Endings that take "es" in English (box -> boxes, status -> statuses).
pub const ES_ENDINGS: [&str; 5] = ["s", "x", "z", "ch", "sh"];

/// English vowels (a "y" after one takes a plain "s": day -> days).
pub const VOWELS: &str = "aeiou";

/// Shortest all-capitals word read as an abbreviation that keeps its form (EXP, HP).
pub const ABBREVIATION_CHARS: usize = 2;

/// Concepts whose default many form is their one form ([`plural_of`] decides).
pub const INVARIANT_TERMS: [&str; 5] = ["exp", "genes", "species", "training", "weather"];

/// Suffix of a regular many form ([`plural_of`] applies the English endings).
pub const PLURAL_SUFFIX: &str = "s";

/// Longest term.
pub const MAX_TERM_CHARS: usize = 24;

/// Placeholders every message may use; [`MESSAGE_ARGS`] adds the one value a message carries.
pub const MESSAGE_BASE_ARGS: [&str; 2] = ["target", "user"];

/// The extra placeholder of each message (the value the engine passes with it).
pub const MESSAGE_ARGS: [(&str, &[&str]); 18] = [
   ("party_challenge", &["party"]),
   ("party_sends", &["party"]),
   ("party_defeated", &["party"]),
   ("used_move", &["move"]),
   ("learned", &["move"]),
   ("not_learned", &["move"]),
   ("hit_count", &["value"]),
   ("exp_gained", &["value"]),
   ("level_up", &["value"]),
   ("reward", &["value"]),
   ("stat_up", &["stat"]),
   ("stat_up2", &["stat"]),
   ("stat_down", &["stat"]),
   ("stat_down2", &["stat"]),
   ("stat_max", &["stat"]),
   ("stat_min", &["stat"]),
   ("passive", &["passive"]),
   ("item_used", &["item"]),
];

/// The names of a battle's messages by id; nothing for an optional one it leaves out.
pub type MessageNames = Vec<Option<String>>;

/// The placeholders some messages can use besides the engine's, by message.
pub type MessageArguments = IndexMap<String, Vec<&'static str>>;

/// A word's many form by a plural rule.
pub fn plural_of(word: &str, rule: &str) -> String {
   if rule != PLURAL_RULES[0] || word.is_empty() {
      return word.to_string();
   }

   let (head, last) = word.split_at(word.rfind(' ').map_or(0, |at| at + 1));
   let is_upper = last.chars().any(char::is_uppercase) && !last.chars().any(char::is_lowercase);

   if last.chars().count() >= ABBREVIATION_CHARS && is_upper {
      return word.to_string();
   }

   let lower = last.to_lowercase();

   if let Some((_, many)) = IRREGULAR_PLURALS.iter().find(|(one, _)| *one == lower) {
      let mut letters = many.chars();
      let begins_upper = last.starts_with(char::is_uppercase);
      return match letters.next().filter(|_| begins_upper) {
         Some(first) => format!("{head}{}{}", first.to_uppercase(), letters.as_str()),
         None => format!("{head}{many}"),
      };
   }

   if let Some(before) = lower.strip_suffix('y').and_then(|rest| rest.chars().last())
      && !VOWELS.contains(before)
   {
      let stem = last.strip_suffix(['y', 'Y']).unwrap_or(last);
      return format!("{head}{stem}ies");
   }

   let ending = if ES_ENDINGS.iter().any(|ending| lower.ends_with(ending)) {
      "es"
   } else {
      PLURAL_SUFFIX
   };
   format!("{head}{last}{ending}")
}

/// Every concept's words: `{"one": word, "many": words}`.
pub fn compile_terms(source: &Json, at: &str) -> Outcome<Json> {
   let Some(given) = source.as_object() else {
      refuse!("{at}: must map concepts to words");
   };
   let is_concept = |key: &str| TERMS.iter().any(|(concept, _)| *concept == key);
   let mut unknown: Vec<&str> = given
      .keys()
      .map(String::as_str)
      .filter(|key| !is_concept(key) && *key != PLURAL_KEY)
      .collect();
   unknown.sort_unstable();

   if !unknown.is_empty() {
      refuse!(
         "{at}: unknown concept(s) {} (concepts: {})",
         unknown.join(", "),
         TERMS.map(|(concept, _)| concept).join(", ")
      );
   }

   let rule = source
      .get(PLURAL_KEY)
      .map_or(Some(PLURAL_RULES[0]), Json::as_text);
   let Some(rule) = rule.filter(|rule| PLURAL_RULES.contains(rule)) else {
      refuse!("{at}.{PLURAL_KEY}: one of {}", PLURAL_RULES.join(", "));
   };
   let mut terms = JsonObject::new();

   for (concept, missing) in TERMS {
      let place = format!("{at}.{concept}");
      let rule = if given.contains_key(concept) {
         rule
      } else {
         PLURAL_RULES[0]
      };
      let value = given.get(concept).cloned().unwrap_or(missing.into());
      terms.insert(concept.to_string(), term_forms(value, rule, &place)?);
   }

   Ok(Json::Object(terms))
}

fn term_forms(value: Json, rule: &str, at: &str) -> Outcome<Json> {
   let value = match value {
      Json::Text(word) => Json::object([(TERM_FORMS[0], word.into())]),
      other => other,
   };
   let is_known = value.as_object().is_some_and(|forms| {
      forms.contains_key(TERM_FORMS[0]) && forms.keys().all(|form| TERM_FORMS.contains(&form.as_str()))
   });

   if !is_known {
      refuse!("{at}: a word, or {{\"one\": word, \"many\": words}}");
   }

   let one = part(&value, TERM_FORMS[0]).clone();
   let many = match (value.get(TERM_FORMS[1]), one.as_text()) {
      (Some(many), _) => many.clone(),
      (None, Some(word)) => plural_of(word, rule).into(),
      (None, None) => one.clone(),
   };

   for (form, word) in TERM_FORMS.into_iter().zip([&one, &many]) {
      let is_fine = word
         .as_text()
         .is_some_and(|word| (1..=MAX_TERM_CHARS).contains(&word.chars().count()));

      if !is_fine {
         refuse!("{at}.{form}: 1-{MAX_TERM_CHARS} characters");
      }
   }

   Ok(Json::object([(TERM_FORMS[0], one), (TERM_FORMS[1], many)]))
}

/// The messages a battle declares itself.
pub fn game_messages(messages: &Json) -> Vec<&str> {
   let given = messages.as_object().into_iter().flatten();
   given
      .map(|(name, _)| name.as_str())
      .filter(|name| !MESSAGES.contains(name) && RETIRED_MESSAGES.iter().all(|(key, _)| key != name))
      .collect()
}

/// The names of a battle's messages by id: the engine's, then its own.
pub fn declared_messages(messages: &Json) -> MessageNames {
   let engine = MESSAGES.into_iter().map(|name| {
      let is_given = !OPTIONAL_MESSAGES.contains(&name) || messages.has(name);
      is_given.then(|| name.to_string())
   });
   let own = game_messages(messages)
      .into_iter()
      .map(|name| Some(name.to_string()));
   engine.chain(own).collect()
}

/// The names a battle's messages have, with commas between them.
pub fn message_list(names: &MessageNames) -> String {
   joined(names.iter().flatten(), "")
}

/// The id of a message by name.
pub fn message_position(names: &MessageNames, name: Option<&Json>) -> Option<i64> {
   let name = name?.as_text()?;
   names
      .iter()
      .position(|own| own.as_deref() == Some(name))
      .map(|id| id as i64)
}

/// The codes of every message, by id; `null` for one the battle leaves out.
pub fn compile_messages(messages: &Json, at: &str, texts: &Texts, more: &MessageArguments) -> Outcome<Json> {
   if messages.as_object().is_none() {
      refuse!("{at}: messages must be an object");
   }

   if let Some((_, why)) = RETIRED_MESSAGES.iter().find(|(key, _)| messages.has(key)) {
      refuse!("{at}: {why}");
   }

   let own = game_messages(messages);
   let bad = own
      .iter()
      .filter(|name| !is_lower_name(name))
      .map(|name| repr_text(name));
   let bad = joined(bad, "");

   if !bad.is_empty() {
      refuse!(
         "{at}: message key(s) {bad}: a message the battle declares itself needs a lower-case identifier for its key"
      );
   }

   let missing: Vec<&str> = MESSAGES
      .into_iter()
      .filter(|name| !OPTIONAL_MESSAGES.contains(name) && !messages.has(name))
      .collect();

   if !missing.is_empty() {
      refuse!("{at}: missing message(s) {}", missing.join(", "));
   }

   if MESSAGES.len() + own.len() > MAX_MESSAGES {
      refuse!(
         "{at}: at most {} messages besides the engine's {} (ids up to {}; {} given)",
         MAX_MESSAGES - MESSAGES.len(),
         MESSAGES.len(),
         MAX_MESSAGES - 1,
         own.len()
      );
   }

   let mut compiled = Vec::new();

   for name in MESSAGES.into_iter().chain(own) {
      let Some(text) = messages.get(name) else {
         compiled.push(Json::Null);
         continue;
      };
      let placeholders: Vec<&str> = MESSAGE_BASE_ARGS
         .into_iter()
         .chain(
            MESSAGE_ARGS
               .iter()
               .filter(|(key, _)| *key == name)
               .flat_map(|(_, own)| own.iter().copied()),
         )
         .chain(more.get(name).into_iter().flatten().copied())
         .collect();
      compiled.push(codes(&texts.encode_with_terms(
         text,
         &format!("messages.{name}"),
         &placeholders,
      )?));
   }

   Ok(Json::Array(compiled))
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn derives_plurals() {
      for (one, many) in [
         ("Box", "Boxes"),
         ("Held item", "Held items"),
         ("Ability", "Abilities"),
         ("Day", "Days"),
         ("Wild Child", "Wild Children"),
         ("EXP", "EXP"),
         ("Species", "Species"),
      ] {
         assert_eq!(plural_of(one, "english"), many);
      }

      assert_eq!(plural_of("Box", "same"), "Box");
   }
}
