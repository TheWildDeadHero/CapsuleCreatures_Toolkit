//! The AI profiles of a battle: how its parties score moves, switch out and use items. Editing functions run inside a
//! step of the battle and are refused when they stop data that compiled from compiling.

use super::project::BattleProject;
use crate::compilers::battle::ai::{
   FLAG_RULES, ITEM_ARGUMENTS, ITEM_KEY, MAX_AI_PROFILES, MAX_AI_RULES, RULE_ARGUMENTS, RuleArgument,
   SWITCH_ARGUMENTS, compile_ai_profiles, default_profiles, flag_rules, party_profile,
};
use crate::compilers::manifests::strip;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonObject, plain, repr, repr_text};
use crate::refuse;

/// The content's list of profiles.
pub const PROFILES_KEY: &str = "ai_profiles";

/// The key of a party's profile.
const PARTY_KEY: &str = "ai";

const PARTIES_KEY: &str = "parties";
const ITEMS_KEY: &str = "items";
const NAME_KEY: &str = "name";
const DEFAULT_KEY: &str = "default";
const RULE_KEY: &str = "rule";

/// How the compiler's messages start.
const WHERE: &str = "battle";

/// Uses of an item that let the AI use it.
const BATTLE_USES: [&str; 2] = ["battle", "both"];

/// The name of the profile for parties without flags, in data that is migrated.
const BASIC_NAME: &str = "basic";

/// Joins the flags of a party into a profile's name.
const NAME_JOIN: &str = "_";

/// A profile's lists of rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleList {
   /// Scores every usable move and target.
   Scoring,
   /// Decides to switch out after scoring.
   Switching,
   /// Decides to use an item, after switching.
   Items,
}

/// A rule of a profile, with the engine's defaults filled in.
#[derive(Clone, Debug, PartialEq)]
pub struct RuleRow {
   /// Its kind.
   pub rule: String,
   /// Its numbers: the name, the value (nothing without a default) and whether the rule states it.
   pub numbers: Vec<(&'static str, Option<Json>, bool)>,
   /// The item an item rule names.
   pub item: Option<String>,
}

/// A profile, with what uses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileRow {
   /// Its name.
   pub name: String,
   /// Whether parties that name none use it.
   pub is_default: bool,
   /// How many rules each of [`RuleList::ALL`] has.
   pub counts: [usize; 3],
   /// The parties that use it, as "party NAME".
   pub parties: Vec<String>,
}

impl RuleList {
   /// The lists, as they are shown.
   pub const ALL: [Self; 3] = [Self::Scoring, Self::Switching, Self::Items];

   /// Its key in a profile.
   pub fn key(self) -> &'static str {
      match self {
         Self::Scoring => "rules",
         Self::Switching => "switching",
         Self::Items => "items",
      }
   }

   /// What it is called.
   pub fn word(self) -> &'static str {
      match self {
         Self::Scoring => "scoring",
         Self::Switching => "switching",
         Self::Items => "item-use",
      }
   }

   /// The kinds of its rules, with their numbers.
   pub fn kinds(self) -> &'static [(&'static str, &'static [RuleArgument])] {
      match self {
         Self::Scoring => &RULE_ARGUMENTS,
         Self::Switching => &SWITCH_ARGUMENTS,
         Self::Items => &ITEM_ARGUMENTS,
      }
   }

   /// The names of its rules.
   pub fn rule_names(self) -> Vec<&'static str> {
      self.kinds().iter().map(|(name, _)| *name).collect()
   }

   /// The numbers a rule takes.
   pub fn arguments(self, rule: &str) -> Outcome<&'static [RuleArgument]> {
      self.arguments_of(&rule.into())
   }

   fn arguments_of(self, rule: &Json) -> Outcome<&'static [RuleArgument]> {
      let own = self
         .kinds()
         .iter()
         .find(|(name, _)| rule.as_text() == Some(*name));

      match own {
         Some((_, arguments)) => Ok(arguments),
         None => refuse!(
            "no {} rule {} (rules: {})",
            self.word(),
            repr(rule),
            self.rule_names().join(", ")
         ),
      }
   }

   /// The rules of a profile's list.
   fn of(self, profile: &Json) -> &[Json] {
      profile.entries(self.key())
   }
}

