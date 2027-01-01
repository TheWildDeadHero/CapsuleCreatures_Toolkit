//! The panel of the storage boxes.

use std::rc::Rc;

use super::named_table::budget_text;
use crate::battle::structure::storage::{
   BoxRow, COUNT_KEY, NEW_COUNT, NEW_SIZE, SIZE_KEY, SaveReport, StorageSection,
};
use crate::compilers::battle::storage::NUMBER_PLACEHOLDER;
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, column, row};
use crate::studio::form::{CellForm, Element, Input, Row};

const NOTE: &str = "A recruit with a full party goes to the storage boxes (the current box first); the script statements \
                    deposit_box, withdraw_box, count_boxed and open_boxes move creatures between the party and the \
                    boxes. Saved games keep every slot: changing the boxes or the record layout makes older saves \
                    another game's.";

const TABLE: &str = "table";
const NAMES: &str = "names";
const NAME_COLUMN: usize = 1;

/// The most slots and boxes offered; the platforms' limits decide.
const MOST: i64 = 4096;

/// The panel.
pub struct StoragePanel {
   desk: Desk,
   /// The saved game with its boxes, and the edits it was measured after.
   report: Option<(Vec<u64>, SaveReport)>,
}

impl StoragePanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
         report: None,
      }
   }

   fn switch(&self, is_stated: bool, count: usize) -> Element {
      let state = if is_stated {
         format!("{count} storage boxes.")
      } else {
         "No storage boxes: a recruit with a full party has no room.".to_string()
      };
      row(
         "switch",
         vec![
            Element::text("state", state),
            Element::button("enable", "Enable", "Give the structure storage boxes").when(!is_stated),
            Element::button("disable", "Disable", "Take the storage boxes out").when(is_stated),
         ],
      )
   }

   fn fields(&self, storage: &StorageSection, is_stated: bool) -> Vec<Element> {
      let number = |value: Option<i64>, usual: i64| value.filter(|value| *value != 0).unwrap_or(usual);
      let count = number(storage.count.as_integer(), NEW_COUNT);
      let size = number(storage.size.as_integer(), NEW_SIZE);
      let pattern = storage.names.as_text();
      let tip = format!("One name for every box, {NUMBER_PLACEHOLDER} the box number");
      let hint = if pattern.is_none() {
         "every box has its own name"
      } else {
         ""
      };
      vec![
         Element::number(COUNT_KEY, "Boxes", count, 1, MOST.max(count)).when(is_stated),
         Element::number(SIZE_KEY, "Slots per box", size, 1, MOST.max(size)).when(is_stated),
         Element::line(NAMES, "Names", pattern.unwrap_or_default())
            .with_tip(tip)
            .with_hint(hint)
            .when(is_stated),
      ]
   }

   fn budget(&self, is_stated: bool) -> Element {
      let project = &self.desk.project;

      match project.storage_budget(&project.targets_or_usual()) {
         _ if !is_stated => Element::text("budget", ""),
         Ok(budget) => budget_text("budget", budget.text, budget.is_over),
         Err(problem) => Element::problem("budget", problem.to_string()),
      }
   }

   fn boxes(&self, rows: Vec<BoxRow>, is_stated: bool) -> Element {
      let columns = [
         ("#", CellForm::Text),
         ("Name", CellForm::Edit),
         ("First slot", CellForm::Text),
         ("Slots", CellForm::Text),
      ];
      let shown = |(index, own): (usize, BoxRow)| {
         let cells = [
            index.to_string(),
            own.name,
            own.first.to_string(),
            own.size.to_string(),
         ];
         Row::new(index.to_string(), cells)
      };
      let rows = rows.into_iter().enumerate().map(shown).collect();
      Element::table(TABLE, "", columns, rows).growing().when(is_stated)
   }
}

impl Panel for StoragePanel {
   fn id(&self) -> &'static str {
      "storage"
   }

   fn title(&self) -> String {
      "Storage".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let revisions = self.desk.revisions();

      if self.report.as_ref().is_none_or(|(known, _)| *known != revisions) {
         let report = self
            .desk
            .project
            .save_report(None)
            .unwrap_or_else(|problem| SaveReport {
               text: problem.to_string(),
               is_over: true,
            });
         self.report = Some((revisions, report));
      }
   }

   fn form(&self) -> Element {
      let project = &self.desk.project;
      let is_stated = project.has_storage();
      let rows = project.box_rows();
      let mut elements = vec![Element::note("note", NOTE), self.switch(is_stated, rows.len())];
      elements.extend(self.fields(&project.storage(), is_stated));
      elements.extend([self.budget(is_stated), self.boxes(rows, is_stated)]);
      let report = self.report.as_ref();
      elements.extend(report.map(|(_, report)| budget_text("save", &report.text, report.is_over)));
      elements.push(self.desk.errors());
      column("storage", elements).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      let storage = self.desk.project.storage();

      match (id, &input) {
         ("enable", _) => {
            self.desk.edit("Enable storage", |project| {
               project.enable_storage(NEW_COUNT, NEW_SIZE)
            });
         }
         ("disable", _) => {
            self
               .desk
               .edit("Disable storage", |project| project.disable_storage());
         }
         (COUNT_KEY | SIZE_KEY, _) => {
            let now = if id == COUNT_KEY {
               &storage.count
            } else {
               &storage.size
            };

            if let Some(value) = input.number().filter(|value| now.as_integer() != Some(*value)) {
               self.desk.edit(&format!("Storage {id}"), |project| {
                  project.set_storage_field(id, value)
               });
            }
         }
         (NAMES, Input::Value(text)) => {
            let text = text.trim();

            if !text.is_empty() && storage.names.as_text() != Some(text) {
               self
                  .desk
                  .edit("Storage names", |project| project.set_box_names(text.into()));
            }
         }
         (TABLE, Input::EditCell(index, NAME_COLUMN, text)) => {
            let names = storage.box_names();
            let now = index
               .parse::<usize>()
               .ok()
               .and_then(|index| Some((index, names.get(index)?)));

            if let Some((index, _)) = now.filter(|(_, now)| *now != text.trim()) {
               self
                  .desk
                  .edit("Rename box", |project| project.rename_box(index as i64, text));
            }
         }
         _ => {}
      }
   }
}
