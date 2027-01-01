//! The panel of the bag's pockets.

use std::rc::Rc;

use super::named_table::{NamedTable, TableAction, budget_text};
use crate::battle::structure::pockets::{NEW_CAPACITY, POCKET_FIELDS, PocketRow};
use crate::compilers::battle::inventory::SORT_RULES;
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, choices, column};
use crate::studio::form::{CellForm, Element, Input, Row};
use crate::studio::page::Answer;

const NOTE: &str = "The bag is the pockets one after another: each holds as many distinct items as its slots, up to its \
                    most of one item each. An item names its pocket on Content > Items (an item without one cannot go \
                    into the bag). Saved games keep their bag by slot: changing the pockets makes older saves another \
                    game's.";

const TABLE: &str = "table";
const NAME_COLUMN: usize = 1;

/// The question for a new pocket's name.
const ASK_NAME: &str = "add.name";

/// The panel.
pub struct PocketsPanel {
   desk: Desk,
   table: NamedTable,
}

impl PocketsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let tips = [
         "Add a pocket after the selected one",
         "Remove the selected pocket (no item names it)",
         "",
         "Earlier in the bag",
         "Later in the bag",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         table: NamedTable::new("pocket", tips).without(&["rename"]),
      }
   }

   fn budget(&self) -> Element {
      let project = &self.desk.project;

      match project.pocket_budget(&project.targets_or_usual()) {
         Ok(budget) => budget_text("budget", budget.text, budget.is_over),
         Err(problem) => Element::problem("budget", problem.to_string()),
      }
   }

   fn pocket_table(&self) -> Element {
      let columns = [
         ("#", CellForm::Text),
         ("Name", CellForm::Edit),
         ("Label", CellForm::Edit),
         ("Slots", CellForm::Edit),
         ("Most of one", CellForm::Edit),
         ("Sort", CellForm::Choice(choices(SORT_RULES))),
         ("First slot", CellForm::Text),
         ("Items", CellForm::Text),
      ];
      let shown = |(index, row): (usize, PocketRow)| {
         let cells = [
            index.to_string(),
            row.name.clone(),
            row.label,
            row.capacity.to_string(),
            row.quantity_max.to_string(),
            row.sort,
            row.first.to_string(),
            row.items.to_string(),
         ];
         Row::new(row.name, cells)
      };
      let rows = self.desk.project.pockets().into_iter().enumerate();
      Element::table(
         TABLE,
         self.table.chosen_text(),
         columns,
         rows.map(shown).collect(),
      )
      .growing()
   }

   fn items(&self) -> String {
      let Some(name) = self.table.chosen() else {
         return String::new();
      };
      let items = self.desk.project.pocket_items(name).unwrap_or_default();
      let items = if items.is_empty() {
         "no item".to_string()
      } else {
         items.join(", ")
      };
      format!("{name} holds: {items}")
   }

   fn act(&mut self, action: TableAction) {
      match action {
         TableAction::Add => {
            self
               .desk
               .ask_name(ASK_NAME, "Add pocket", "Name (a lower-case identifier):", "")
         }
         TableAction::Remove(name) => {
            self
               .desk
               .edit("Remove pocket", |project| project.remove_pocket(&name));
         }
         TableAction::Rename(old, new) => {
            let renamed = self
               .desk
               .edit("Rename pocket", |project| project.rename_pocket(&old, &new));

            if renamed.is_some() {
               self.table.choose(new);
            }
         }
         TableAction::Move(name, distance) => {
            self
               .desk
               .edit("Move pocket", |project| project.move_pocket(&name, distance));
         }
      }
   }

   fn add(&mut self, name: &str) {
      let place = self.table.place_after(&self.desk.project.pocket_names());
      let added = self.desk.edit("Add pocket", |project| {
         project.add_pocket(name, None, NEW_CAPACITY, place)
      });

      if added.is_some() {
         self.table.choose(name.trim());
      }
   }
}

impl Panel for PocketsPanel {
   fn id(&self) -> &'static str {
      "pockets"
   }

   fn title(&self) -> String {
      "Pockets".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.table.follow(&self.desk.project.pocket_names());
   }

   fn form(&self) -> Element {
      column(
         "pockets",
         vec![
            Element::note("note", NOTE),
            self.budget(),
            self.pocket_table(),
            self.table.buttons(),
            Element::text("used", self.items()),
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id, &input) {
         (TABLE, Input::EditCell(name, NAME_COLUMN, text)) => {
            if let Some(action) = NamedTable::renamed(name, text) {
               self.act(action);
            }
         }
         (TABLE, Input::EditCell(name, column, text)) => {
            // The fields follow the name in the table as in the list.
            if let Some(field) = column
               .checked_sub(NAME_COLUMN + 1)
               .and_then(|at| POCKET_FIELDS.get(at))
            {
               self.table.choose(name);
               self.desk.edit(&format!("Pocket {field}"), |project| {
                  project.set_pocket_field(name, field, text.trim().into())
               });
            }
         }
         _ => {
            if let Some(action) = self.table.input(&mut self.desk, TABLE, id, &input) {
               self.act(action);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if id == ASK_NAME {
         if let Some(name) = answer.value("name") {
            self.add(name);
         }
      } else if let Some(action) = self.table.answer(id, answer) {
         self.act(action);
      }
   }
}