/// The names of a rule's numbers.
fn argument_names(arguments: &[RuleArgument]) -> String {
   let names: Vec<&str> = arguments.iter().map(|argument| argument.key).collect();

   if names.is_empty() {
      "no numbers".to_string()
   } else {
      names.join(", ")
   }
}

/// A number of a rule that the engine takes.
fn checked_number(list: RuleList, rule: &Json, key: &str, value: i64) -> Outcome<()> {
   let arguments = list.arguments_of(rule)?;
   let rule = plain(rule);
   let Some(own) = arguments.iter().find(|argument| argument.key == key) else {
      refuse!(
         "a {rule} rule takes {} (not {})",
         argument_names(arguments),
         repr_text(key)
      );
   };
   let (lowest, highest) = own.range;

   if !(lowest..=highest).contains(&value) {
      refuse!("{rule}.{key}: {lowest} to {highest} (got {value})");
   }

   Ok(())
}

/// The names joined, or "none".
fn joined(names: &[String]) -> String {
   if names.is_empty() {
      "none".to_string()
   } else {
      names.join(", ")
   }
}

/// The name of a party; "None" without one.
fn party_name(party: &Json) -> String {
   party.get(NAME_KEY).map_or("None".to_string(), plain)
}

/// The profile a battle without any gets.
fn implicit_profile() -> Json {
   default_profiles()
      .as_array()
      .and_then(|profiles| profiles.first())
      .cloned()
      .unwrap_or_default()
}

/// Where something goes in a list: at a place, or at its end.
fn place_in(length: usize, at: Option<i64>) -> usize {
   at.map_or(length, |at| usize::try_from(at).unwrap_or_default().min(length))
}

/// The content's profiles, to change; the engine's own are written first when it has none.
fn own_profiles(content: &mut Json) -> &mut Vec<Json> {
   if content.list(PROFILES_KEY).is_none() {
      content.set(PROFILES_KEY, default_profiles());
   }

   content.list_or_new(PROFILES_KEY)
}

/// Adds empty lists where the content has none.
fn add_lists(content: &mut Json, keys: [&str; 2]) {
   for key in keys {
      if !content.has(key) {
         content.set(key, Json::Array(Vec::new()));
      }
   }
}

/// The content with profiles instead of the parties' old flags, and what changed; no notes when nothing has to.
fn migrated(battle: &Json) -> Outcome<(Vec<Json>, Vec<Json>, Vec<String>)> {
   if battle.has(PROFILES_KEY) {
      return Ok(Default::default());
   }

   let mut profiles: Vec<(String, Json)> = vec![(BASIC_NAME.to_string(), flag_rules(&[])?)];
   let mut parties = battle.entries(PARTIES_KEY).to_vec();
   let mut notes = Vec::new();

   for (at, party) in parties.iter_mut().enumerate() {
      let flags = party.get(PARTY_KEY).cloned().unwrap_or(Json::Array(Vec::new()));
      let Some(given) = flags.as_array() else {
         continue;
      };

      if let Some(odd) = given.iter().find(|flag| flag.as_text().is_none()) {
         refuse!(
            "parties[{at}].ai: unknown AI flag {} (flags: {})",
            repr(odd),
            FLAG_RULES.join(", ")
         );
      }

      let words: Vec<&str> = given.iter().filter_map(Json::as_text).collect();
      let rules = flag_rules(&words)
         .map_err(|problem| StudioError::new(format!("parties[{at}].ai: {}", problem.message())))?;
      let ordered: Vec<&str> = FLAG_RULES
         .into_iter()
         .filter(|flag| words.contains(flag))
         .collect();
      let name = if ordered.is_empty() {
         BASIC_NAME.to_string()
      } else {
         ordered.join(NAME_JOIN)
      };
      let shown = party.get(NAME_KEY).map_or(at.to_string(), repr);
      notes.push(format!(
         "party {shown}: ai {} -> profile {}",
         repr(&flags),
         repr_text(&name)
      ));

      if words.is_empty() {
         party.remove(PARTY_KEY);
      } else {
         party.set(PARTY_KEY, name.as_str());
      }

      if !profiles.iter().any(|(own, _)| *own == name) {
         profiles.push((name, rules));
      }
   }

   let names: Vec<&str> = profiles.iter().map(|(name, _)| name.as_str()).collect();
   notes.push(format!("ai_profiles: {}", names.join(", ")));
   let profile = |(name, rules): (String, Json)| {
      let is_basic = name == BASIC_NAME;
      let mut profile = Json::object([(NAME_KEY, name.into())]);

      if is_basic {
         profile.set(DEFAULT_KEY, true);
      }

      profile.set(RuleList::Scoring.key(), rules);
      profile
   };
   Ok((profiles.into_iter().map(profile).collect(), parties, notes))
}

