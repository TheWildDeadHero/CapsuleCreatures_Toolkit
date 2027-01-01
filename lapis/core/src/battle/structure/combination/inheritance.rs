//! What a combination's result inherits by choice: its moves, and any other list creatures store.

use indexmap::IndexMap;

use super::{MOVES_KEY, ROLE_KEY, SOURCES_KEY, check_choice, lists_of, name_of, record_roles, sources_of};
use crate::battle::project::BattleProject;
use crate::battle::renames::records_of;
use crate::battle::structure::{listed, moved_place, place_in, set_or_remove};
use crate::compilers::battle::combine::{
   CHOOSERS, LISTS_KEY, MAX_LISTS, MAX_SOURCES, MOVE_SOURCES, list_roles,
};
use crate::compilers::battle::layout::is_per_stat;
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;

const KIND_KEY: &str = "kind";
const LIMIT_KEY: &str = "limit";

/// The parts of a list whose usual value leaves the key out.
fn is_usual(part: &str, value: &Json) -> bool {
   match part {
      LIMIT_KEY => *value == 0.into(),
      "chooser" => value.as_text() == Some(CHOOSERS[0]),
      "fill" => *value == true.into(),
      _ => false,
   }
}

/// What changes of how a method's result chooses its moves.
#[derive(Clone, Copy, Debug, Default)]
pub struct MoveSettings<'a> {
   /// The most moves it chooses; 0 for as many as a creature knows.
   pub limit: Option<i64>,
   /// Who chooses.
   pub chooser: Option<&'a str>,
   /// Whether the result's own moves fill the slots left.
   pub fill: Option<bool>,
   /// Whether the chosen moves are learned after the result's own.
   pub push: Option<bool>,
}

/// How a source of moves is used.
#[derive(Clone, Copy, Debug)]
pub struct SourceSettings<'a> {
   /// Whether it is on.
   pub is_on: bool,
   /// The most moves it gives; 0 for no limit.
   pub limit: i64,
   /// Whether it gives its whole list.
   pub takes_all: bool,
   /// The role of the one slot it reads; every input without one.
   pub role: Option<&'a str>,
}

/// The roles that can hold the amounts beside the values of a list: the others of as many elements, but none with
/// one for each stat.
pub fn amount_roles(roles: &IndexMap<String, i64>, role: &str) -> Vec<String> {
   if is_per_stat(role) {
      return Vec::new();
   }

   let count = roles.get(role);
   let fits = |own: &String, elements: &i64| own != role && Some(elements) == count && !is_per_stat(own);
   let own = roles.iter().filter(|(own, elements)| fits(own, elements));
   own.map(|(own, _)| own.clone()).collect()
}

fn named_role(list: &Json) -> String {
   list.get(ROLE_KEY).map_or("None".to_string(), plain)
}

/// The place of a list among those of a method.
fn place_of_list(method: &Json, role: &str) -> Outcome<usize> {
   let lists = lists_of(method);

   match lists.iter().position(|list| list.text(ROLE_KEY) == Some(role)) {
      Some(place) => Ok(place),
      None => {
         let roles: Vec<String> = lists.into_iter().map(named_role).collect();
         refuse!(
            "{} has no list {} (lists: {})",
            name_of(method),
            repr_text(role),
            listed(&roles)
         )
      }
   }
}

/// The place in the written list of the lists of a method's list; entries that are no lists have none.
fn written_place(lists: &[Json], own: usize) -> Option<usize> {
   let mut places = (0..lists.len()).filter(|place| lists[*place].as_object().is_some());
   places.nth(own)
}

impl BattleProject {
   /// The roles a list can inherit with their elements; none while the battle does not compile.
   pub fn combine_list_roles(&self) -> IndexMap<String, i64> {
      let battle = self.compile(None);
      battle.map_or(IndexMap::new(), |battle| list_roles(&battle.layout))
   }

   /// Sets how a method's result chooses its moves, inside a step of the battle.
   pub fn set_combine_moves(&self, name: &str, settings: &MoveSettings<'_>) -> Outcome<()> {
      self.combine_method(name)?;

      if let Some(chooser) = settings.chooser {
         check_choice(chooser, &CHOOSERS, "chooser")?;
      }

      self.amend_combine_method(name, |method| {
         let moves = method.object_or_new(MOVES_KEY);

         if let Some(limit) = settings.limit {
            set_or_remove(moves, LIMIT_KEY, (limit != 0).then(|| limit.into()));
         }

         if let Some(chooser) = settings.chooser {
            let chooser = Some(chooser).filter(|chooser| *chooser != CHOOSERS[0]);
            set_or_remove(moves, "chooser", chooser.map(Json::from));
         }

         if let Some(fill) = settings.fill {
            set_or_remove(moves, "fill", (!fill).then(|| false.into()));
         }

         if let Some(push) = settings.push {
            set_or_remove(moves, "push", push.then(|| true.into()));
         }

         if !moves.is_true() {
            method.remove(MOVES_KEY);
         }

         Ok(())
      })
   }

