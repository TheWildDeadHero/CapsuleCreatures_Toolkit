//! Passives and items as what a creature holds, and the point handlers of every list: passives, items, statuses and
//! weathers keep theirs in the manifests; moves, volatile statuses and side conditions in effect logic.

use super::effect_owners::{handler_code, owner_reference, point_handler};
use super::kinds::Kind;
use super::project::BattleProject;
use super::structure::{listed, moved_place, place_in};
use crate::compilers::battle::pipelines::OwnerList;
use crate::error::Outcome;
use crate::json::{self, Json, repr_text};
use crate::refuse;

/// The lists of what a creature holds.
pub const HOLDER_LISTS: [Kind; 2] = [Kind::Passives, Kind::Items];

/// The key of whether the battle tells when a holder acts.
const ANNOUNCE_KEY: &str = "announce";

/// The key of an entry's point handlers.
const HANDLERS_KEY: &str = "handlers";

/// The code of a new handler.
pub const NEW_CODE: &str = "{ modify by 1; }";

/// What edits of handlers in effect logic are called.
const LOGIC_LABEL: &str = "Point handler";

/// A passive or an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HolderRow {
   /// Its place in the list.
   pub index: usize,
   /// Its name.
   pub name: String,
   /// Whether the battle tells when it acts.
   pub is_announced: bool,
   /// Its point handlers.
   pub handlers: usize,
   /// What names it.
   pub uses: Vec<String>,
}

impl HolderRow {
   /// The row as text.
   pub fn text(&self) -> String {
      format!(
         "{} {}: {}; {} point handler(s); {} use(s)",
         self.index,
         self.name,
         if self.is_announced {
            "announced"
         } else {
            "not announced"
         },
         self.handlers,
         self.uses.len()
      )
   }
}

/// A handler of a point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PointHandler {
   /// The point.
   pub point: String,
   /// The code after it.
   pub code: String,
}

/// The list with a key, among those whose entries handle points.
pub fn handler_list(key: &str) -> Outcome<OwnerList> {
   match OwnerList::ALL.into_iter().find(|list| list.key() == key) {
      Some(list) => Ok(list),
      None => refuse!(
         "unknown list {} (lists with point handlers: {})",
         repr_text(key),
         OwnerList::ALL.map(OwnerList::key).join(", ")
      ),
   }
}

/// Whether a list's handlers are in the manifests.
fn is_in_manifest(list: OwnerList) -> bool {
   OwnerList::WITH_MANIFEST_HANDLERS.contains(&list)
}

/// Whether a point lets a kind of owner handle it: its sources name the kind, alone or after a side.
pub fn takes_source(sources: &Json, kind: &str) -> bool {
   let sources = sources.as_array().into_iter().flatten().filter_map(Json::as_text);
   sources
      .into_iter()
      .any(|source| source.rsplit('.').next() == Some(kind))
}

/// What is wrong with a handler's code.
pub fn handler_problem(list: OwnerList, name: &str, point: &str, code: &str) -> Option<String> {
   point_handler(list.kind(), name, point, code)
      .err()
      .map(|problem| problem.to_string())
}

/// The places of the point handlers among an owner's members.
fn point_places(members: &[Json]) -> Vec<usize> {
   (0..members.len())
      .filter(|index| members[*index].has("point"))
      .collect()
}

/// Checks a handler; with choices, its point has to be one of them.
fn check_handler(
   list: OwnerList,
   name: &str,
   handler: &PointHandler,
   choices: Option<&[String]>,
) -> Outcome<()> {
   let PointHandler { point, code } = handler;

   if point.is_empty() {
      refuse!("a point handler names a point");
   }

   if let Some(choices) = choices
      && !choices.contains(point)
   {
      refuse!(
         "{} is not a point a {} handles (points: {})",
         repr_text(point),
         list.kind(),
         listed(choices)
      );
   }

   if code.trim().is_empty() {
      refuse!("a point handler has code ({{ ... }} after the point)");
   }

   point_handler(list.kind(), name, point, code)?;
   Ok(())
}