// -- reading ----------------------------------------------------------------------------------------------------------

impl BattleProject {
   /// The profiles in their order; the engine's own for a battle that has none.
   pub fn ai_profiles(&self) -> Vec<Json> {
      let given = self.value(PROFILES_KEY);

      match given.as_ref().and_then(|given| given.as_array()) {
         Some(profiles) => profiles
            .iter()
            .filter(|profile| profile.text(NAME_KEY).is_some())
            .cloned()
            .collect(),
         None => vec![implicit_profile()],
      }
   }

   /// The parties that still give the old lists of flags.
   pub fn parties_with_ai_flags(&self) -> Vec<String> {
      let parties = self.list(PARTIES_KEY);
      let old = parties
         .iter()
         .filter(|party| party.get(PARTY_KEY).is_some_and(|ai| ai.as_array().is_some()));
      old.map(party_name).collect()
   }

   /// The profile a party names; nothing for the default one.
   pub fn party_ai_profile(&self, party: &str) -> Outcome<Option<String>> {
      let own = self.party_with_name(party)?;
      Ok(own.text(PARTY_KEY).map(str::to_string))
   }

   fn party_with_name(&self, party: &str) -> Outcome<Json> {
      let parties = self.list(PARTIES_KEY);
      let own = parties.iter().find(|own| own.text(NAME_KEY) == Some(party));
      own.cloned()
         .ok_or_else(|| StudioError::new(format!("no party {}", repr_text(party))))
   }

   /// The parties that use a profile, as "party NAME".
   pub fn ai_profile_users(&self, name: &str) -> Vec<String> {
      let is_default = self.default_ai_profile().as_deref() == Some(name);
      let uses = |party: &&Json| match party.get(PARTY_KEY) {
         Some(own) => own.as_text() == Some(name),
         None => is_default,
      };
      let parties = self.list(PARTIES_KEY);
      let objects = parties.iter().filter(|party| party.as_object().is_some());
      objects
         .filter(uses)
         .map(|party| format!("party {}", party_name(party)))
         .collect()
   }

   /// The profiles with what uses them.
   pub fn ai_profile_rows(&self) -> Vec<ProfileRow> {
      let default = self.default_ai_profile();
      let row = |profile: &Json| {
         let name = profile.text(NAME_KEY).unwrap_or_default().to_string();
         ProfileRow {
            is_default: default.as_ref() == Some(&name),
            counts: RuleList::ALL.map(|list| list.of(profile).len()),
            parties: self.ai_profile_users(&name),
            name,
         }
      };
      self.ai_profiles().iter().map(row).collect()
   }

   fn ai_profile(&self, name: &str) -> Outcome<Json> {
      let profiles = self.ai_profiles();
      let own = profiles
         .into_iter()
         .find(|profile| profile.text(NAME_KEY) == Some(name));
      own.ok_or_else(|| self.unknown_ai_profile(name))
   }

   fn unknown_ai_profile(&self, name: &str) -> StudioError {
      StudioError::new(format!(
         "no AI profile {} (profiles: {})",
         repr_text(name),
         joined(&self.ai_profile_names())
      ))
   }

