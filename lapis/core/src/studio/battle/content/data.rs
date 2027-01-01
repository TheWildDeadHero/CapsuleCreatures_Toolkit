//! The panel of the lists and records without a panel of their own, edited as JSON.

use std::rc::Rc;

use crate::battle::{Kind as ListKind, with_trait_percents};
use crate::documents::DocumentRef;
use crate::json::Json;
use crate::studio::battle::{BattleSession, Desk, LIST_WIDTH, Panel, choice_of, column, row};
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::json_text::JsonText;
use crate::studio::page::Answer;

/// The sections: the traits, a list, then the records.
const SECTIONS: [&str; 5] = [TRAITS, "rules", "stats", "growth", "monster_layout"];
const TRAITS: &str = "traits";

/// What the ids of the text's elements start with.
const TEXT: &str = "json";

/// The panel.
pub struct DataPanel {
   desk: Desk,
   section: &'static str,
   chosen: usize,
   text: JsonText,
   /// The section and entry the text is of.
   shown: (&'static str, usize),
   problem: Option<String>,
}

impl DataPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::new(session),
         section: TRAITS,
         chosen: 0,
         text: JsonText::default(),
         shown: (TRAITS, 0),
         problem: None,
      }
   }

   fn is_list(&self) -> bool {
      self.section == TRAITS
   }

   fn value(&self) -> Option<Json> {
      if self.is_list() {
         return self.desk.project.list(TRAITS).get(self.chosen).cloned();
      }

      self.desk.project.value(self.section).map(|value| value.clone())
   }

   fn file(&self) -> DocumentRef {
      self.desk.project.part_of(self.section).clone()
   }

   fn trait_word(&self) -> String {
      self.desk.project.kind_label(ListKind::Traits, false)
   }

   fn apply(&mut self, value: Json) {
      let section = self.section;

      if !self.is_list() {
         self.desk.edit(&format!("Edit {section}"), |project| {
            project.amend(section, |data| data.set(section, value));
            Ok(())
         });
         return;
      }

      let Some(old) = self.value() else {
         return;
      };
      let name = value.text("name").map(str::trim).unwrap_or_default().to_string();

      if name.is_empty() {
         self.problem = Some("An entry is an object with a \"name\".".to_string());
         return;
      }

      let mut value = value;
      value.set("name", name.as_str());
      with_trait_percents(&mut value);
      let (at, label) = (self.chosen, format!("Edit {}", self.trait_word()));
      let old = old.text("name").unwrap_or_default().to_string();
      self.desk.edit(&label, |project| {
         if name != old {
            project.rename_entry(ListKind::Traits, &old, &name)?;
         }

         project.amend(TRAITS, |data| data.list_or_new(TRAITS)[at] = value);
         Ok(())
      });
   }
}

impl Panel for DataPanel {
   fn id(&self) -> &'static str {
      "data"
   }

   fn title(&self) -> String {
      "Other data".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn document(&self) -> Option<DocumentRef> {
      Some(self.file())
   }

   fn refresh(&mut self) {
      let count = self.desk.project.list(TRAITS).len();
      self.chosen = self.chosen.min(count.saturating_sub(1));

      if self.shown != (self.section, self.chosen) {
         self.shown = (self.section, self.chosen);
         self.text.discard();
         self.problem = None;
      }

      self.text.show(self.value().unwrap_or_default());
   }

   fn form(&self) -> Element {
      let is_list = self.is_list();
      let names = if is_list {
         self.desk.project.names(ListKind::Traits)
      } else {
         Vec::new()
      };
      let has_chosen = !names.is_empty();
      let rows = names.iter().enumerate();
      let rows = rows.map(|(at, name)| Row::new(at.to_string(), [name])).collect();
      let file = self.file();
      let file = file.path().file_name().unwrap_or_default().to_string_lossy();
      let side = column(
         "side",
         vec![
            choice_of("section", "", self.section, SECTIONS),
            Element::note("file", format!("In {file}")),
            Element::rows("list", self.chosen.to_string(), rows)
               .when(is_list)
               .growing(),
            row(
               "buttons",
               vec![
                  Element::button("new", "New", "").when(is_list),
                  Element::button("delete", "Delete", "").when(has_chosen),
               ],
            ),
         ],
      );
      let text = column(
         "text",
         vec![
            self.text.form(TEXT, "", "", None),
            Element::problem("problem", self.problem.as_deref().unwrap_or_default()),
            self.desk.errors(),
         ],
      );
      Element::group(Kind::Split, "data", vec![side.wide(LIST_WIDTH), text.growing()]).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = input.text().unwrap_or_default();

      match id {
         "section" => {
            let known = SECTIONS.into_iter().find(|known| *known == text);
            self.section = known.unwrap_or(self.section);
         }
         "list" => self.chosen = text.parse().unwrap_or(self.chosen),
         "new" => {
            let title = format!("New {}", self.trait_word());
            self.desk.ask_name("new", &title, "Name:", "");
         }
         "delete" => {
            let label = format!("Delete {}", self.trait_word());
            let name = self
               .desk
               .project
               .names(ListKind::Traits)
               .into_iter()
               .nth(self.chosen);

            if let Some(name) = name {
               self
                  .desk
                  .edit(&label, |project| project.remove_entry(ListKind::Traits, &name));
            }
         }
         _ => {
            let part = id.strip_prefix(TEXT).and_then(|part| part.strip_prefix('.'));
            self.problem = None;

            if let Some(value) = part.and_then(|part| self.text.input(part, &input)) {
               self.apply(value);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if let ("new", Some(name)) = (id, answer.name("name")) {
         let label = format!("New {}", self.trait_word());
         let added = self
            .desk
            .edit(&label, |project| project.add_entry(ListKind::Traits, name, None));

         if added.is_some() {
            self.chosen = self.desk.project.list(TRAITS).len().saturating_sub(1);
         }
      }
   }
}
