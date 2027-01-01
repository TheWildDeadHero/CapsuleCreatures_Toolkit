//! What species learn, and who is in parties.

use super::entries::no_entry;
use super::kinds::Kind;
use super::project::BattleProject;
use super::rules::StatInput;
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// The key of the moves a species can be taught.
pub const TEACHABLE_KEY: &str = "teachable";

/// The key of the moves a species learns by level.
pub const LEARNSET_KEY: &str = "learnset";

/// The key of a party's members.
pub const MEMBERS_KEY: &str = "members";

/// The key of the presenters a party shows.
pub const SHOWN_KEY: &str = "presenters";

/// What a party's member can state besides its species and level. Nothing leaves a field out.
#[derive(Clone, Debug, Default)]
pub struct MemberFields {
   /// The names of its moves.
   pub moves: Option<Vec<String>>,
   /// The item it holds.
   pub item: Option<String>,
   /// Its passive slot, by name or number.
   pub passive: Option<Json>,
   /// The gene of every stat.
   pub genes: Option<i64>,
   /// Its trait.
   pub own_trait: Option<String>,
}

/// The level of a learnset's entry, to sort by.
fn level_key(entry: &Json) -> i64 {
   entry
      .as_array()
      .and_then(|pair| pair.first()?.as_integer())
      .unwrap_or(0)
}

/// The move of a learnset's entry.
fn learned_move(entry: &Json) -> Option<&str> {
   entry.as_array()?.get(1)?.as_text()
}

impl BattleProject {
   fn check_move(&self, name: &str) -> Outcome<()> {
      if !self.has_entry(Kind::Moves, name) {
         return Err(no_entry(Kind::Moves, name));
      }

      Ok(())
   }

   /// Makes a species learn a move at a level, inside a step of the battle.
   pub fn learn(&self, species: &str, level: i64, name: &str) -> Outcome<()> {
      self.check_move(name)?;
      self.check_level(level)?;
      let entry = Json::Array(vec![level.into(), name.into()]);
      self.amend_entry(Kind::Species, species, |record| {
         let learnset = record.list_or_new(LEARNSET_KEY);

         if learnset.contains(&entry) {
            refuse!("{species} already learns {name} at {level}");
         }

         learnset.push(entry);
         learnset.sort_by_key(level_key);
         Ok(())
      })?
   }

   /// Takes a move out of a species' learnset: at one level, or everywhere. Gives the number of entries removed.
   pub fn forget(&self, species: &str, name: &str, level: Option<i64>) -> Outcome<usize> {
      self.amend_entry(Kind::Species, species, |record| {
         let learnset = record.list_or_new(LEARNSET_KEY);
         let before = learnset.len();
         learnset.retain(|entry| {
            let is_meant = learned_move(entry) == Some(name);
            !is_meant || level.is_some_and(|level| level_key(entry) != level)
         });
         before - learnset.len()
      })
   }

   /// The moves a species can be taught; nothing when it has no list.
   pub fn teachable(&self, species: &str) -> Outcome<Option<Vec<String>>> {
      let record = self.entry(Kind::Species, species)?;
      let names = |list: &Vec<Json>| list.iter().map(crate::json::plain).collect();
      Ok(record.list(TEACHABLE_KEY).map(names))
   }

   /// Adds a move to those a species can be taught, or takes it away. Tells whether that changed anything.
   pub fn set_teachable(&self, species: &str, name: &str, is_on: bool) -> Outcome<bool> {
      self.check_move(name)?;
      self.amend_entry(Kind::Species, species, |record| {
         let mut moves = record.entries(TEACHABLE_KEY).to_vec();
         let is_known = moves.iter().any(|own| own.as_text() == Some(name));

         if is_known == is_on {
            return false;
         }

         if is_on {
            moves.push(name.into());
         } else {
            moves.retain(|own| own.as_text() != Some(name));
         }

         if moves.is_empty() {
            record.remove(TEACHABLE_KEY);
         } else {
            record.set(TEACHABLE_KEY, moves);
         }

         true
      })
   }

   /// Adds a member to a party, inside a step of the battle. Gives its place.
   pub fn add_member(&self, party: &str, species: &str, level: i64, fields: &MemberFields) -> Outcome<usize> {
      if !self.has_entry(Kind::Species, species) {
         return Err(no_entry(Kind::Species, species));
      }

      let count = self.entry(Kind::Parties, party)?.entries(MEMBERS_KEY).len();
      let most = self.party_size();

      if count as i64 >= most {
         refuse!("a party has at most {most} members (the record layout's party_size)");
      }

      self.check_level(level)?;

      if let Some(genes) = fields.genes {
         self.check_stat_inputs(&[(StatInput::Gene, &[genes])])?;
      }

      let mut member = Json::object([("species", species.into()), ("level", level.into())]);
      let given = [
         ("moves", fields.moves.clone().map(Json::array)),
         ("item", fields.item.clone().map(Json::from)),
         ("passive", fields.passive.clone()),
         ("genes", fields.genes.map(Json::from)),
         ("trait", fields.own_trait.clone().map(Json::from)),
      ];

      for (key, value) in given {
         if let Some(value) = value {
            member.set(key, value);
         }
      }

      self.amend_entry(Kind::Parties, party, |record| {
         record.list_or_new(MEMBERS_KEY).push(member);
      })?;
      Ok(count)
   }

   /// Takes a member out of a party.
   pub fn remove_member(&self, party: &str, index: i64) -> Outcome<()> {
      self.amend_entry(Kind::Parties, party, |record| {
         let count = record.entries(MEMBERS_KEY).len();

         match usize::try_from(index).ok().filter(|index| *index < count) {
            Some(index) => {
               record.list_or_new(MEMBERS_KEY).remove(index);
               Ok(())
            }
            None => refuse!("{party} has no member {index}"),
         }
      })?
   }

   /// Makes a party show a presenter.
   pub fn attach_presenter(&self, party: &str, presenter: &str) -> Outcome<()> {
      self.entry(Kind::Presenters, presenter)?;
      let most = self.presenters_max();
      self.amend_entry(Kind::Parties, party, |record| {
         let shown = record.list_or_new(SHOWN_KEY);

         if shown.iter().any(|own| own.as_text() == Some(presenter)) {
            refuse!("{party} already shows {presenter}");
         }

         if shown.len() >= most {
            refuse!("a party shows at most {most} presenters");
         }

         shown.push(presenter.into());
         Ok(())
      })?
   }

   /// Makes a party show a presenter no more.
   pub fn detach_presenter(&self, party: &str, presenter: &str) -> Outcome<()> {
      self.amend_entry(Kind::Parties, party, |record| {
         let shown = record.entries(SHOWN_KEY).iter();

         match shown.clone().position(|own| own.as_text() == Some(presenter)) {
            Some(index) => {
               record.list_or_new(SHOWN_KEY).remove(index);
               Ok(())
            }
            None => refuse!("{party} does not show {presenter}"),
         }
      })?
   }
}
