//! What a combination's result keeps of its inputs: moves, and the elements of other roles.

use std::collections::HashSet;

use indexmap::IndexMap;

use super::results::choice;
use super::scope::{CombineScope, ExpressionKind};
use super::{ANY_INPUT, CHOOSERS, MAX_LABEL_CHARS, MOVE_SOURCES, MethodCompiler, NO_EXPRESSION};
use crate::compilers::battle::common::{check_keys, flag_or, integer_or, joined, name_of, part, position};
use crate::compilers::battle::field::is_text_up_to;
use crate::compilers::battle::layout::is_per_stat;
use crate::compilers::battle::layout::{Layout, per_stat_roles};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// Most sources of moves.
pub const MAX_SOURCES: usize = 4;

/// Most moves or entries a player chooses from.
pub const MAX_CANDIDATES: i64 = 16;

/// The key of the slot a source or list reads.
pub const FROM_KEY: &str = "from";

/// Most lists of a method.
pub const MAX_LISTS: usize = 4;

/// Fewest elements of a list's role.
const MIN_LIST_ELEMENTS: i64 = 2;

/// Most elements of a list's role.
pub const MAX_LIST_ELEMENTS: i64 = 16;

/// Widest element of a list's role.
pub const MAX_LIST_BITS: i64 = 16;

/// What the elements of a list are: values, or places with an amount each.
pub const LIST_ENTRIES: [&str; 2] = ["values", PLACES];

/// Places with an amount each.
pub const PLACES: &str = "places";

/// What the entries of a list are called by.
pub const LIST_NAMES: [&str; 7] = [
   "numbers", OWN_NAMES, "moves", "passives", "items", "species", "types",
];

/// Names the list gives itself.
pub const OWN_NAMES: &str = "texts";

/// Most names of a list.
pub const MAX_LIST_NAMES: usize = 64;

/// No role with amounts.
const NO_ROLE: i64 = 0xFF;

/// The keys of the moves of a method.
const MOVES_KEYS: [&str; 5] = ["sources", "limit", "chooser", "fill", "push"];

/// The keys of a source of moves.
const SOURCE_KEYS: [&str; 5] = ["kind", "limit", "on", "all", FROM_KEY];

/// The keys of a list.
const LIST_KEYS: [&str; 9] = [
   "role", "entries", "amounts", FROM_KEY, "limit", "chooser", "fill", "amount", "names",
];

/// The roles a list can keep, with their elements.
pub fn list_roles(layout: &Layout) -> IndexMap<String, i64> {
   let own = layout.custom.iter().map(|role| role.name.as_str());
   let names: Vec<&str> = per_stat_roles().map(|name| name as &str).chain(own).collect();
   let mut roles = IndexMap::new();

   for name in names {
      if let Some(role) = layout.role(name)
         && (MIN_LIST_ELEMENTS..=MAX_LIST_ELEMENTS).contains(&role.count)
         && role.width <= MAX_LIST_BITS
      {
         roles.insert(name.to_string(), role.count);
      }
   }

   roles
}

/// The roles of a list.
struct ListRoles<'a> {
   role: &'a str,
   id: i64,
   count: i64,
   by_place: bool,
   amounts: Option<(&'a str, i64)>,
}

fn read_roles<'a>(source: &'a Json, layout: &Layout, at: &str) -> Outcome<ListRoles<'a>> {
   let counts = list_roles(layout);
   let role = source.text("role").unwrap_or_default();
   let (Some(&count), Some(shape)) = (counts.get(role), layout.role(role)) else {
      refuse!(
         "{at}.role: a stored per-stat or custom role of {MIN_LIST_ELEMENTS} to {MAX_LIST_ELEMENTS} elements of at \
          most {MAX_LIST_BITS} bits ({})",
         joined(counts.keys(), "the layout has none")
      );
   };
   let is_custom = layout.is_custom(role);
   let entries = match source.get("entries") {
      None => Some(usize::from(!is_custom)),
      given => position(&LIST_ENTRIES, given),
   };
   let Some(entries) = entries.filter(|entries| is_custom || LIST_ENTRIES[*entries] == PLACES) else {
      refuse!(
         "{at}.entries: one of {} (a per-stat role: {PLACES})",
         LIST_ENTRIES.join(", ")
      );
   };
   let by_place = LIST_ENTRIES[entries] == PLACES;
   let mut roles = ListRoles {
      role,
      id: shape.id,
      count,
      by_place,
      amounts: None,
   };
   let amounts = part(source, "amounts");

   if amounts.is_null() {
      return Ok(roles);
   }

   if by_place {
      refuse!("{at}.amounts: the places are amounts themselves; only a list of values has amounts beside it");
   }

   let name = amounts.as_text().unwrap_or_default();

   if name == role || !layout.is_custom(name) || counts.get(name) != Some(&count) {
      refuse!("{at}.amounts: another custom role of {count} elements");
   }

   roles.amounts = layout.role(name).map(|shape| (name, shape.id));
   Ok(roles)
}

