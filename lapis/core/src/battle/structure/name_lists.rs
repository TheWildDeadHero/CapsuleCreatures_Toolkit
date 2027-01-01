//! The structure's lists of plain names: the flags moves can have, and the tags of what a battler carries.

use super::conditions::ConditionKind;
use super::species_fields::per_owner;
use super::{listed, moved_place, place_in, set_or_remove};
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::battle::renames::{REFERENCES_SHOWN, Renaming, records_of, shown_name};
use crate::compilers::battle::common::is_lower_name;
use crate::compilers::battle::compiling::MAX_TAGS;
use crate::compilers::battle::conditions::MAX_MOVE_FLAGS;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// The structure's key of the tag that keeps the weather from acting.
const WEATHER_SUPPRESS_KEY: &str = "weather_suppress_tag";

/// A list of plain names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameList {
   /// The flags of moves.
   MoveFlags,
   /// The tags.
   Tags,
}

impl NameList {
   /// Its key in the structure.
   pub fn key(self) -> &'static str {
      match self {
         Self::MoveFlags => "move_flags",
         Self::Tags => "tags",
      }
   }

   /// The word for one of its names.
   pub fn word(self) -> &'static str {
      match self {
         Self::MoveFlags => "move flag",
         Self::Tags => "tag",
      }
   }

   /// The most names it holds.
   pub fn most(self) -> usize {
      match self {
         Self::MoveFlags => MAX_MOVE_FLAGS,
         Self::Tags => MAX_TAGS,
      }
   }
}

fn follow_flag(battle: &mut Json, structure: &mut Json, renaming: &mut Renaming<'_>) {
   for entry in records_of(battle, Kind::Moves.key()) {
      let place = format!("move {}", shown_name(entry));
      renaming.list(entry, "flags", || place.clone());
   }

   for entry in records_of(structure, ConditionKind::Status.list()) {
      let place = format!("status {}", shown_name(entry));
      renaming.key(entry, "thawed_by_move", || place);
   }

   for entry in records_of(structure, ConditionKind::Volatile.list()) {
      let place = format!("volatile {} chain", shown_name(entry));

      if let Some(chain) = entry.get_mut("chain") {
         renaming.key(chain, "kept_by", || place);
      }
   }
}

fn follow_tag(structure: &mut Json, renaming: &mut Renaming<'_>) {
   for kind in ConditionKind::ALL {
      for entry in records_of(structure, kind.list()) {
         let place = format!("{} {}", kind.word(), shown_name(entry));
         renaming.list(entry, "tags", || place.clone());
      }
   }

   renaming.key(structure, WEATHER_SUPPRESS_KEY, || {
      format!("structure {WEATHER_SUPPRESS_KEY}")
   });
}

impl BattleProject {
   /// The names of a list, in the order of their bits.
   pub fn listed_names(&self, list: NameList) -> Vec<String> {
      let names = self.list(list.key());
      names
         .iter()
         .filter_map(Json::as_text)
         .map(str::to_string)
         .collect()
   }

   fn checked_list_name(&self, list: NameList, name: &str, current: Option<&str>) -> Outcome<String> {
      let (own, word) = (name.trim(), list.word());

      if !is_lower_name(own) {
         refuse!("a {word} is a lower-case identifier (got {})", repr_text(name));
      }

      if Some(own) != current && self.listed_names(list).iter().any(|known| known == own) {
         refuse!("there is already a {word} {}", repr_text(own));
      }

      Ok(own.to_string())
   }

   fn follow_list_name(&self, list: NameList, name: &str, new: Option<&str>) -> Outcome<Vec<String>> {
      let mut found = self.with_both(new.is_some(), |battle, structure| {
         let mut renaming = Renaming {
            old: name,
            new,
            found: Vec::new(),
         };

         match list {
            NameList::MoveFlags => follow_flag(battle, structure, &mut renaming),
            NameList::Tags => follow_tag(structure, &mut renaming),
         }

         renaming.found
      });
      let label = format!("Rename {}", list.word());
      found.extend(self.logic_references(&[list.key()], name, new, &label)?);
      Ok(found)
   }

   /// Where a name of a list is used.
   pub fn list_name_uses(&self, list: NameList, name: &str) -> Outcome<Vec<String>> {
      self.follow_list_name(list, name, None)
   }