impl BattleProject {
   /// The passives or the items.
   pub fn holders(&self, kind: Kind) -> Outcome<Vec<HolderRow>> {
      if !HOLDER_LISTS.contains(&kind) {
         refuse!(
            "unknown holder list {} (lists: {})",
            repr_text(kind.key()),
            HOLDER_LISTS.map(Kind::key).join(", ")
         );
      }

      let entries = self.list(kind.key()).to_vec();
      let row = |(index, entry): (usize, Json)| {
         entry.as_object()?;
         let name = entry.get("name").map_or("None".to_string(), json::plain);
         Some(HolderRow {
            index,
            is_announced: entry.get(ANNOUNCE_KEY) != Some(&Json::Bool(false)),
            handlers: entry.entries(HANDLERS_KEY).len(),
            uses: self.references(kind, &name, None).unwrap_or_default(),
            name,
         })
      };
      Ok(entries.into_iter().enumerate().filter_map(row).collect())
   }

   /// Sets whether the battle tells when a holder acts; telling is the default and left out.
   pub fn set_announced(&self, kind: Kind, name: &str, is_announced: bool) -> Outcome<()> {
      self.change_field(
         kind,
         name,
         ANNOUNCE_KEY,
         (!is_announced).then_some(Json::Bool(false)),
      )
   }

   /// The points a list's entries can handle.
   pub fn point_choices(&self, list: OwnerList) -> Vec<String> {
      let ruleset = self.ruleset().data();
      let points = ruleset
         .get("points")
         .and_then(Json::as_object)
         .into_iter()
         .flatten();
      let handled = points.filter(|(_, point)| {
         point
            .get("sources")
            .is_some_and(|sources| takes_source(sources, list.source()))
      });
      handled.map(|(name, _)| name.clone()).collect()
   }

   fn check_handler_owner(&self, list: OwnerList, name: &str) -> Outcome<()> {
      if !self
         .list(list.key())
         .iter()
         .any(|entry| entry.text("name") == Some(name))
      {
         refuse!("no {} {} in {}", list.kind(), repr_text(name), list.key());
      }

      Ok(())
   }

   /// An entry's point handlers in the manifest, as written.
   fn written_handlers(&self, list: OwnerList, name: &str) -> Outcome<Vec<Json>> {
      let kind = Kind::named(list.key())?;
      Ok(self.entry(kind, name)?.entries(HANDLERS_KEY).to_vec())
   }

   /// An entry's point handlers.
   pub fn point_handlers(&self, list: OwnerList, name: &str) -> Outcome<Vec<PointHandler>> {
      if is_in_manifest(list) {
         let handlers = self.written_handlers(list, name)?;
         let handlers = handlers.iter().filter(|handler| handler.as_object().is_some());
         let text = |handler: &Json, key: &str| handler.text(key).unwrap_or_default().to_string();
         return Ok(handlers
            .map(|handler| PointHandler {
               point: text(handler, "point"),
               code: text(handler, "code"),
            })
            .collect());
      }

      self.check_handler_owner(list, name)?;

      if !self.has_logic(list.kind(), name)? {
         return Ok(Vec::new());
      }

      let owner = self.owner_tree(&owner_reference(list.kind(), name))?;
      let members = owner
         .entries(HANDLERS_KEY)
         .iter()
         .filter(|member| member.has("point"));
      members
         .map(|member| {
            Ok(PointHandler {
               point: member.text("point").unwrap_or_default().to_string(),
               code: handler_code(member)?,
            })
         })
         .collect()
   }

   /// Changes the members of an owner of effect logic; gets them with the places of its point handlers.
   fn change_logic_handlers(
      &self,
      list: OwnerList,
      name: &str,
      is_created: bool,
      change: impl FnOnce(&mut Vec<Json>, &[usize]),
   ) -> Outcome<()> {
      self.check_handler_owner(list, name)?;

      if !self.has_logic(list.kind(), name)? {
         if !is_created {
            refuse!("{name} has no point handlers (no logic block)");
         }

         self.add_owner(list.kind(), name, None, LOGIC_LABEL)?;
      }

      let reference = owner_reference(list.kind(), name);
      let mut owner = self.owner_tree(&reference)?;
      let members = owner.list_or_new(HANDLERS_KEY);
      let places = point_places(members);
      change(members, &places);
      self.set_owner_tree(&reference, &owner, LOGIC_LABEL)
   }

