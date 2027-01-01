//! What a method takes: its slots and its tables of groups.

use super::{CombinationPanel, tab, text_of};
use crate::battle::structure::combination::{
   AFTERWARDS_KEY, REQUIRES_KEY, ROLE_KEY, cells_of, is_symmetric, items_text, parse_items,
   slot_afterwards_choices, slots_of, tables_of,
};
use crate::compilers::battle::combine::{QUANTITY_KEY, TYPE_KEY, is_item_slot};
use crate::json::Json;
use crate::studio::battle::{cell_choice, choice_of, row};
use crate::studio::form::{CellForm, Element, Input, Row};
use crate::studio::page::Answer;

const SLOTS: &str = "slots";

/// The columns of the slots that can be changed.
const ROLE_COLUMN: usize = 1;
const REQUIRES_COLUMN: usize = 2;
const ITEMS_COLUMN: usize = 3;
const QUANTITY_COLUMN: usize = 4;
const AFTERWARDS_COLUMN: usize = 5;

/// What the columns hold.
const SLOT_TIPS: [&str; 6] = [
   "",
   "The slot's name in expressions (ROLE.level) and in effect logic (input.ROLE)",
   "A condition over the creature given (empty: any creature)",
   "What it takes from the bag: an item, several, or any (empty: a creature)",
   "How many of the item: a number or an expression",
   "What happens to this input",
];

/// The choice for what the method says.
const METHOD_AFTERWARDS: &str = "as the method";

/// The label of every change of a slot.
const SLOT_LABEL: &str = "Combination slot";

const TABLE: &str = "table.which";
const TABLE_KEY: &str = "table.key";
const SYMMETRIC: &str = "table.symmetric";
const ADD_TABLE: &str = "table.add";
const REMOVE_TABLE: &str = "table.remove";
const CELLS: &str = "table.cells";

impl CombinationPanel {
   // -- slots --------------------------------------------------------------------------------------------------------

   pub(super) fn slots_tab(&self, method: &Json) -> Element {
      let columns = [
         ("", CellForm::Text),
         ("Role", CellForm::Edit),
         ("Requires", CellForm::Text),
         ("Items", CellForm::Edit),
         ("Quantity", CellForm::Text),
         ("Afterwards", CellForm::Text),
      ];
      let shown = |(at, slot): (usize, &&Json)| {
         // A key that only the other kind of slot has is shown empty.
         let is_item = is_item_slot(slot);
         let requires = if is_item {
            String::new()
         } else {
            text_of(slot, REQUIRES_KEY)
         };
         let quantity = match slot.get(QUANTITY_KEY) {
            _ if !is_item => String::new(),
            None => 1.to_string(),
            Some(_) => text_of(slot, QUANTITY_KEY),
         };
         let afterwards = slot.text(AFTERWARDS_KEY).unwrap_or(METHOD_AFTERWARDS);
         let offered =
            std::iter::once(METHOD_AFTERWARDS).chain(slot_afterwards_choices(is_item).iter().copied());
         let own_column = if is_item { QUANTITY_COLUMN } else { REQUIRES_COLUMN };
         Row::new(
            at.to_string(),
            [
               format!("input {}", at + 1),
               text_of(slot, ROLE_KEY),
               requires,
               items_text(slot),
               quantity,
               afterwards.to_string(),
            ],
         )
         .with_cell_form(own_column, CellForm::Edit)
         .with_cell_form(AFTERWARDS_COLUMN, cell_choice(afterwards, offered))
      };
      let rows = slots_of(method).iter().enumerate().map(shown).collect();
      let table = Element::table(SLOTS, &self.slot, columns, rows);
      tab(
         "slots.page",
         "Slots",
         vec![table.with_column_tips(SLOT_TIPS).growing()],
      )
   }

   /// Takes a change of a slot. Tells whether it was one.
   pub(super) fn slots_input(&mut self, id: &str, input: &Input) -> bool {
      if id != SLOTS {
         return false;
      }

      match input {
         Input::Value(slot) => self.slot.clone_from(slot),
         Input::EditCell(slot, column, text) => {
            let Ok(slot) = slot.parse::<i64>() else {
               return true;
            };
            let text = text.trim();
            let is_item = self.method.as_ref().is_some_and(|(method, _)| {
               let slots = slots_of(method);
               slots.get(slot as usize).is_some_and(|slot| is_item_slot(slot))
            });
            self.edit_slot(slot, *column, text, is_item);
         }
         _ => {}
      }

      true
   }

   fn edit_slot(&mut self, slot: i64, column: usize, text: &str, is_item: bool) {
      self.desk.touch();

      match column {
         ROLE_COLUMN if !text.is_empty() => self.change(SLOT_LABEL, |project, name| {
            project.set_combine_slot(name, slot, Some(text), None)
         }),
         REQUIRES_COLUMN if !is_item => self.change(SLOT_LABEL, |project, name| {
            project.set_combine_slot(name, slot, None, Some(text))
         }),
         ITEMS_COLUMN => self.change(SLOT_LABEL, |project, name| {
            project.set_combine_slot_item(name, slot, parse_items(text))
         }),
         QUANTITY_COLUMN if is_item => self.change(SLOT_LABEL, |project, name| {
            project.set_combine_slot_quantity(name, slot, text)
         }),
         AFTERWARDS_COLUMN => {
            let afterwards = Some(text).filter(|text| *text != METHOD_AFTERWARDS);
            self.change(SLOT_LABEL, |project, name| {
               project.set_combine_slot_afterwards(name, slot, afterwards)
            })
         }
         _ => false,
      };
   }

