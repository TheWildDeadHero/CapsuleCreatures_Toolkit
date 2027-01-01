//! The panel of the stats: their names, formulas and switches, with how many each platform takes.

use std::rc::Rc;

use super::named_table::{NamedTable, RENAME, TableAction};
use crate::battle::blank::NEW_BASE_STAT;
use crate::battle::formulas::stat_formulas;
use crate::battle::structure::stats::{FLAGS, NewStat, STATS_KEY, StatRow};
use crate::json::{Json, plain};
use crate::studio::battle::parts::{BudgetRow, budget_bars_saying};
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, choices, column};
use crate::studio::form::{CellForm, Element, Input, Row, Tone};
use crate::studio::page::Answer;

const NOTE: &str = "A stat's position is its record and engine index. Exactly one stat is the pool (hit points) and one \
                    the order stat (turn order, escape); at most one is the odds stat (the effect_odds pipeline's \
                    user_stat / target_stat). A renamed stat keeps its old name as its transfer key, so creatures moved \
                    between games still match. Stage gives the stat a stage (its range and table: Structure > Stages).";

const TABLE: &str = "table";

/// The question for a new stat's name.
const ASK_NAME: &str = "add.name";

/// The fields of the columns that can be changed, in the table's order. The last column is the stage's place.
const FIELDS: [&str; 10] = [
   "name", "label", "short", "formula", FLAGS[0], FLAGS[1], FLAGS[2], FLAGS[3], FLAGS[4], "transfer",
];

const TRANSFER_COLUMN: usize = FIELDS.len() - 1;

/// The panel.
pub struct StatsPanel {
   desk: Desk,
   table: NamedTable,
}

