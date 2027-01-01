//! The panel of the passive slots: how many passives a species has, and which of them creatures roll.

use std::rc::Rc;

use super::named_table::{NamedTable, TableAction, budget_text};
use crate::battle::structure::passive_slots::{PassiveSlotRow, passive_slot_limit};
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, column};
use crate::studio::form::{CellForm, Element, Input, Row};
use crate::studio::page::Answer;

const NOTE: &str = "A species names one passive per slot (Content > Species); a party member names the slot its creature \
                    has (Content > Parties). The generation list's passive_selector entry rolls one of the rolled \
                    slots; an unrolled slot is one only data or logic gives (a hidden passive). Type a name to rename \
                    it.";

const TABLE: &str = "table";
const NAME_COLUMN: usize = 1;
const ROLLED_COLUMN: usize = 2;

/// The question for a new slot's name.
const ASK_NAME: &str = "add.name";

/// The question before a change that saved creatures do not follow.
const ASK_ANYWAY: &str = "anyway";

/// The panel.
pub struct PassiveSlotsPanel {
   desk: Desk,
   table: NamedTable,
   /// The change that waits for the user to agree.
   waiting: Option<TableAction>,
}

impl PassiveSlotsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let tips = [
         "Add a slot after the selected one",
         "Remove the selected slot (species' passives in it go; members fall back to the first)",
         "Rename it; members naming it follow",
         "Lower number (species' passives follow)",
         "Higher number (species' passives follow)",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         table: NamedTable::new("passive slot", tips),
         waiting: None,
      }
   }

   fn budget(&self) -> Element {
      let project = &self.desk.project;
      let targets = project.targets_or_usual();
      let count = project.passive_slot_names().len() as i64;
      let found = passive_slot_limit(&targets).and_then(|most| {
         let is_over_role = project
            .highest_passive_selector()
            .is_some_and(|highest| count - 1 > highest);
         Ok((
            project.passive_slot_budget(&targets)?,
            count > most || is_over_role,
         ))
      });
      let (text, is_over) = found.unwrap_or_else(|problem| (problem.to_string(), true));
      budget_text("budget", text, is_over)
   }

   fn slot_table(&self) -> Element {
      let columns = [
         ("#", CellForm::Text),
         ("Name", CellForm::Edit),
         ("Rolled", CellForm::Check),
         ("Species", CellForm::Text),
         ("Members", CellForm::Text),
      ];
      let shown = |(index, row): (usize, PassiveSlotRow)| {
         let cells = [
            index.to_string(),
            row.name.clone(),
            row.is_rolled.to_string(),
            row.species.to_string(),
            row.members.to_string(),
         ];
         Row::new(row.name, cells).with_cell_tip(ROLLED_COLUMN, "the generation list may roll this slot")
      };
      let rows = self.desk.project.passive_slots().into_iter().enumerate();
      Element::table(
         TABLE,
         self.table.chosen_text(),
         columns,
         rows.map(shown).collect(),
      )
      .growing()
   }

   fn used_by(&self) -> String {
      let Some(name) = self.table.chosen() else {
         return String::new();
      };
      let users = self.desk.project.passive_slot_users(name).unwrap_or_default();
      let users = if users.is_empty() {
         "nothing".to_string()
      } else {
         users.join(", ")
      };
      format!("{name} is used by: {users}")
   }

   /// Asks before a change of the numbers saved creatures keep, then makes it.
   fn start(&mut self, action: TableAction) {
      let (what, name, distance) = match &action {
         TableAction::Remove(name) => ("Remove", name, None),
         TableAction::Move(name, distance) => ("Move", name, Some(*distance)),
         _ => return self.act(action),
      };

      match self.desk.project.passive_slot_warning(name, distance) {
         Ok(Some(warning)) => {
            let question = format!("{warning}\n\n{what} it anyway?");
            self
               .desk
               .ask_yes(ASK_ANYWAY, &format!("{what} passive slot"), &question);
            self.waiting = Some(action);
         }
         _ => self.act(action),
      }
   }

   fn act(&mut self, action: TableAction) {
      match action {
         TableAction::Add => {
            self.desk.ask_name(
               ASK_NAME,
               "Add passive slot",
               "Name (a lower-case identifier):",
               "",
            );
         }
         TableAction::Remove(name) => {
            self.desk.edit("Remove passive slot", |project| {
               project.remove_passive_slot(&name)
            });
         }
         TableAction::Rename(old, new) => {
            let renamed = self.desk.edit("Rename passive slot", |project| {
               project.rename_passive_slot(&old, &new)
            });

            if renamed.is_some() {
               self.table.choose(new);
            }
         }
         TableAction::Move(name, distance) => {
            self.desk.edit("Move passive slot", |project| {
               project.move_passive_slot(&name, distance)
            });
         }
      }
   }

   fn add(&mut self, name: &str) {
      let place = self.table.place_after(&self.desk.project.passive_slot_names());
      let added = self.desk.edit("Add passive slot", |project| {
         project.add_passive_slot(name, true, place)
      });

      if added.is_some() {
         self.table.choose(name.trim());
      }
   }
}

impl Panel for PassiveSlotsPanel {
   fn id(&self) -> &'static str {
      "passive_slots"
   }

   fn title(&self) -> String {
      "Passive slots".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.table.follow(&self.desk.project.passive_slot_names());
   }

   fn form(&self) -> Element {
      column(
         "passive_slots",
         vec![
            Element::note("note", NOTE),
            self.budget(),
            self.slot_table(),
            self.table.buttons(),
            Element::text("used", self.used_by()),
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
         (TABLE, Input::EditCell(name, ROLLED_COLUMN, text)) => {
            self.desk.edit("Passive slot rolled", |project| {
               project.set_passive_slot_rolled(name, text == "true")
            });
         }
         _ => {
            if let Some(action) = self.table.input(&mut self.desk, TABLE, id, &input) {
               self.start(action);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if id == ASK_NAME {
         if let Some(name) = answer.value("name") {
            self.add(name);
         }
      } else if id == ASK_ANYWAY {
         let waiting = self.waiting.take();

         if let (Some(action), Answer::Accept(_)) = (waiting, answer) {
            self.act(action);
         }
      } else if let Some(action) = self.table.answer(id, answer) {
         self.act(action);
      }
   }
}
