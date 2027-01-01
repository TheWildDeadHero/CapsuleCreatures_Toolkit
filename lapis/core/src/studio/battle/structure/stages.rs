//! The panel of the stages: the numbers of a battler that moves raise and lower.

use std::rc::Rc;

use super::named_table::{NamedTable, TableAction};
use crate::battle::structure::stages::{
   CRIT_KIND, NewStage, PREVIEW_VALUE, STAT_KIND, StageMode, StagePreview, StageRow, entry_text, most_stages,
};
use crate::compilers::battle::stats::STAGE_KINDS;
use crate::json::Json;
use crate::studio::battle::{
   BattleSession, Desk, Manifest, NONE_TEXT, Panel, cell_choice, choices, chosen, column,
};
use crate::studio::form::{CellForm, Element, Input, Row};
use crate::studio::page::Answer;

const NOTE: &str = "A stage's place is its index. Effect code names it (stage target atk -1); its label is the in-game \
                    text. A table holds one entry per stage value from the lowest (multipliers num/den, odds n/m for \
                    the crit stage); a formula is a named ruleset formula of (value, stage); neither scales by x1.";

/// What is said of a label nobody gave.
const DEFAULT_LABEL_TIP: &str = "The default: the stat's label, else the name (type one to set it)";

const TABLE: &str = "table";
const ENTRIES: &str = "entries";

/// The columns of the stages.
const NAME_COLUMN: usize = 1;
const LABEL_COLUMN: usize = 2;
const STAT_COLUMN: usize = 4;
const LOWEST_COLUMN: usize = 5;
const HIGHEST_COLUMN: usize = 6;
const MODE_COLUMN: usize = 7;
const FORMULA_COLUMN: usize = 8;

/// The column of a stage's entries that can be typed in.
const ENTRY_COLUMN: usize = 1;

/// The entry shown for a stage without a table.
const NO_TABLE: &str = "x1";

/// The questions for a new stage.
const ASK_KIND: &str = "add.kind";
const ASK_STAT: &str = "add.stat";

/// What a stage's table says for a value.
fn entry_at(row: &StageRow, value: i64) -> String {
   let (lowest, _) = row.range.unwrap_or_default();
   let table = row.table.as_ref().and_then(Json::as_array);
   let place = usize::try_from(value - lowest).ok();
   table
      .zip(place)
      .and_then(|(table, place)| table.get(place))
      .map_or(NO_TABLE.to_string(), entry_text)
}

/// The panel.
pub struct StagesPanel {
   desk: Desk,
   table: NamedTable,
   /// What the chosen stage does, or why that is not known.
   preview: Result<Vec<StagePreview>, String>,
}