   /// Adds a source of moves or changes it, inside a step of the battle.
   pub fn set_combine_source(&self, name: &str, kind: &str, settings: &SourceSettings<'_>) -> Outcome<()> {
      check_choice(kind, &MOVE_SOURCES, "move source")?;
      let roles = record_roles(&self.combine_method(name)?);

      if let Some(role) = settings.role {
         if !roles.iter().any(|own| own == role) {
            refuse!(
               "from {}: one of {name}'s slot roles ({})",
               repr_text(role),
               roles.join(", ")
            );
         }

         if settings.takes_all {
            refuse!("a source reading one input does not take the whole list");
         }
      }

      self.amend_combine_method(name, |method| {
         let sources = method.object_or_new(MOVES_KEY).list_or_new(SOURCES_KEY);
         let is_own = |source: &Json| source.as_object().is_some() && source.text(KIND_KEY) == Some(kind);
         let place = match sources.iter().position(is_own) {
            Some(place) => place,
            None if sources.len() >= MAX_SOURCES => refuse!("at most {MAX_SOURCES} move sources"),
            None => {
               sources.push(Json::object([(KIND_KEY, kind.into())]));
               sources.len() - 1
            }
         };
         let source = &mut sources[place];
         set_or_remove(source, "on", (!settings.is_on).then(|| false.into()));
         set_or_remove(
            source,
            LIMIT_KEY,
            (settings.limit != 0).then(|| settings.limit.into()),
         );
         set_or_remove(source, "all", settings.takes_all.then(|| true.into()));
         set_or_remove(source, "from", settings.role.map(Json::from));
         Ok(())
      })
   }

   /// Removes a source of moves, inside a step of the battle.
   pub fn remove_combine_source(&self, name: &str, kind: &str) -> Outcome<()> {
      let method = self.combine_method(name)?;

      if !sources_of(&method)
         .iter()
         .any(|source| source.text(KIND_KEY) == Some(kind))
      {
         refuse!("{name} has no move source {}", repr_text(kind));
      }

      self.amend_combine_method(name, |method| {
         let moves = method.object_or_new(MOVES_KEY);
         let sources = moves.list_or_new(SOURCES_KEY);
         let own = |source: &Json| source.text(KIND_KEY) == Some(kind);

         if let Some(place) = sources.iter().position(own) {
            sources.remove(place);
         }

         if sources.is_empty() {
            moves.remove(SOURCES_KEY);
         }

         if !moves.is_true() {
            method.remove(MOVES_KEY);
         }

         Ok(())
      })
   }

   /// Lets a method's result inherit a list besides its moves, inside a step of the battle: every entry, in order.
   pub fn add_combine_list(&self, name: &str, role: &str, index: Option<i64>) -> Outcome<()> {
      let method = self.combine_method(name)?;
      let lists = lists_of(&method);

      if lists.len() >= MAX_LISTS {
         refuse!("at most {MAX_LISTS} lists");
      }

      let roles: Vec<String> = self.combine_list_roles().into_keys().collect();

      // Without roles the battle does not compile already: there is nothing to check against.
      if !roles.is_empty() {
         check_choice(role, &roles, "list")?;
      }

      let has_role = |list: &&Json| {
         [ROLE_KEY, "amounts"]
            .iter()
            .any(|key| list.text(key) == Some(role))
      };

      if lists.iter().any(has_role) {
         refuse!("{role} is in a list of {name} already");
      }

      self.amend_combine_method(name, |method| {
         let lists = method.list_or_new(LISTS_KEY);
         lists.insert(
            place_in(lists.len(), index),
            Json::object([(ROLE_KEY, role.into())]),
         );
         Ok(())
      })
   }

   /// Removes a list of a method, inside a step of the battle: the result keeps its own entries.
   pub fn remove_combine_list(&self, name: &str, role: &str) -> Outcome<()> {
      let own = place_of_list(&self.combine_method(name)?, role)?;
      self.amend_combine_method(name, |method| {
         let lists = method.list_or_new(LISTS_KEY);

         if let Some(place) = written_place(lists, own) {
            lists.remove(place);
         }

         if lists.is_empty() {
            method.remove(LISTS_KEY);
         }

         Ok(())
      })
   }

   /// Moves a list of a method up or down, inside a step of the battle.
   pub fn move_combine_list(&self, name: &str, role: &str, distance: isize) -> Outcome<()> {
      let method = self.combine_method(name)?;
      let from = place_of_list(&method, role)?;
      let Some(to) = moved_place(from, distance, lists_of(&method).len()) else {
         return Ok(());
      };
      self.amend_combine_method(name, |method| {
         let lists = method.list_or_new(LISTS_KEY);

         if let (Some(from), Some(to)) = (written_place(lists, from), written_place(lists, to)) {
            lists.swap(from, to);
         }

         Ok(())
      })
   }

   /// Sets parts of a list of a method, inside a step of the battle; nothing, an empty text and a part's usual value
   /// leave its key out.
   pub fn set_combine_list(&self, name: &str, role: &str, parts: Vec<(&str, Option<Json>)>) -> Outcome<()> {
      let place = place_of_list(&self.combine_method(name)?, role)?;
      self.amend_combine_method(name, |method| {
         if let Some(list) = records_of(method, LISTS_KEY).nth(place) {
            for (part, value) in parts {
               let value = value.filter(|value| *value != "".into() && !is_usual(part, value));
               set_or_remove(list, part, value);
            }
         }

         Ok(())
      })
   }
}
