//! The owners of effect logic as a tree, by kind or by source, with filters.

use std::collections::HashSet;

use crate::battle::BattleProject;
use crate::battle::effect_catalog::hook_catalog;
use crate::battle::effect_handlers::OwnerMembers;
use crate::battle::effect_owners::{OwnerRow, owner_kinds, owner_list, owner_reference};
use crate::json::Json;
use crate::studio::battle::choice_of;
use crate::studio::form::{CellForm, Element, Input, Row, Tone};

const GROUPING: &str = "grouping";
const HAS_LOGIC: &str = "has_logic";
const USES_HOOK: &str = "uses_hook";

/// The tree's element.
pub const OWNERS: &str = "owners";

const BY_KIND: &str = "kind";
const BY_FILE: &str = "file";

/// The filter that lets every owner through.
const ANY_HOOK: &str = "(any hook)";

/// The group of the entries without logic, by source.
const NO_LOGIC: &str = "(no logic)";

/// Starts the key of a group.
const GROUP: &str = "group/";

/// What the kinds of owners are called.
const TITLES: [(&str, &str); 9] = [
   ("move", "Moves"),
   ("passive", "Passives"),
   ("item", "Items"),
   ("status", "Statuses"),
   ("weather", "Weathers"),
   ("volatile", "Volatiles"),
   ("side_condition", "Side conditions"),
   ("field_condition", "Field conditions"),
   ("global", "Global rules"),
];

/// An owner, or an entry that could be one.
struct Entry {
   kind: String,
   name: String,
   /// Its source; nothing without logic.
   file: Option<String>,
   handlers: usize,
}

/// The tree with its filters.
pub struct OwnerTree {
   is_by_file: bool,
   only_with_logic: bool,
   hook: String,
   hooks: Vec<String>,
   /// The owners of the last state that could be read.
   pub owners: Vec<OwnerRow>,
   members: Vec<OwnerMembers>,
   /// The names of the entries of every kind, and the sources.
   entries: Vec<(&'static str, Vec<String>)>,
   files: Vec<String>,
   closed: HashSet<String>,
}

impl Default for OwnerTree {
   fn default() -> Self {
      Self {
         is_by_file: false,
         only_with_logic: true,
         hook: ANY_HOOK.to_string(),
         hooks: Vec::new(),
         owners: Vec::new(),
         members: Vec::new(),
         entries: Vec::new(),
         files: Vec::new(),
         closed: HashSet::new(),
      }
   }
}

fn title_of(kind: &str) -> &str {
   let found = TITLES.iter().find(|(own, _)| *own == kind);
   found.map_or(kind, |(_, title)| title)
}

impl OwnerTree {
   /// Follows the battle data. Tells whether every source can be read; otherwise the owners stay as they were.
   pub fn follow(&mut self, project: &BattleProject) -> bool {
      let read = project.logic_owners(None);
      let is_read = read.is_ok();
      self.owners = read.unwrap_or_else(|_| std::mem::take(&mut self.owners));
      self.members = project.logic_member_names().unwrap_or_default();
      self.files = project.effects().keys().cloned().collect();
      let names = |list: &str| {
         let entries = project.list(list);
         let names = entries.iter().filter_map(|entry: &Json| entry.text("name"));
         names.map(str::to_string).collect()
      };
      let kinds = owner_kinds().into_iter();
      self.entries = kinds
         .filter_map(|kind| Some((kind, names(owner_list(kind)?))))
         .collect();
      let hooks = hook_catalog(None).unwrap_or_default().into_iter();
      let points = project.point_catalog().into_iter().map(|point| point.name);
      self.hooks = vec![ANY_HOOK.to_string()];

      for name in hooks.map(|hook| hook.name.to_string()).chain(points) {
         if !self.hooks.contains(&name) {
            self.hooks.push(name);
         }
      }

      if !self.hooks.contains(&self.hook) {
         self.hook = ANY_HOOK.to_string();
      }

      is_read
   }

   /// An owner's row.
   pub fn owner(&self, kind: &str, name: &str) -> Option<&OwnerRow> {
      self
         .owners
         .iter()
         .find(|row| row.kind == kind && row.name == name)
   }

   /// Whether the battle has an entry an owner would be for.
   fn has_entry(&self, kind: &str, name: &str) -> bool {
      let found = self.entries.iter().find(|(own, _)| *own == kind);
      found.is_some_and(|(_, names)| names.iter().any(|own| own == name))
   }