   fn place_of_name(&self, list: NameList, name: &str) -> Outcome<usize> {
      let names = self.list(list.key());

      match names.iter().position(|own| own.as_text() == Some(name)) {
         Some(place) => Ok(place),
         None => refuse!("no {} {}", list.word(), repr_text(name)),
      }
   }

   /// Adds a name to a list, inside a step of the battle. Gives its place.
   pub fn add_list_name(&self, list: NameList, name: &str, index: Option<i64>) -> Outcome<usize> {
      let name = self.checked_list_name(list, name, None)?;

      if self.listed_names(list).len() >= list.most() {
         refuse!("at most {} {} (the engine's limit)", list.most(), list.key());
      }

      Ok(self.amend(list.key(), |data| {
         let names = data.list_or_new(list.key());
         let at = place_in(names.len(), index);
         names.insert(at, name.into());
         at
      }))
   }

   /// Removes a name nothing uses from a list, inside a step of the battle.
   pub fn remove_list_name(&self, list: NameList, name: &str) -> Outcome<()> {
      let place = self.place_of_name(list, name)?;
      let mut users = per_owner(&self.list_name_uses(list, name)?);

      if !users.is_empty() {
         users.sort();
         users.dedup();
         users.truncate(REFERENCES_SHOWN);
         refuse!(
            "{} {} is still used by: {}",
            list.word(),
            repr_text(name),
            users.join(", ")
         );
      }

      self.amend(list.key(), |data| data.list_or_new(list.key()).remove(place));
      Ok(())
   }

   /// Renames a name of a list and every use of it, inside a step of the battle. Gives how many uses there were.
   pub fn rename_list_name(&self, list: NameList, old: &str, new: &str) -> Outcome<usize> {
      let place = self.place_of_name(list, old)?;
      let new = self.checked_list_name(list, new, Some(old))?;

      if new == old {
         return Ok(0);
      }

      let count = self.follow_list_name(list, old, Some(&new))?.len();
      self.amend(list.key(), |data| {
         data.list_or_new(list.key())[place] = new.into()
      });
      Ok(count)
   }

   /// Moves a name up or down its list, inside a step of the battle. Tells whether there was room.
   pub fn move_list_name(&self, list: NameList, name: &str, distance: isize) -> Outcome<bool> {
      let from = self.place_of_name(list, name)?;
      let Some(to) = moved_place(from, distance, self.list(list.key()).len()) else {
         return Ok(false);
      };
      self.amend(list.key(), |data| data.list_or_new(list.key()).swap(from, to));
      Ok(true)
   }

   /// The tag that keeps the weather from acting while a battler on the field has it.
   pub fn weather_suppress_tag(&self) -> Option<String> {
      self
         .value(WEATHER_SUPPRESS_KEY)
         .and_then(|tag| tag.as_text().map(str::to_string))
   }

   /// Chooses the tag that keeps the weather from acting, inside a step of the battle.
   pub fn set_weather_suppress_tag(&self, tag: Option<&str>) -> Outcome<()> {
      let tags = self.listed_names(NameList::Tags);

      if let Some(tag) = tag.filter(|tag| !tags.iter().any(|own| own == tag)) {
         refuse!("no tag {} (tags: {})", repr_text(tag), listed(&tags));
      }

      self.amend(WEATHER_SUPPRESS_KEY, |data| {
         set_or_remove(data, WEATHER_SUPPRESS_KEY, tag.map(Json::from))
      });
      Ok(())
   }

   /// How many places use each name of a list.
   pub fn list_name_counts(&self, list: NameList) -> Outcome<Vec<(String, usize)>> {
      let names = self.listed_names(list).into_iter();
      names
         .map(|name| {
            let count = self.list_name_uses(list, &name)?.len();
            Ok((name, count))
         })
         .collect()
   }

   /// A list as text, with how many of the most names it has.
   pub fn list_name_lines(&self, list: NameList) -> Outcome<Vec<String>> {
      let counts = self.list_name_counts(list)?;
      let rows = counts.iter().enumerate();
      let mut lines: Vec<String> = rows
         .map(|(index, (name, count))| format!("{index} {name}: {count} use(s)"))
         .collect();
      lines.push(format!("{}/{} {}", counts.len(), list.most(), list.key()));
      Ok(lines)
   }
}