impl StagesPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let tips = [
         "Add a stage (x1; a crit stage never hits)",
         "Remove the selected stage (no logic may name it)",
         "Rename the selected stage; logic follows",
         "Lower index",
         "Higher index",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         table: NamedTable::new("stage", tips),
         preview: Ok(Vec::new()),
      }
   }

   fn row(&self, name: &str) -> Option<StageRow> {
      self
         .desk
         .project
         .stages()
         .into_iter()
         .find(|row| row.name == name)
   }

   fn budget(&self, count: usize) -> Element {
      let mut parts = Vec::new();
      let mut is_over = false;

      for target in self.desk.project.targets_or_usual() {
         let most = most_stages(std::slice::from_ref(&target)).unwrap_or_default();
         is_over |= count as i64 > most;
         parts.push(format!("{count}/{most} {}", target.to_uppercase()));
      }

      let text = format!("Stages per target: {}", parts.join(", "));

      if is_over {
         Element::problem("budget", text)
      } else {
         Element::text("budget", text)
      }
   }

   fn stage_table(&self, rows: &[StageRow]) -> Element {
      let project = &self.desk.project;
      let stats = project.list("stats");
      let stats = stats
         .iter()
         .filter(|stat| stat.get("pool") != Some(&Json::Bool(true)))
         .filter_map(|stat| stat.text("name"));
      let stats: Vec<&str> = stats.collect();
      let formulas = project.stage_formulas();
      let formulas: Vec<&str> = std::iter::once(NONE_TEXT)
         .chain(formulas.iter().map(String::as_str))
         .collect();
      let columns = [
         ("#", CellForm::Text),
         ("Name", CellForm::Edit),
         ("Label", CellForm::Edit),
         ("Kind", CellForm::Text),
         ("Stat", CellForm::Text),
         ("Lowest", CellForm::Edit),
         ("Highest", CellForm::Edit),
         ("Scales by", CellForm::Choice(choices(StageMode::WORDS))),
         ("Formula", CellForm::Text),
      ];
      let row = |(index, row): (usize, &StageRow)| {
         let (lowest, highest) = row.range.unwrap_or_default();
         let cells = [
            index.to_string(),
            row.name.clone(),
            row.label.clone(),
            row.kind.clone(),
            row.stat.clone().unwrap_or_default(),
            lowest.to_string(),
            highest.to_string(),
            row.mode.word().to_string(),
            row.formula.clone().unwrap_or(NONE_TEXT.to_string()),
         ];
         let mut line = Row::new(&row.name, cells);

         if row.kind == STAT_KIND {
            let stat = row.stat.as_deref().unwrap_or_default();
            line = line.with_cell_form(STAT_COLUMN, cell_choice(stat, stats.iter().copied()));
         }

         if row.kind == CRIT_KIND {
            let modes = StageMode::WORDS
               .into_iter()
               .filter(|word| *word != StageMode::Formula.word());
            line = line.with_cell_form(MODE_COLUMN, cell_choice(row.mode.word(), modes));
         } else {
            let formula = row.formula.as_deref().unwrap_or(NONE_TEXT);
            line = line.with_cell_form(FORMULA_COLUMN, cell_choice(formula, formulas.iter().copied()));
         }

         if row.is_labelled {
            line
         } else {
            line.with_cell_tip(LABEL_COLUMN, DEFAULT_LABEL_TIP)
         }
      };
      let rows = rows.iter().enumerate().map(row).collect();
      Element::table(TABLE, self.table.chosen_text(), columns, rows).growing()
   }

   /// The chosen stage's values with their entries and what the engine makes of them.
   fn entries(&self, row: Option<&StageRow>) -> [Element; 2] {
      let has_table = row.is_some_and(|row| row.mode == StageMode::Table);
      let tip = if has_table {
         ""
      } else {
         "Typing an entry gives the stage a table (x1 elsewhere)"
      };
      let (title, rows) = match row.map(|row| (row, row.range)) {
         None => ("No stage selected.".to_string(), Vec::new()),
         Some((row, None)) => (format!("{} has no range.", row.name), Vec::new()),
         Some((row, Some((lowest, highest)))) => {
            let what = if row.kind == CRIT_KIND {
               "odds".to_string()
            } else {
               format!("a value of {PREVIEW_VALUE}")
            };
            let problem = self.preview.as_ref().err().map_or(String::new(), |problem| {
               format!(" (no results while the data does not compile: {problem})")
            });
            let title = format!(
               "{}: entries per stage value, and what the engine makes of {what}{problem}",
               row.name
            );
            let entry = |value: i64| {
               let preview = self.preview.iter().flatten().find(|own| own.value == value);
               let shown = if value == 0 {
                  "0".to_string()
               } else {
                  format!("{value:+}")
               };
               let cells = [
                  shown,
                  entry_at(row, value),
                  preview.map_or(String::new(), |own| own.how.clone()),
                  preview.map_or(String::new(), |own| own.result.clone()),
               ];
               Row::new(value.to_string(), cells).with_cell_tip(ENTRY_COLUMN, tip)
            };
            (title, (lowest..=highest).map(entry).collect())
         }
      };
      let is_formula = row.is_some_and(|row| row.mode == StageMode::Formula);
      let form = if is_formula {
         CellForm::Text
      } else {
         CellForm::Edit
      };
      let columns = [
         ("Stage", CellForm::Text),
         ("Entry", form),
         ("Means", CellForm::Text),
         ("Result", CellForm::Text),
      ];
      let table = Element::table(ENTRIES, "", columns, rows).growing();
      [Element::text("entries.title", title), table]
   }

   fn set_field(&mut self, name: &str, field: &str, value: Json) {
      self.desk.edit(&format!("Stage {field}"), |project| {
         project.set_stage_field(name, field, &value)
      });
   }

   fn set_mode(&mut self, row: &StageRow, mode: StageMode, formula: Option<&str>) {
      let is_same = row.mode == mode && (mode != StageMode::Formula || row.formula.as_deref() == formula);

      if !is_same {
         self.desk.edit("Stage scaling", |project| {
            project.set_stage_mode(&row.name, mode, formula, Some(&project.stage_formulas()))
         });
      }
   }

   fn change_cell(&mut self, row: &StageRow, column: usize, text: &str) {
      let typed = text.trim();
      let name = row.name.as_str();

      match column {
         NAME_COLUMN => {
            if let Some(action) = NamedTable::renamed(name, typed) {
               self.act(action);
            }
         }
         LABEL_COLUMN => {
            let given = row.is_labelled.then_some(row.label.as_str());
            let wanted = Some(typed).filter(|text| !text.is_empty());

            if given != wanted {
               self.set_field(name, "label", wanted.into());
            }
         }
         STAT_COLUMN if row.stat.as_deref() != Some(typed) => self.set_field(name, "stat", typed.into()),
         LOWEST_COLUMN | HIGHEST_COLUMN => {
            let Ok(value) = typed.parse::<i64>() else {
               self
                  .desk
                  .say("A stage's lowest and highest value are whole numbers.");
               return;
            };
            let (lowest, highest) = row.range.unwrap_or_default();
            let range = if column == LOWEST_COLUMN {
               (value, highest)
            } else {
               (lowest, value)
            };

            if row.range != Some(range) {
               self.set_field(name, "range", Json::array([range.0, range.1]));
            }
         }
         MODE_COLUMN => {
            let Ok(mode) = StageMode::of(typed) else {
               return;
            };
            let formulas = self.desk.project.stage_formulas();

            if mode == StageMode::Formula && formulas.is_empty() {
               self
                  .desk
                  .say("The ruleset has no named formula of two arguments (value, stage).");
               return;
            }

            let formula = formulas.first().map(String::as_str);
            self.set_mode(row, mode, formula.filter(|_| mode == StageMode::Formula));
         }
         FORMULA_COLUMN => match chosen(typed) {
            Some(formula) => self.set_mode(row, StageMode::Formula, Some(formula)),
            None => self.set_mode(row, StageMode::Nothing, None),
         },
         _ => {}
      }
   }

   fn add(&mut self, kind: &str, stat: Option<&str>) {
      let project = Rc::clone(&self.desk.project);
      let new = NewStage {
         kind,
         stat,
         index: self.table.place_after(&project.stage_names()),
         ..NewStage::default()
      };
      let added = self.desk.edit("Add stage", |project| {
         project.add_stage(&new, &project.targets_or_usual())
      });
      let names = project.stage_names();

      if let Some(name) = added.and_then(|place| names.get(place)) {
         self.table.choose(name);
      }
   }

   fn ask_stat(&mut self) {
      let project = &self.desk.project;
      let stats = project.list("stats");
      let is_free = |stat: &&Json| stat.get("pool") != Some(&Json::Bool(true));
      let names = stats
         .iter()
         .filter(is_free)
         .filter_map(|stat| stat.text("name"))
         .filter(|name| project.stat_stage_name(name).is_none());
      let free: Vec<String> = names.map(str::to_string).collect();
      drop(stats);

      if free.is_empty() {
         self.desk.say("Every stat but the pool stat has a stage already.");
      } else {
         self.desk.ask_choice(ASK_STAT, "Add stage", "Stat:", &free, false);
      }
   }

   fn act(&mut self, action: TableAction) {
      match action {
         TableAction::Add => {
            let kinds = STAGE_KINDS.map(str::to_string);
            self
               .desk
               .ask_choice(ASK_KIND, "Add stage", "Kind:", &kinds, false);
         }
         TableAction::Remove(name) => {
            self
               .desk
               .edit("Remove stage", |project| project.remove_stage(&name));
         }
         TableAction::Rename(old, new) => {
            let renamed = self
               .desk
               .edit("Rename stage", |project| project.rename_stage(&old, &new));

            if renamed.is_some() {
               self.table.choose(new);
            }
         }
         TableAction::Move(name, distance) => {
            self
               .desk
               .edit("Move stage", |project| project.move_stage(&name, distance));
         }
      }
   }
}