   /// A profile's rules of one list.
   pub fn ai_rules(&self, name: &str, list: RuleList) -> Outcome<Vec<RuleRow>> {
      let profile = self.ai_profile(name)?;
      let row = |rule: &Json| {
         let kind = rule.get(RULE_KEY);
         let arguments = kind.and_then(|kind| list.arguments_of(kind).ok());
         let numbers = arguments.into_iter().flatten().map(|argument| {
            let stated = rule.get(argument.key);
            let value = stated.cloned().or(argument.default.map(Json::from));
            (
               argument.key,
               value.filter(|value| !value.is_null()),
               stated.is_some(),
            )
         });
         let item = rule.given(ITEM_KEY).filter(|_| list == RuleList::Items);
         RuleRow {
            rule: kind.map_or("None".to_string(), plain),
            numbers: numbers.collect(),
            item: item.map(plain),
         }
      };
      Ok(list.of(&profile).iter().map(row).collect())
   }

   /// The items an item rule may name: those used in battle.
   pub fn ai_item_choices(&self) -> Vec<String> {
      let items = self.list(ITEMS_KEY);
      let usable = items
         .iter()
         .filter(|item| item.text("use").is_some_and(|own| BATTLE_USES.contains(&own)));
      usable
         .map(|item| item.get(NAME_KEY).map_or("None".to_string(), plain))
         .collect()
   }

   /// What the compiler says about the profiles and the parties' choices.
   pub fn ai_problem(&self) -> Option<String> {
      self
         .checked_ai()
         .err()
         .map(|problem| problem.message().to_string())
   }

   fn checked_ai(&self) -> Outcome<()> {
      let given = self.value(PROFILES_KEY).map(|given| strip(&given));
      let ruleset = self.ruleset().data();
      let pipelines = ruleset.get("pipelines").and_then(Json::as_object);
      let pipelines: Vec<&str> = pipelines
         .into_iter()
         .flatten()
         .map(|(name, _)| name.as_str())
         .collect();
      let items = self.list(ITEMS_KEY);
      let items: Vec<&str> = items
         .iter()
         .filter(|item| item.as_object().is_some())
         .map(|item| item.text(NAME_KEY).unwrap_or_default())
         .collect();
      let compiled = compile_ai_profiles(given.as_ref(), WHERE, &pipelines, &items)?;

      for party in self.list(PARTIES_KEY).iter() {
         let at = format!(
            "{WHERE}: party {}",
            party.get(NAME_KEY).map_or("None".to_string(), repr)
         );
         party_profile(party.get(PARTY_KEY), &compiled, &at)?;
      }

      Ok(())
   }

   /// The profiles as text, a line each.
   pub fn ai_lines(&self) -> Vec<String> {
      let line = |row: ProfileRow| {
         let mark = if row.is_default { " (default)" } else { "" };
         let [rules, switching, items] = row.counts;
         let users = if row.parties.is_empty() {
            "nobody".to_string()
         } else {
            row.parties.join(", ")
         };
         format!(
            "{}{mark}: {rules} rules, {switching} switching, {items} item-use; used by {users}",
            row.name
         )
      };
      self.ai_profile_rows().into_iter().map(line).collect()
   }

   /// A profile's rules as text.
   pub fn ai_rule_lines(&self, name: &str) -> Outcome<Vec<String>> {
      let is_default = self.default_ai_profile().as_deref() == Some(name);
      let mark = if is_default { " (default)" } else { "" };
      let mut lines = vec![format!("{name}{mark}")];

      for list in RuleList::ALL {
         lines.push(format!("{}:", list.word()));

         for (at, row) in self.ai_rules(name, list)?.iter().enumerate() {
            let item = row
               .item
               .as_ref()
               .map(|item| format!(" {item}"))
               .unwrap_or_default();
            let numbers = row.numbers.iter().filter_map(|(key, value, is_stated)| {
               let mark = if *is_stated { "" } else { " (default)" };
               Some(format!("{key} {}{mark}", plain(value.as_ref()?)))
            });
            let numbers: Vec<String> = numbers.collect();
            let numbers = if numbers.is_empty() {
               String::new()
            } else {
               format!(" ({})", numbers.join(", "))
            };
            lines.push(format!("  {at}: {}{item}{numbers}", row.rule));
         }
      }

      Ok(lines)
   }
}