   /// Changes an entry's handlers in the manifest; an empty list goes.
   fn change_written_handlers(
      &self,
      list: OwnerList,
      name: &str,
      change: impl FnOnce(&mut Vec<Json>),
   ) -> Outcome<()> {
      let mut handlers = self.written_handlers(list, name)?;
      change(&mut handlers);
      let value = Some(handlers)
         .filter(|handlers| !handlers.is_empty())
         .map(Json::Array);
      self.change_field(Kind::named(list.key())?, name, HANDLERS_KEY, value)
   }

   /// Adds a point handler to an entry, at a place or at the end. Gives its place. With choices, the point has to be
   /// one of them.
   pub fn add_point_handler(
      &self,
      list: OwnerList,
      name: &str,
      handler: &PointHandler,
      choices: Option<&[String]>,
      index: Option<i64>,
   ) -> Outcome<usize> {
      check_handler(list, name, handler, choices)?;
      let (point, code) = (handler.point.as_str(), handler.code.trim());

      if is_in_manifest(list) {
         let at = place_in(self.written_handlers(list, name)?.len(), index);
         let entry = Json::object([("point", point.into()), ("code", code.into())]);
         self.change_written_handlers(list, name, |handlers| handlers.insert(at, entry))?;
         return Ok(at);
      }

      let member = point_handler(list.kind(), name, point, code)?;
      let mut at = 0;
      self.change_logic_handlers(list, name, true, |members, places| {
         at = place_in(places.len(), index);
         members.insert(places.get(at).copied().unwrap_or(members.len()), member);
      })?;
      Ok(at)
   }

   /// The place of a handler with a number.
   fn handler_place(&self, list: OwnerList, name: &str, index: i64) -> Outcome<usize> {
      let count = if is_in_manifest(list) {
         self.written_handlers(list, name)?.len()
      } else {
         self.point_handlers(list, name)?.len()
      };

      match usize::try_from(index) {
         Ok(index) if index < count => Ok(index),
         _ => refuse!("{name} has no point handler {index}"),
      }
   }

   /// Changes the point or the code of a handler.
   pub fn set_point_handler(
      &self,
      list: OwnerList,
      name: &str,
      index: i64,
      (point, code): (Option<&str>, Option<&str>),
      choices: Option<&[String]>,
   ) -> Outcome<()> {
      let index = self.handler_place(list, name, index)?;
      let now = self.point_handlers(list, name)?;
      let Some(now) = now.get(index) else {
         refuse!("{name} has no point handler {index}");
      };
      let handler = PointHandler {
         point: point.unwrap_or(&now.point).to_string(),
         code: code.unwrap_or(&now.code).to_string(),
      };
      check_handler(list, name, &handler, choices.filter(|_| point.is_some()))?;
      let code = handler.code.trim();

      if is_in_manifest(list) {
         return self.change_written_handlers(list, name, |handlers| {
            handlers[index].set("point", handler.point.as_str());
            handlers[index].set("code", code);
         });
      }

      let member = point_handler(list.kind(), name, &handler.point, code)?;
      self.change_logic_handlers(list, name, false, |members, places| {
         members[places[index]] = member
      })
   }

   /// Removes a handler.
   pub fn remove_point_handler(&self, list: OwnerList, name: &str, index: i64) -> Outcome<()> {
      let index = self.handler_place(list, name, index)?;

      if is_in_manifest(list) {
         return self.change_written_handlers(list, name, |handlers| {
            handlers.remove(index);
         });
      }

      self.change_logic_handlers(list, name, false, |members, places| {
         members.remove(places[index]);
      })
   }

   /// Moves a handler up or down. Tells whether there was room.
   pub fn move_point_handler(
      &self,
      list: OwnerList,
      name: &str,
      index: i64,
      distance: isize,
   ) -> Outcome<bool> {
      let count = if is_in_manifest(list) {
         self.written_handlers(list, name)?.len()
      } else {
         self.point_handlers(list, name)?.len()
      };
      let from = usize::try_from(index).ok().filter(|from| *from < count);
      let Some((from, to)) = from.and_then(|from| Some((from, moved_place(from, distance, count)?))) else {
         return Ok(false);
      };

      if is_in_manifest(list) {
         self.change_written_handlers(list, name, |handlers| handlers.swap(from, to))?;
      } else {
         self.change_logic_handlers(list, name, false, |members, places| {
            members.swap(places[from], places[to])
         })?;
      }

      Ok(true)
   }
}