impl Panel for StagesPanel {
   fn id(&self) -> &'static str {
      "stages"
   }

   fn title(&self) -> String {
      "Stages".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let project = &self.desk.project;
      self.table.follow(&project.stage_names());
      self.preview = match self.table.chosen() {
         Some(name) => project
            .stage_preview(name, PREVIEW_VALUE)
            .map_err(|problem| problem.to_string()),
         None => Ok(Vec::new()),
      };
   }

   fn form(&self) -> Element {
      let rows = self.desk.project.stages();
      let own = rows
         .iter()
         .find(|row| Some(row.name.as_str()) == self.table.chosen());
      let [title, entries] = self.entries(own);
      column(
         "stages",
         vec![
            Element::note("note", NOTE),
            self.budget(rows.len()),
            self.stage_table(&rows),
            self.table.buttons(),
            title,
            entries,
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id, &input) {
         (TABLE, Input::EditCell(name, column, text)) => {
            if let Some(row) = self.row(name) {
               self.change_cell(&row, *column, text);
            }
         }
         (ENTRIES, Input::EditCell(value, ENTRY_COLUMN, text)) => {
            let own = self.table.chosen().and_then(|name| self.row(name));

            if let (Some(row), Ok(value)) = (own, value.parse())
               && entry_at(&row, value) != text.trim()
            {
               let name = row.name;
               self.desk.edit("Stage table", |project| {
                  project.set_stage_entry(&name, value, &text.trim().into())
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
      match (id, answer.value("name")) {
         (ASK_KIND, Some(STAT_KIND)) => self.ask_stat(),
         (ASK_KIND, Some(kind)) => self.add(kind, None),
         (ASK_STAT, Some(stat)) => self.add(STAT_KIND, Some(stat)),
         _ => {
            if let Some(action) = self.table.answer(id, answer) {
               self.act(action);
            }
         }
      }
   }
}