// -- editing ----------------------------------------------------------------------------------------------------------

impl BattleProject {
   /// Changes the content; refused when that stops the profiles or the battle from compiling.
   fn change_ai(&self, change: impl FnOnce(&mut Json) -> Outcome<()>) -> Outcome<()> {
      // The lists the profiles are checked against are written with them.
      self.amend(PROFILES_KEY, |content| {
         add_lists(content, [ITEMS_KEY, PARTIES_KEY])
      });
      let profiles_were_fine = self.ai_problem().is_none();
      let battle_was_fine = self.error_now().is_none();
      self.amend(PROFILES_KEY, change)?;
      let problem = self.ai_problem().filter(|_| profiles_were_fine);

      match problem.or_else(|| self.error_now().filter(|_| battle_was_fine)) {
         Some(problem) => refuse!("{problem}"),
         None => Ok(()),
      }
   }

   fn change_profiles(&self, change: impl FnOnce(&mut Vec<Json>)) -> Outcome<()> {
      self.change_ai(|content| {
         change(own_profiles(content));
         Ok(())
      })
   }

   fn change_rules(&self, name: &str, list: RuleList, change: impl FnOnce(&mut Vec<Json>)) -> Outcome<()> {
      let unknown = self.unknown_ai_profile(name);
      self.change_ai(|content| {
         let profiles = own_profiles(content);
         let own = profiles
            .iter_mut()
            .find(|profile| profile.text(NAME_KEY) == Some(name));
         change(own.ok_or(unknown)?.list_or_new(list.key()));
         Ok(())
      })
   }

   /// A name a profile can get; `current` is the one it has.
   fn free_ai_name(&self, name: &str, current: Option<&str>) -> Outcome<String> {
      let name = crate::python_text::stripped(name);

      if name.is_empty() {
         refuse!("an AI profile needs a name");
      }

      if Some(name) != current && self.ai_profile_names().iter().any(|own| own == name) {
         refuse!("there is already an AI profile {}", repr_text(name));
      }

      Ok(name.to_string())
   }

   /// Adds a profile with the rules of another, or those of the engine's own; at its place, or last.
   pub fn add_ai_profile(&self, name: &str, like: Option<&str>, at: Option<i64>) -> Outcome<()> {
      let name = self.free_ai_name(name, None)?;

      if self.ai_profile_names().len() >= MAX_AI_PROFILES {
         refuse!("at most {MAX_AI_PROFILES} AI profiles");
      }

      let source = match like {
         Some(like) => self.ai_profile(like)?,
         None => implicit_profile(),
      };
      let mut profile = JsonObject::new();
      profile.insert(NAME_KEY.to_string(), name.into());
      let copied = source.as_object().into_iter().flatten();
      let copied = copied.filter(|(key, _)| ![NAME_KEY, DEFAULT_KEY].contains(&key.as_str()));
      profile.extend(copied.map(|(key, value)| (key.clone(), value.clone())));
      self.change_profiles(|profiles| profiles.insert(place_in(profiles.len(), at), Json::Object(profile)))
   }

   /// Removes a profile no party names; the last one stays.
   pub fn remove_ai_profile(&self, name: &str) -> Outcome<()> {
      let users: Vec<String> = {
         let parties = self.list(PARTIES_KEY);
         let users = parties.iter().filter(|party| party.text(PARTY_KEY) == Some(name));
         users
            .map(|party| format!("party {}", party_name(party)))
            .collect()
      };

      if !users.is_empty() {
         refuse!("AI profile {} is used by {}", repr_text(name), users.join(", "));
      }

      if self.ai_profile_names().len() <= 1 {
         refuse!("a battle keeps at least one AI profile");
      }

      self.ai_profile(name)?;
      self.amend(PROFILES_KEY, |content| {
         add_lists(content, [PARTIES_KEY, ITEMS_KEY])
      });
      self.change_profiles(|profiles| profiles.retain(|profile| profile.text(NAME_KEY) != Some(name)))
   }