impl StatsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let tips = [
         "Add a stat after the selected one (every species gets a base value for it)",
         "Remove the selected stat and its base values",
         "Rename the selected stat and what names it",
         "Earlier in the record (lower engine index)",
         "Later in the record (higher engine index)",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         table: NamedTable::new("stat", tips),
      }
   }

   fn names(&self) -> Vec<String> {
      let rows = self.desk.project.stat_rows();
      rows.into_iter().map(|row| row.name).collect()
   }

   fn budget(&self, count: usize) -> Vec<Element> {
      let project = &self.desk.project;
      let targets = project.targets_or_usual();
      let budget = project.stat_budget(&targets).unwrap_or_default().into_iter();
      let bars: Vec<BudgetRow> = budget
         .map(|(target, most)| BudgetRow {
            label: target.to_uppercase(),
            used: count as i64,
            most,
            note: format!("{count} stats; the engine takes at most {most} on {target}"),
         })
         .collect();
      let mut problems = project.stat_limit_problems(&targets).unwrap_or_default();
      problems.extend(project.targets().err().map(|problem| problem.to_string()));
      let title = format!("{} per target:", self.desk.words("stat"));
      let bars = budget_bars_saying("budget", &bars, |bar| {
         format!("{}/{} {}", bar.used, bar.most, bar.label)
      });
      let mut elements = vec![Element::text("budget.title", title), bars];

      if !problems.is_empty() {
         elements.push(Element::problem("limits", problems.join("\n")));
      }

      elements
   }

   fn stat_table(&self, rows: &[StatRow]) -> Element {
      let formulas = stat_formulas(&self.desk.project.ruleset().data());
      let mut columns = vec![
         ("Name", CellForm::Edit),
         ("Label", CellForm::Edit),
         ("Short", CellForm::Edit),
         ("Formula", CellForm::Choice(choices(formulas))),
      ];
      columns.extend(["Pool", "Order", "Odds", "Stage", "Trait"].map(|title| (title, CellForm::Check)));
      columns.extend([("Transfer key", CellForm::Edit), ("Stage #", CellForm::Text)]);
      let shown = |row: &StatRow| {
         let mut cells = vec![
            row.name.clone(),
            plain(&row.label),
            row.short.clone().unwrap_or_default(),
            row.formula.clone().unwrap_or("None".to_string()),
         ];
         cells.extend(FLAGS.map(|flag| row.has(flag).to_string()));
         cells.push(row.transfer.clone());
         cells.push(row.stage.map_or(String::new(), |stage| stage.to_string()));
         let line = Row::new(&row.name, cells);

         if row.transfer == row.name {
            line
               .with_cell_tip(TRANSFER_COLUMN, "The default: the stat's name")
               .with_cell_tone(TRANSFER_COLUMN, Tone::Faint)
         } else {
            line
         }
      };
      let rows = rows.iter().map(shown).collect();
      Element::table(TABLE, self.table.chosen_text(), columns, rows).growing()
   }

   fn set(&mut self, row: &StatRow, field: &str, value: Json) {
      let project = &self.desk.project;
      let now = match field {
         "label" => row.label.clone(),
         "short" => row.short.clone().into(),
         "formula" => row.formula.clone().into(),
         // The table shows the name where the stat gives no key.
         "transfer" => {
            let stats = project.list(STATS_KEY);
            let own = stats.iter().find(|stat| stat.text("name") == Some(&row.name));
            own.and_then(|stat| stat.get(field)).cloned().unwrap_or_default()
         }
         flag => row.has(flag).into(),
      };

      if now != value {
         self.desk.edit(&format!("Stat {field}"), |project| {
            project.set_stat(&row.name, field, &value)
         });
      }
   }

   fn change_cell(&mut self, name: &str, column: usize, text: &str) {
      let rows = self.desk.project.stat_rows();
      let (Some(row), Some(field)) = (rows.iter().find(|row| row.name == name), FIELDS.get(column)) else {
         return;
      };
      let text = text.trim();

      match *field {
         "name" => {
            if let Some(action) = NamedTable::renamed(name, text) {
               self.act(action);
            }
         }
         "label" if text.is_empty() => self.desk.say("A label can't be empty."),
         flag if FLAGS.contains(&flag) => self.set(row, flag, (text == "true").into()),
         field => {
            let value = Some(text).filter(|text| !text.is_empty());
            self.set(row, field, value.map(str::to_string).into());
         }
      }
   }

   fn titled(&self, what: &str) -> String {
      format!("{what} {}", self.desk.word("stat"))
   }

   fn act(&mut self, action: TableAction) {
      match action {
         TableAction::Add => {
            let title = self.titled("Add");
            self.desk.ask_name(ASK_NAME, &title, "Name (lower-case):", "");
         }
         TableAction::Remove(name) => {
            let title = self.titled("Remove");
            self.desk.edit(&title, |project| project.remove_stat(&name));
         }
         TableAction::Rename(old, new) => {
            let title = self.titled("Rename");

            if self
               .desk
               .edit(&title, |project| project.rename_stat(&old, &new))
               .is_some()
            {
               self.table.choose(new);
            }
         }
         TableAction::Move(name, distance) => {
            let title = self.titled("Move");
            self
               .desk
               .edit(&title, |project| project.move_stat(&name, distance));
         }
      }
   }

   fn add(&mut self, name: &str) {
      let new = NewStat {
         name,
         index: self.table.place_after(&self.names()),
         base: NEW_BASE_STAT,
         ..NewStat::default()
      };
      let title = self.titled("Add");
      let added = self.desk.edit(&title, |project| {
         project.add_stat(&new, &project.targets_or_usual())
      });

      if added.is_some() {
         self.table.choose(name);
      }
   }
}

impl Panel for StatsPanel {
   fn id(&self) -> &'static str {
      "stats"
   }

   fn title(&self) -> String {
      "Stats".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let names = self.names();
      self.table.follow(&names);
   }

   fn form(&self) -> Element {
      let rows = self.desk.project.stat_rows();
      let mut elements = vec![Element::note("note", NOTE)];
      elements.extend(self.budget(rows.len()));
      elements.extend([self.stat_table(&rows), self.table.buttons(), self.desk.errors()]);
      column("stats", elements).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      if let (TABLE, Input::EditCell(name, column, text)) = (id, &input) {
         self.change_cell(name, *column, text);
      } else if let (RENAME, Some(name)) = (id, self.table.chosen().map(str::to_string)) {
         // The question has the game's word for a stat.
         let title = self.titled("Rename");
         self.desk.ask_name(RENAME, &title, "New name:", &name);
      } else if let Some(action) = self.table.input(&mut self.desk, TABLE, id, &input) {
         self.act(action);
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if id == ASK_NAME {
         let name = answer.value("name").unwrap_or_default().trim().to_string();

         if !name.is_empty() {
            self.add(&name);
         }
      } else if let Some(action) = self.table.answer(id, answer) {
         self.act(action);
      }
   }
}
