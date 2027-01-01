//! A list of the entries of a kind with the buttons to add, copy, rename, delete and move them.

use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, column, row};
use crate::battle::{BattleProject, Kind};
use crate::studio::form::{Element, Input, Row};
use crate::studio::page::Answer;

const LIST: &str = "entries";
const NEW: &str = "entry.new";
const COPY: &str = "entry.copy";
const RENAME: &str = "entry.rename";
const DELETE: &str = "entry.delete";
const UP: &str = "entry.up";
const DOWN: &str = "entry.down";
/// The question before a species gets another name.
const RENAME_SPECIES: &str = "entry.rename_species";

const SPECIES_WARNING: &str = "Renaming a species changes its key (species:NAME), so saved creatures of the old name \
                               no longer match it. Rename anyway?";

/// The list of a kind's entries and the chosen one.
pub struct EntryList {
   kind: Kind,
   chosen: Option<String>,
   /// The new name of a species, until the user agrees.
   wanted: String,
}

impl EntryList {
   /// The list of a kind.
   pub fn new(kind: Kind) -> Self {
      Self {
         kind,
         chosen: None,
         wanted: String::new(),
      }
   }

   /// The kind.
   pub fn kind(&self) -> Kind {
      self.kind
   }

   /// The chosen entry's name.
   pub fn chosen(&self) -> Option<&str> {
      self.chosen.as_deref()
   }

   /// Chooses an entry. Tells whether there is one of this name.
   pub fn choose(&mut self, project: &BattleProject, name: &str) -> bool {
      let is_there = project.has_entry(self.kind, name);

      if is_there {
         self.chosen = Some(name.to_string());
      }

      is_there
   }

   /// Chooses the first entry when the chosen one is gone.
   pub fn refresh(&mut self, project: &BattleProject) {
      let is_there = |name: &String| project.has_entry(self.kind, name);

      if !self.chosen.as_ref().is_some_and(is_there) {
         self.chosen = project.names(self.kind).into_iter().next();
      }
   }

   /// The list with its buttons.
   pub fn form(&self, desk: &Desk) -> Element {
      let rows = desk.project.names(self.kind).into_iter();
      let rows = rows.map(|name| Row::new(&name, [&name])).collect();
      let has_chosen = self.chosen.is_some();
      let (up, down) = if self.kind == Kind::Species {
         let tip = "List order only: the compiler sorts species by key";
         (tip, tip)
      } else {
         (
            "Earlier in the list (lower engine index)",
            "Later in the list (higher engine index)",
         )
      };
      let button = |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(has_chosen);
      let first = vec![
         Element::button(NEW, "New", ""),
         button(COPY, "Copy", ""),
         button(RENAME, "Rename...", ""),
      ];
      let second = vec![
         button(DELETE, "Delete", ""),
         button(UP, "Up", up),
         button(DOWN, "Down", down),
      ];
      let title = format!("{} list", desk.project.kind_label(self.kind, false));
      column(
         "entry_list",
         vec![
            Element::text("entries_title", title),
            Element::rows(LIST, self.chosen.as_deref().unwrap_or_default(), rows).growing(),
            row("entry_buttons", first),
            row("entry_moves", second),
         ],
      )
      .wide(LIST_WIDTH)
   }

   /// Takes what the user did with one of its elements. Tells whether it was one.
   pub fn input(&mut self, desk: &mut Desk, id: &str, input: &Input) -> bool {
      let kind = self.kind;
      let word = desk.project.kind_label(kind, false);

      match (id, self.chosen.clone()) {
         (LIST, _) => {
            if let Some(name) = input.text().filter(|name| !name.is_empty()) {
               self.chosen = Some(name.to_string());
            }
         }
         (NEW, _) => desk.ask_name(NEW, &format!("New {word}"), "Name:", ""),
         (COPY, Some(name)) => {
            let label = format!("Copy {word}");
            let copy = desk.edit(&label, |project| {
               project.add_unique_entry(kind, &name, Some(&name))
            });
            self.chosen = copy.or(Some(name));
         }
         (RENAME, Some(name)) => desk.ask_name(RENAME, "Rename", "New name:", &name),
         (DELETE, Some(name)) => {
            let label = format!("Delete {word}");

            if desk
               .edit(&label, |project| project.remove_entry(kind, &name))
               .is_some()
            {
               self.chosen = None;
            }
         }
         (UP | DOWN, Some(name)) => {
            let distance = if id == UP { -1 } else { 1 };
            desk.edit("Move", |project| project.move_entry(kind, &name, distance));
         }
         _ => return id.starts_with("entry."),
      }

      true
   }

   /// Takes the answer to one of its questions. Tells whether it was one.
   pub fn answer(&mut self, desk: &mut Desk, id: &str, answer: &Answer) -> bool {
      match (id, answer.name("name")) {
         (NEW, Some(name)) => {
            let kind = self.kind;
            let label = format!("New {}", desk.project.kind_label(kind, false));

            if desk
               .edit(&label, |project| project.add_entry(kind, name, None))
               .is_some()
            {
               self.chosen = Some(name.to_string());
            }
         }
         (RENAME, Some(name)) if self.chosen() != Some(name) => {
            self.wanted = name.to_string();

            if self.kind == Kind::Species {
               desk.ask_yes(RENAME_SPECIES, "Rename", SPECIES_WARNING);
            } else {
               self.rename(desk);
            }
         }
         (RENAME_SPECIES, _) => {
            if matches!(answer, Answer::Accept(_)) {
               self.rename(desk);
            }
         }
         _ => return id.starts_with("entry."),
      }

      true
   }

   fn rename(&mut self, desk: &mut Desk) {
      let (Some(old), new, kind) = (self.chosen.clone(), std::mem::take(&mut self.wanted), self.kind) else {
         return;
      };
      let rename = |project: &Rc<BattleProject>| project.rename_entry(kind, &old, &new);

      if desk.edit("Rename", rename).is_some() {
         self.chosen = Some(new);
      }
   }
}