   /// Renames a profile; the parties and the bench scenarios that name it follow. Gives the scenarios' places.
   pub fn rename_ai_profile(&self, old: &str, new: &str) -> Outcome<Vec<String>> {
      let new = self.free_ai_name(new, Some(old))?;
      self.ai_profile(old)?;
      self.change_ai(|content| {
         let profiles = own_profiles(content);
         let own = profiles
            .iter_mut()
            .find(|profile| profile.text(NAME_KEY) == Some(old));
         own.into_iter()
            .for_each(|profile| profile.set(NAME_KEY, new.as_str()));
         let parties = content.list_mut(PARTIES_KEY).into_iter().flatten();
         parties
            .filter(|party| party.text(PARTY_KEY) == Some(old))
            .for_each(|party| party.set(PARTY_KEY, new.as_str()));
         Ok(())
      })?;
      self.follow_in_scenarios(PROFILES_KEY, old, &new, "Rename AI profile")
   }

   /// Moves a profile up (-1) or down (1), unless it is at that end.
   pub fn move_ai_profile(&self, name: &str, distance: isize) -> Outcome<()> {
      let names = self.ai_profile_names();
      let Some(at) = names.iter().position(|own| own == name) else {
         refuse!("no AI profile {}", repr_text(name));
      };
      let other = at
         .checked_add_signed(distance)
         .filter(|other| *other < names.len());

      match other {
         Some(other) => self.change_profiles(|profiles| profiles.swap(at, other)),
         None => Ok(()),
      }
   }

   /// Makes a profile the one for parties that name none.
   pub fn set_default_ai_profile(&self, name: &str) -> Outcome<()> {
      self.ai_profile(name)?;
      self.change_profiles(|profiles| {
         for profile in profiles
            .iter_mut()
            .filter(|profile| profile.as_object().is_some())
         {
            if profile.text(NAME_KEY) == Some(name) {
               profile.set(DEFAULT_KEY, true);
            } else {
               profile.remove(DEFAULT_KEY);
            }
         }
      })
   }

   /// Sets the profile a party names, or lets it use the default one.
   pub fn set_party_ai_profile(&self, party: &str, name: Option<&str>) -> Outcome<()> {
      if let Some(name) = name {
         self.ai_profile(name)?;
      }

      self.party_with_name(party)?;
      self.change_ai(|content| {
         let parties = content.list_mut(PARTIES_KEY).into_iter().flatten();
         let own = parties.into_iter().find(|own| own.text(NAME_KEY) == Some(party));

         if let Some(own) = own {
            match name {
               Some(name) => own.set(PARTY_KEY, name),
               None => {
                  own.remove(PARTY_KEY);
               }
            }
         }

         Ok(())
      })
   }

   /// Adds a rule at its place or last, with the numbers it states; an item rule without an item gets the first
   /// usable one.
   pub fn add_ai_rule(
      &self,
      name: &str,
      list: RuleList,
      rule: &str,
      at: Option<i64>,
      numbers: &[(String, i64)],
      item: Option<&str>,
   ) -> Outcome<()> {
      let kind = Json::from(rule);
      list.arguments_of(&kind)?;
      let mut added = Json::object([(RULE_KEY, rule.into())]);

      if list == RuleList::Items {
         let choices = self.ai_item_choices();
         let item = item.or(choices.first().map(String::as_str));
         added.set(ITEM_KEY, self.usable_item(item)?);
      } else if item.is_some() {
         refuse!("only an item-use rule names an {}", repr_text(ITEM_KEY));
      }

      for (key, value) in numbers {
         checked_number(list, &kind, key, *value)?;
         added.set(key, *value);
      }

      if list.of(&self.ai_profile(name)?).len() >= MAX_AI_RULES {
         refuse!("at most {MAX_AI_RULES} {} rules per profile", list.word());
      }

      self.change_rules(name, list, |rules| rules.insert(place_in(rules.len(), at), added))
   }