   /// Makes sure an owner is shown, changing the filters when they hide it. Tells whether there is such an owner.
   pub fn reveal(&mut self, kind: &str, name: &str) -> bool {
      let has_logic = self.owner(kind, name).is_some();

      if !has_logic && !self.has_entry(kind, name) {
         return false;
      }

      if !has_logic {
         self.only_with_logic = false;
      }

      if !self
         .entries_shown()
         .iter()
         .any(|own| own.kind == kind && own.name == name)
      {
         self.hook = ANY_HOOK.to_string();
      }

      self.closed.clear();
      true
   }

   fn entries_shown(&self) -> Vec<Entry> {
      let is_any = self.hook == ANY_HOOK;
      let uses = |row: &&OwnerRow| {
         let mut members = self.members.iter();
         is_any
            || members.any(|((kind, name), hooks)| {
               (kind, name) == (&row.kind, &row.name) && hooks.contains(&self.hook)
            })
      };
      let mut entries: Vec<Entry> = self
         .owners
         .iter()
         .filter(uses)
         .map(|row| Entry {
            kind: row.kind.clone(),
            name: row.name.clone(),
            file: Some(row.file.clone()),
            handlers: row.handlers,
         })
         .collect();

      if !self.only_with_logic && is_any {
         let known: HashSet<(&str, &str)> = self
            .owners
            .iter()
            .map(|row| (row.kind.as_str(), row.name.as_str()))
            .collect();
         let all = self.entries.iter().flat_map(|(kind, names)| {
            let names = names
               .iter()
               .filter(|name| !known.contains(&(*kind, name.as_str())));
            names.map(|name| Entry {
               kind: kind.to_string(),
               name: name.clone(),
               file: None,
               handlers: 0,
            })
         });
         entries.extend(all.collect::<Vec<_>>());
      }

      entries
   }

   fn rows(&self) -> Vec<Row> {
      let entries = self.entries_shown();
      let groups: Vec<String> = if self.is_by_file {
         self.files.iter().cloned().chain([NO_LOGIC.to_string()]).collect()
      } else {
         owner_kinds().into_iter().map(str::to_string).collect()
      };
      let group_of = |entry: &Entry| {
         if self.is_by_file {
            entry.file.clone().unwrap_or(NO_LOGIC.to_string())
         } else {
            entry.kind.clone()
         }
      };
      let mut rows = Vec::new();

      for group in groups {
         let own: Vec<&Entry> = entries.iter().filter(|entry| group_of(entry) == group).collect();

         if group == NO_LOGIC && own.is_empty() {
            continue;
         }

         let key = format!("{GROUP}{group}");
         let title = if self.is_by_file { &group } else { title_of(&group) };
         let is_open = !self.closed.contains(&key);
         rows.push(Row::new(key, [title.to_string(), own.len().to_string()]).grouping(is_open));
         rows.extend(own.into_iter().map(|entry| self.row(entry)));
      }

      rows
   }

   fn row(&self, entry: &Entry) -> Row {
      let text = if self.is_by_file {
         format!("{} {}", entry.kind, entry.name)
      } else {
         entry.name.clone()
      };
      let key = owner_reference(&entry.kind, &entry.name);

      match &entry.file {
         Some(file) => Row::new(key, [text, entry.handlers.to_string()])
            .below(1)
            .with_tip(file),
         None => Row::new(key, [text, String::new()])
            .below(1)
            .toned(Tone::Faint)
            .with_tip("no logic yet (Add logic)"),
      }
   }

   /// The filters and the tree.
   pub fn form(&self, chosen: &str) -> Vec<Element> {
      let grouping = if self.is_by_file { BY_FILE } else { BY_KIND };
      let groupings = [(BY_KIND, "By kind"), (BY_FILE, "By source file")];
      let columns = ["Owner", "Handlers"].map(|title| (title, CellForm::Text));
      vec![
         Element::choice(GROUPING, "", grouping, groupings),
         Element::check(HAS_LOGIC, "Has logic", self.only_with_logic)
            .with_tip("Off: every entry of the battle data; the ones without logic are grey"),
         choice_of(USES_HOOK, "", &self.hook, &self.hooks)
            .with_tip("Only owners with a handler on this hook, phase or point"),
         Element::table(OWNERS, chosen, columns, self.rows()).growing(),
      ]
   }

   /// Takes what the user did with a filter or a group. Tells whether it was one.
   pub fn input(&mut self, id: &str, input: &Input) -> bool {
      match (id, input) {
         (GROUPING, Input::Value(grouping)) => self.is_by_file = grouping == BY_FILE,
         (HAS_LOGIC, _) => self.only_with_logic = input.flag(),
         (USES_HOOK, Input::Value(hook)) => self.hook = hook.clone(),
         (OWNERS, Input::OpenRow(key, is_open)) => {
            if *is_open {
               self.closed.remove(key);
            } else {
               self.closed.insert(key.clone());
            }
         }
         _ => return false,
      }

      true
   }
}