impl MethodCompiler<'_> {
   /// The slots that take a record: their places by role.
   fn places(&self) -> IndexMap<&str, i64> {
      let slots = self.record.roles.iter().zip(&self.record.records);
      slots
         .filter_map(|(role, place)| Some((*role, (*place)? as i64)))
         .collect()
   }

   /// Compiles which moves the result knows.
   pub(super) fn moves(&self, source: Option<&Json>, at: &str) -> Outcome<Json> {
      let empty = Json::Object(Default::default());
      let source = source.filter(|source| !source.is_null()).unwrap_or(&empty);
      check_keys(source, &MOVES_KEYS, at)?;
      let given = source.get("sources").map_or(Some(&[][..]), |given| {
         given
            .as_array()
            .map(Vec::as_slice)
            .filter(|given| given.len() <= MAX_SOURCES)
      });
      let Some(given) = given else {
         refuse!("{at}.sources: a list of at most {MAX_SOURCES} sources");
      };
      let mut sources: Vec<Json> = Vec::new();

      for (index, entry) in given.iter().enumerate() {
         let place = format!("{at}.sources[{index}]");
         let made = self.move_source(entry, &sources, &place)?;
         sources.push(made);
      }

      let slots = self.source.layout.move_slots;
      let limit = integer_or(source, "limit", slots, (1, slots), &format!("{at}.limit"))?;
      let chooser = choice(source, "chooser", &CHOOSERS, at)?;
      let flag = |key: &str, missing: bool| source.get(key).map_or(Some(missing), Json::as_bool);
      let (Some(fill), Some(push)) = (flag("fill", true), flag("push", false)) else {
         refuse!("{at}: fill / push are true or false");
      };
      Ok(Json::object([
         ("sources", Json::Array(sources)),
         ("limit", limit.into()),
         ("chooser", chooser.into()),
         ("fill", fill.into()),
         ("push", push.into()),
      ]))
   }

   fn move_source(&self, entry: &Json, earlier: &[Json], at: &str) -> Outcome<Json> {
      check_keys(entry, &SOURCE_KEYS, at)?;
      let kind = position(&MOVE_SOURCES, entry.get("kind")).map(|index| MOVE_SOURCES[index]);
      let kind = kind.filter(|kind| !earlier.iter().any(|other| other.text("kind") == Some(kind)));
      let Some(kind) = kind else {
         refuse!("{at}.kind: one of {} (each once)", MOVE_SOURCES.join(", "));
      };
      let limit = integer_or(entry, "limit", 0, (0, MAX_CANDIDATES), &format!("{at}.limit"))?;
      let flag = |key: &str, missing: bool| entry.get(key).map_or(Some(missing), Json::as_bool);
      let (Some(is_on), Some(takes_all)) = (flag("on", true), flag("all", false)) else {
         refuse!("{at}: on / all are true or false");
      };

      if takes_all && kind != "combine_moves" {
         refuse!("{at}.all: only combine_moves takes the whole list");
      }

      let role = part(entry, FROM_KEY);
      let places = self.places();
      let slot = role.as_text().and_then(|role| places.get(role));

      if !role.is_null() && slot.is_none() {
         refuse!(
            "{at}.{FROM_KEY}: a slot role of the method ({})",
            joined(places.keys(), "none")
         );
      }

      if slot.is_some() && takes_all {
         refuse!("{at}: all takes the whole list; {FROM_KEY} reads one input's moves (not both)");
      }

      Ok(Json::object([
         ("kind", kind.into()),
         ("limit", limit.into()),
         ("on", is_on.into()),
         ("all", takes_all.into()),
         ("from", role.clone()),
         ("from_slot", slot.copied().unwrap_or(ANY_INPUT).into()),
      ]))
   }

   /// What the entries of a list are called: the kind of names, the names and their codes.
   fn list_names(
      &self,
      source: &Json,
      roles: &ListRoles<'_>,
      at: &str,
   ) -> Outcome<(&'static str, Json, Json)> {
      let none = || Json::Array(Vec::new());

      if source.is_null() {
         let stats = self.source.stats;

         if !is_per_stat(roles.role) || stats.is_empty() {
            return Ok((LIST_NAMES[0], none(), none()));
         }

         let labels = stats.iter().map(|stat| part(stat, "label").clone());
         return Ok((
            OWN_NAMES,
            Json::array(stats.iter().map(name_of)),
            Json::array(labels),
         ));
      }

      let kind = position(&LIST_NAMES, Some(source)).map(|index| LIST_NAMES[index]);

      if let Some(kind) = kind.filter(|kind| *kind != OWN_NAMES) {
         return Ok((kind, none(), none()));
      }

      let Some(names) = source.as_array().filter(|names| {
         (1..=MAX_LIST_NAMES).contains(&names.len())
            && names.iter().all(|name| is_text_up_to(name, MAX_LABEL_CHARS))
      }) else {
         let kinds = LIST_NAMES.into_iter().filter(|kind| *kind != OWN_NAMES);
         refuse!(
            "{at}: one of {}, or a list of 1 to {MAX_LIST_NAMES} texts of at most {MAX_LABEL_CHARS} characters",
            joined(kinds, "")
         );
      };

      if roles.by_place && names.len() as i64 != roles.count {
         refuse!("{at}: a name for each of the {} places", roles.count);
      }

      let codes = names
         .iter()
         .enumerate()
         .map(|(index, name)| self.source.texts.text(name, &format!("{at}[{index}]")))
         .collect::<Outcome<Vec<Json>>>()?;
      Ok((OWN_NAMES, source.clone(), Json::Array(codes)))
   }

   /// Compiles which elements of other roles the result keeps.
   pub(super) fn lists(
      &mut self,
      source: Option<&Json>,
      scope: &mut CombineScope,
      at: &str,
   ) -> Outcome<Vec<Json>> {
      let source = match source {
         None | Some(Json::Null) => &[][..],
         Some(Json::Array(lists)) if lists.len() <= MAX_LISTS => lists,
         _ => refuse!("{at}: a list of at most {MAX_LISTS} lists"),
      };
      let mut lists = Vec::new();
      let mut used: HashSet<&str> = HashSet::new();

      for (index, entry) in source.iter().enumerate() {
         let at = format!("{at}[{index}]");
         check_keys(entry, &LIST_KEYS, &at)?;
         let layout = self.source.layout;
         let roles = read_roles(entry, layout, &at)?;
         let mut own = vec![roles.role];
         own.extend(roles.amounts.map(|(name, _)| name));
         let mut twice: Vec<&str> = own.iter().copied().filter(|name| used.contains(name)).collect();
         twice.sort_unstable();

         if !twice.is_empty() {
            refuse!(
               "{at}: {} is in another list of the method already",
               twice.join(", ")
            );
         }

         used.extend(own);
         let role_highest = layout.highest_value(roles.role);
         let highest = match roles.amounts {
            _ if roles.by_place => role_highest,
            Some((name, _)) => layout.highest_value(name),
            None => 1,
         };
         let from = part(entry, FROM_KEY);
         let places = self.places();
         let slot = from.as_text().and_then(|role| places.get(role)).copied();

         if !from.is_null() && slot.is_none() {
            refuse!(
               "{at}.{FROM_KEY}: a slot role of the method that takes a record ({})",
               joined(places.keys(), "none")
            );
         }

         let chooser = choice(entry, "chooser", &CHOOSERS, &at)?;
         let fill = flag_or(entry, "fill", true, &at)?;
         let mut amount = NO_EXPRESSION;

         if let Some(text) = entry.given("amount") {
            let values = if roles.by_place {
               (0, roles.count - 1)
            } else {
               (1, role_highest)
            };
            scope.set_entry(values, highest)?;
            let owner = format!("{} {} amount", self.record.name, roles.role);
            let place = format!("{at}.amount");
            amount = scope.compile(text, ExpressionKind::Entry, self.expressions, &owner, &place)?;
         }

         let (kind, names, codes) = self.list_names(part(entry, "names"), &roles, &format!("{at}.names"))?;
         let count = roles.count;
         let limit = integer_or(entry, "limit", count, (1, count), &format!("{at}.limit"))?;
         lists.push(Json::object([
            ("role", roles.role.into()),
            ("rid", roles.id.into()),
            ("count", count.into()),
            ("entries", LIST_ENTRIES[usize::from(roles.by_place)].into()),
            ("amounts", part(entry, "amounts").clone()),
            ("amounts_rid", roles.amounts.map_or(NO_ROLE, |own| own.1).into()),
            ("top", highest.into()),
            ("from", from.clone()),
            ("from_slot", slot.unwrap_or(ANY_INPUT).into()),
            ("limit", limit.into()),
            ("chooser", chooser.into()),
            ("fill", fill.into()),
            ("amount", amount.into()),
            ("name_kind", kind.into()),
            ("names", names),
            ("codes", codes),
         ]));
      }

      Ok(lists)
   }
}