   /// An item an item rule may name.
   fn usable_item(&self, item: Option<&str>) -> Outcome<String> {
      let choices = self.ai_item_choices();

      match item.filter(|item| choices.iter().any(|own| own == item)) {
         Some(item) => Ok(item.to_string()),
         None => refuse!(
            "an item-use rule names an item used in battle ({}), got {}",
            joined(&choices),
            item.map_or("None".to_string(), repr_text)
         ),
      }
   }

   /// A rule's place in its list, and the rule.
   fn ai_rule_at(&self, name: &str, list: RuleList, index: i64) -> Outcome<(usize, Json)> {
      let profile = self.ai_profile(name)?;
      let rules = list.of(&profile);
      let at = usize::try_from(index).ok();
      let own = at.and_then(|at| Some((at, rules.get(at)?.clone())));
      own.filter(|(_, rule)| rule.as_object().is_some()).ok_or_else(|| {
         StudioError::new(format!(
            "AI profile {} has no {} rule {index} ({} rules)",
            repr_text(name),
            list.word(),
            rules.len()
         ))
      })
   }

   /// Removes a rule.
   pub fn remove_ai_rule(&self, name: &str, list: RuleList, index: i64) -> Outcome<()> {
      let (at, _) = self.ai_rule_at(name, list, index)?;
      self.change_rules(name, list, |rules| {
         rules.remove(at);
      })
   }

   /// Moves a rule up (-1) or down (1), unless it is at that end.
   pub fn move_ai_rule(&self, name: &str, list: RuleList, index: i64, distance: isize) -> Outcome<()> {
      let (at, _) = self.ai_rule_at(name, list, index)?;
      let count = list.of(&self.ai_profile(name)?).len();
      let other = at.checked_add_signed(distance).filter(|other| *other < count);

      match other {
         Some(other) => self.change_rules(name, list, |rules| rules.swap(at, other)),
         None => Ok(()),
      }
   }

   /// Sets a number of a rule, or puts it back to the engine's default.
   pub fn set_ai_rule_number(
      &self,
      name: &str,
      list: RuleList,
      index: i64,
      key: &str,
      value: Option<i64>,
   ) -> Outcome<()> {
      let (at, rule) = self.ai_rule_at(name, list, index)?;
      let kind = rule.get(RULE_KEY).cloned().unwrap_or_default();

      if let Some(value) = value {
         checked_number(list, &kind, key, value)?;
      } else {
         let arguments = list.arguments_of(&kind)?;

         if !arguments.iter().any(|argument| argument.key == key) {
            refuse!(
               "a {} rule takes {} (not {})",
               plain(&kind),
               argument_names(arguments),
               repr_text(key)
            );
         }
      }

      self.change_rules(name, list, |rules| match value {
         Some(value) => rules[at].set(key, value),
         None => {
            rules[at].remove(key);
         }
      })
   }

   /// Sets the item an item rule names.
   pub fn set_ai_rule_item(&self, name: &str, index: i64, item: &str) -> Outcome<()> {
      let (at, _) = self.ai_rule_at(name, RuleList::Items, index)?;
      let item = self.usable_item(Some(item))?;
      self.change_rules(name, RuleList::Items, |rules| rules[at].set(ITEM_KEY, item))
   }

   /// Turns the parties' old flags into profiles, unless the battle has some. Gives what changed.
   pub fn migrate_ai_flags(&self) -> Outcome<Vec<String>> {
      let (profiles, parties, notes) = migrated(&self.battle().data())?;

      if !notes.is_empty() {
         self.change_ai(|content| {
            content.set(PROFILES_KEY, Json::Array(profiles));
            content.set(PARTIES_KEY, Json::Array(parties));
            Ok(())
         })?;
      }

      Ok(notes)
   }
}