   // -- tables -------------------------------------------------------------------------------------------------------

   /// Keeps the chosen table, or chooses the first.
   pub(super) fn follow_table(&mut self) {
      let tables = self.method.as_ref().map(|(_, shown)| shown.tables.clone());
      let tables = tables.unwrap_or_default();

      if self.table.as_ref().is_none_or(|table| !tables.contains(table)) {
         self.table = tables.into_iter().next();
      }
   }

   pub(super) fn tables_tab(&self, method: &Json) -> Element {
      let tables = tables_of(method);
      let own = tables.iter().find(|(name, _)| Some(*name) == self.table.as_ref());
      let table = own.map(|(_, table)| *table);
      let key = table.map(|table| text_of(table, "key")).unwrap_or_default();
      let fields = self.desk.project.species_fields();
      let fields = fields.into_iter().filter(|field| !field.values.is_empty());
      let keys = std::iter::once(TYPE_KEY.to_string()).chain(fields.map(|field| field.name));
      let chosen = self.table.as_deref().unwrap_or_default();
      let is_there = table.is_some();
      let names = tables.iter().map(|(name, _)| (*name).clone());
      let mut elements = vec![row(
         "table.row",
         vec![
            choice_of(TABLE, "Table", chosen, names).when(is_there).growing(),
            choice_of(TABLE_KEY, "key", &key, keys).when(is_there),
            Element::check(SYMMETRIC, "Symmetric", table.is_some_and(is_symmetric)).when(is_there),
            Element::button(ADD_TABLE, "Add...", "A table keyed by the first type"),
            Element::button(
               REMOVE_TABLE,
               "Remove",
               "Remove it (refused while a rule names it)",
            )
            .when(is_there),
         ],
      )];
      elements.extend(table.map(|table| self.cells(table, &key)));
      tab("tables", "Tables", elements)
   }

   /// The groups of a table: the first input's key value down, the second's across.
   fn cells(&self, table: &Json, key: &str) -> Element {
      let values = self.desk.project.table_key_values(key);
      let cells = cells_of(table);
      let is_symmetric = is_symmetric(table);
      let group = |first: &String, second: &String| {
         // The last of several cells for the same pair counts.
         let own = |a: &String, b: &String| cells.iter().rfind(|cell| cell[0] == *a && cell[1] == *b);
         let cell = own(first, second).or_else(|| own(second, first).filter(|_| is_symmetric));
         cell.map(|cell| cell[2].clone()).unwrap_or_default()
      };
      let line = |first: &String| {
         let groups = values.iter().map(|second| group(first, second));
         Row::new(first, std::iter::once(first.clone()).chain(groups))
      };
      let rows = values.iter().map(line).collect();
      let titles = values.iter().map(|value| (value.as_str(), CellForm::Edit));
      let columns = std::iter::once(("", CellForm::Text)).chain(titles);
      Element::table(CELLS, "", columns, rows).growing()
   }

   /// Takes a change of a table. Tells whether it was one.
   pub(super) fn tables_input(&mut self, id: &str, input: &Input) -> bool {
      if id == ADD_TABLE {
         self
            .desk
            .ask_name(ADD_TABLE, "Add table", "Name (lower case):", "");
         return true;
      }

      let Some(table) = self.table.clone() else {
         return false;
      };

      match (id, input) {
         (TABLE, Input::Value(table)) => self.table = Some(table.clone()),
         (TABLE_KEY, Input::Value(key)) => {
            self.change("Combination table", |project, name| {
               project.set_combine_table_key(name, &table, key)
            });
         }
         (SYMMETRIC, _) => {
            let is_symmetric = input.flag();
            self.change("Combination table", |project, name| {
               project.set_combine_table_symmetric(name, &table, is_symmetric)
            });
         }
         (REMOVE_TABLE, _) => {
            self.change("Remove combination table", |project, name| {
               project.remove_combine_table(name, &table)
            });
         }
         (CELLS, Input::EditCell(first, column @ 1.., text)) => {
            self.edit_cell(&table, first, *column, text.trim())
         }
         (CELLS, _) => {}
         _ => return false,
      }

      true
   }

   fn edit_cell(&mut self, table: &str, first: &str, column: usize, text: &str) {
      let form = self.form_of_cells(table);
      let second = form.as_ref().and_then(|form| form.columns.get(column).cloned());
      let now = form
         .iter()
         .flat_map(|form| &form.rows)
         .find(|row| row.key == first);
      let is_same = now
         .and_then(|row| row.cells.get(column))
         .is_some_and(|now| now == text);
      let (Some(second), false) = (second, is_same) else {
         return;
      };
      self.change("Combination cell", |project, name| {
         project.set_combine_cell(name, table, (&first.into(), &second.into()), super::given(text))
      });
   }

   fn form_of_cells(&self, table: &str) -> Option<Element> {
      let (method, _) = self.method.as_ref()?;
      let tables = tables_of(method);
      let (_, table) = tables.into_iter().find(|(name, _)| *name == table)?;
      Some(self.cells(table, &text_of(table, "key")))
   }

   /// Takes the name of a new table. Tells whether it was one.
   pub(super) fn slots_answer(&mut self, id: &str, answer: &Answer) -> bool {
      if id != ADD_TABLE {
         return false;
      }

      let table = answer.value("name").unwrap_or_default().trim().to_string();
      let is_added = self.change("Add combination table", |project, name| {
         project.add_combine_table(name, &table, TYPE_KEY)
      });

      if is_added {
         self.table = Some(table);
      }

      true
   }
}
