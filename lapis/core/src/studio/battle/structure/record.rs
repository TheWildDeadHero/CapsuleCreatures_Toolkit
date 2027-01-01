//! The panel of the record: the roles a creature's data is made of, its size on each platform, and what becomes of it.

use std::cell::RefCell;
use std::fs;
use std::rc::Rc;
use std::time::SystemTime;

use super::record_boxes::{
   ASK_SENDER, DEFAULTS, DERIVED, DerivedBox, IMPORT, ImportBox, change_default, defaults_form,
};
use crate::battle::REFERENCES_SHOWN;
use crate::battle::structure::record::{
   COUNT_KEY, DEFAULT_KEY, LayoutReport, RoleCount, RoleKind, RoleRow, WIDTH_KEY, hash_text, most_party_size,
};
use crate::battle::structure::{NewRole, RoleChange};
use crate::compilers::battle::layout::{CountRule, MAX_CUSTOM_COUNT, MAX_MOVE_SLOTS, MAX_ROLE_BITS};
use crate::json::{Json, plain, repr_text};
use crate::python_text::whole_number;
use crate::studio::battle::parts::{BudgetRow, budget_bars_saying};
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, choice_of, column, row};
use crate::studio::form::{CellForm, Element, Input, Kind, Row, Tone};
use crate::studio::page::Answer;

const NOTE: &str = "The creature record in order. Engine roles (grey) have fixed IDs; some let the layout choose their \
                    width. Custom roles are fields the engine stores and scripts read and write; their ID is 0x80 + \
                    their place among the custom roles. Untick Stored to compute a custom role on read from its derived \
                    or constant generation entry (no record bits; its ID after the stored ones). Drag rows to reorder.";

const TABLE: &str = "table";
const TABS: &str = "tabs";

/// The columns of the roles.
const ID_COLUMN: usize = 0;
const NAME_COLUMN: usize = 1;
const KIND_COLUMN: usize = 2;
const WIDTH_COLUMN: usize = 3;
const COUNT_COLUMN: usize = 4;
const DEFAULT_COLUMN: usize = 6;
const STORED_COLUMN: usize = 7;
const BITS_COLUMN: usize = 8;
const OFFSET_COLUMN: usize = 9;
const TRANSFER_COLUMN: usize = 10;

/// What hovering the cells of a role's place in the record tells.
const STORED_TIP: &str = "Stored in the record; untick to compute it on read from its derived or constant generation \
                          entry (no record bits, not in the hash or the transfer)";
const UNSTORED_TIP: &str = "Computed on read from its generation entry: no record bits";

/// Bits of a new role.
const NEW_WIDTH: i64 = 8;

/// What the columns of bits say about a role computed on read.
const UNSTORED: &str = "computed on read";

/// The question before a change that scripts do not survive.
const ASK_ANYWAY: &str = "anyway";

/// A change that waits for the user to agree, as scripts use the role.
#[derive(Clone, Debug)]
enum Change {
   Remove(String),
   Rename(String, String),
   Store(String, bool),
   Apply(String, NewValues),
}

/// What the form says about a role of the game's own.
#[derive(Clone, Debug)]
struct NewValues {
   name: String,
   width: i64,
   count: i64,
   default: Option<i64>,
}

/// The form of a role of the game's own, as typed.
#[derive(Clone, PartialEq, Eq)]
struct RoleForm {
   name: String,
   width: i64,
   count: i64,
   default: String,
}

/// What a report was made from: the edits of the documents, and when the structure was saved.
type ReportState = (Vec<u64>, Option<SystemTime>);

/// The panel.
pub struct RecordPanel {
   desk: Desk,
   chosen: Option<String>,
   /// The engine's role to add.
   engine: String,
   form: RoleForm,
   tab: String,
   waiting: Option<Change>,
   derived: DerivedBox,
   import: ImportBox,
   report: RefCell<Option<(ReportState, Rc<LayoutReport>)>>,
   /// What the form was filled with last, before anything was typed.
   filled: Option<RoleForm>,
}

/// A typed number; nothing for an empty text.
fn typed_number(text: &str) -> Result<Option<i64>, ()> {
   let text = text.trim();

   if text.is_empty() {
      return Ok(None);
   }

   let lower = text.to_lowercase();
   let number = match lower.strip_prefix("0x") {
      Some(digits) => whole_number(digits, 16),
      None => whole_number(&lower, 10),
   };
   number
      .and_then(|number| i64::try_from(number).ok())
      .map(Some)
      .ok_or(())
}

/// Where a role's number of elements comes from.
fn count_from(rule: Option<RoleCount>) -> &'static str {
   match rule {
      None => "?",
      Some(RoleCount::Engine(CountRule::One)) => "1",
      Some(RoleCount::Engine(CountRule::Stat)) => "stats",
      Some(RoleCount::Engine(CountRule::Move)) => "move slots",
      Some(_) => "chosen",
   }
}

impl RecordPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
         chosen: None,
         engine: String::new(),
         form: RoleForm {
            name: String::new(),
            width: NEW_WIDTH,
            count: 1,
            default: "0".to_string(),
         },
         tab: "custom".to_string(),
         waiting: None,
         derived: DerivedBox::default(),
         import: ImportBox::default(),
         report: RefCell::new(None),
         filled: None,
      }
   }

   fn row(&self, name: &str) -> Option<RoleRow> {
      let rows = self.desk.project.role_rows();
      rows.into_iter().find(|row| row.name == name)
   }

   fn chosen_row(&self) -> Option<RoleRow> {
      self.row(self.chosen.as_deref()?)
   }

   /// The record's size; read again when something was edited or saved.
   fn report(&self) -> Option<Rc<LayoutReport>> {
      let project = &self.desk.project;
      let saved = fs::metadata(project.structure().path()).and_then(|file| file.modified());
      let state = (self.desk.revisions(), saved.ok());

      if let Some((known, report)) = &*self.report.borrow()
         && *known == state
      {
         return Some(Rc::clone(report));
      }

      let report = Rc::new(project.layout_report(&project.targets_or_usual()).ok()?);
      *self.report.borrow_mut() = Some((state, Rc::clone(&report)));
      Some(report)
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   fn counts(&self) -> Element {
      let project = &self.desk.project;
      let targets = project.targets_or_usual();
      let most = most_party_size(&targets).unwrap_or(1);
      let size = project.party_size();
      let party = format!("Creatures per {}", self.desk.word("party"));
      row(
         "counts",
         vec![
            // A larger party than the platforms hold still shows.
            Element::number("party_size", party, size, 1, most.max(size))
               .with_tip(format!("At most {most} on {}", targets.join(", "))),
            Element::number(
               "move_slots",
               "Move slots",
               project.move_slots(),
               1,
               MAX_MOVE_SLOTS,
            )
            .with_tip(format!("At most {MAX_MOVE_SLOTS} (the engine's)")),
         ],
      )
   }

   fn size(&self, report: &LayoutReport) -> Vec<Element> {
      let bars: Vec<BudgetRow> = report
         .budgets()
         .into_iter()
         .map(|(target, used, most)| BudgetRow {
            label: target.to_uppercase(),
            used,
            most,
            note: format!("{used} record bytes; the engine stores at most {most} on {target}"),
         })
         .collect();
      let budget = budget_bars_saying("budget", &bars, |bar| {
         format!("{}/{} B {}", bar.used, bar.most, bar.label)
      });
      let hash = match &report.size {
         Ok(size) => format!(
            "Layout hash {} · {} bytes ({} bits used)",
            hash_text(Some(size.hash)),
            size.bytes,
            size.bits
         ),
         Err(_) => "Layout hash: ? (the layout does not compile)".to_string(),
      };
      let mut elements = vec![
         Element::text("budget.title", "Record bytes per target:"),
         budget,
         Element::text("hash", hash),
      ];

      if report.is_hash_changed() {
         let saved = hash_text(report.saved_hash);
         elements.push(Element::problem(
            "hash.warning",
            format!("The layout hash differs from the saved file's ({saved}): old saves won't load with this layout."),
         ));
      }

      let mut problems = report.problems.clone();
      problems.extend(report.size.as_ref().err().cloned());
      problems.extend(
         self
            .desk
            .project
            .targets()
            .err()
            .map(|problem| problem.to_string()),
      );

      if !problems.is_empty() {
         elements.push(Element::problem("problems", problems.join("\n")));
      }

      elements
   }

   fn roles(&self, rows: &[RoleRow]) -> Element {
      let columns = [
         ("ID", CellForm::Text),
         ("Role", CellForm::Edit),
         ("Kind", CellForm::Text),
         ("Width", CellForm::Edit),
         ("Count", CellForm::Edit),
         ("Count from", CellForm::Text),
         ("Default", CellForm::Edit),
         ("Stored", CellForm::Check),
         ("Bits", CellForm::Text),
         ("Bit offset", CellForm::Text),
         ("Transfer keys", CellForm::Text),
      ];
      let layout = self.desk.project.compile_record().ok();
      let offset = |row: &RoleRow| {
         let layout = layout.as_ref()?;
         match row.kind {
            RoleKind::Custom => {
               let role = layout.custom.iter().find(|role| role.name == row.name);
               role?.offset
            }
            RoleKind::Engine => layout.offsets.get(usize::try_from(row.id?).ok()?).copied(),
            RoleKind::Unknown => None,
         }
      };
      let shown = |row: &RoleRow| {
         let text = |value: &Json| {
            if value.is_null() {
               String::new()
            } else {
               plain(value)
            }
         };
         let number = |value: Option<i64>| match value {
            _ if !row.is_stored => UNSTORED.to_string(),
            Some(value) => value.to_string(),
            None => String::new(),
         };
         let cells = [
            row.id_text(),
            row.name.clone(),
            row.kind.word().to_string(),
            text(&row.width),
            text(&row.count),
            count_from(row.rule).to_string(),
            text(&row.default),
            if row.kind == RoleKind::Custom {
               row.is_stored.to_string()
            } else {
               "yes".to_string()
            },
            number(row.bits),
            number(offset(row)),
            row.transfer_text(true),
         ];
         role_line(row, Row::new(&row.name, cells))
      };
      let chosen = self.chosen.clone().unwrap_or_default();
      Element::table(TABLE, chosen, columns, rows.iter().map(shown).collect()).growing()
   }

   fn buttons(&self) -> Element {
      let free = self.desk.project.free_engine_roles();
      let has_chosen = self.chosen.is_some();
      row(
         "buttons",
         vec![
            choice_of("engine", "Engine role:", &self.engine, free.iter().copied()),
            Element::button("engine.add", "Add", "Add the engine role after the selected role")
               .when(!free.is_empty()),
            Element::button("remove", "Remove", "Remove the selected role from the record").when(has_chosen),
            Element::button("up", "Up", "Earlier in the record").when(has_chosen),
            Element::button("down", "Down", "Later in the record").when(has_chosen),
         ],
      )
   }

   fn custom_form(&self) -> Element {
      let form = &self.form;
      let is_custom = self.chosen_row().is_some_and(|row| row.kind == RoleKind::Custom);
      column(
         "custom.page",
         vec![
            Element::line("custom.name", "Name", &form.name).with_hint("lower-case name, e.g. met_level"),
            row(
               "custom.sizes",
               vec![
                  Element::number("custom.width", "Width (bits)", form.width, 1, MAX_ROLE_BITS),
                  Element::number("custom.count", "Count", form.count, 1, MAX_CUSTOM_COUNT),
                  Element::line("custom.default", "Default", &form.default),
               ],
            ),
            row(
               "custom.buttons",
               vec![
                  Element::button(
                     "custom.add",
                     "Add custom role",
                     "Add a custom role with these values after the selected role",
                  ),
                  Element::button(
                     "custom.apply",
                     "Apply to selected",
                     "Rename the selected custom role and set its width, count and default (one undo step)",
                  )
                  .when(is_custom),
               ],
            ),
         ],
      )
   }

   fn tabs(&self) -> Element {
      let project = &self.desk.project;
      let tabs = [
         ("custom", "Custom role", self.custom_form()),
         ("transfer_defaults", "Transfer defaults", defaults_form(project)),
         ("derived", "Derived preview", self.derived.form(project)),
         ("transfer", "Transfer preview", self.import.form(project)),
      ];
      let tabs = tabs.map(|(id, label, page)| Element {
         label: label.to_string(),
         ..Element::group(Kind::Column, format!("tab.{id}"), vec![page])
      });
      Element::group(Kind::Tabs, TABS, tabs.into()).with_value(format!("tab.{}", self.tab))
   }

   /// The values of the chosen role, when it is one of the game's own.
   fn chosen_values(&self) -> Option<RoleForm> {
      let row = self.chosen_row().filter(|row| row.kind == RoleKind::Custom)?;
      Some(RoleForm {
         width: row.width.as_integer().unwrap_or(self.form.width),
         count: row.count.as_integer().unwrap_or(self.form.count),
         default: plain(&row.default),
         name: row.name,
      })
   }

   /// Shows the values of the chosen role in the form, when it is one of the game's own.
   fn fill_form(&mut self) {
      if let Some(values) = self.chosen_values() {
         self.filled = Some(values.clone());
         self.form = values;
      }
   }

   fn choose_role(&mut self, name: impl Into<String>) {
      self.chosen = Some(name.into());
      self.fill_form();
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   /// Makes a change, after asking when scripts use the role.
   fn start(&mut self, change: Change) {
      let (name, kind, what) = match &change {
         Change::Remove(name) => (name, RoleChange::Removed, "Remove"),
         Change::Rename(name, _) => (name, RoleChange::Renamed, "Rename"),
         Change::Store(name, true) => (name, RoleChange::Stored, "Store"),
         Change::Store(name, false) => (name, RoleChange::Removed, "Unstore"),
         Change::Apply(name, new) if *name != new.name => (name, RoleChange::Renamed, "Rename"),
         Change::Apply(..) => return self.make(change),
      };
      let users = self.desk.project.role_users(name, kind);

      if users.is_empty() {
         return self.make(change);
      }

      let more = if users.len() > REFERENCES_SHOWN {
         "\n..."
      } else {
         ""
      };
      let shown = users[..users.len().min(REFERENCES_SHOWN)].join("\n");
      let question = format!(
         "Field scripts use the role {}; they will no longer compile:\n\n{shown}{more}\n\n{what} it anyway?",
         repr_text(name)
      );
      self.desk.ask_yes(ASK_ANYWAY, &format!("{what} role"), &question);
      self.waiting = Some(change);
   }

   fn make(&mut self, change: Change) {
      match change {
         Change::Remove(name) => {
            self
               .desk
               .edit("Remove role", |project| project.remove_role(&name));
         }
         Change::Rename(old, new) => {
            if self
               .desk
               .edit("Rename role", |project| project.rename_role(&old, &new))
               .is_some()
            {
               self.choose_role(new);
            }
         }
         Change::Store(name, is_stored) => {
            self
               .desk
               .edit("Role stored", |project| project.set_role_stored(&name, is_stored));
            self.choose_role(name);
         }
         Change::Apply(old, new) => {
            let count = Some(new.count).filter(|count| *count != 1);
            let changed = self.desk.edit("Edit custom role", |project| {
               if new.name != old {
                  project.rename_role(&old, &new.name)?;
               }

               // The default last: it has to fit the new width.
               project.set_role(&new.name, WIDTH_KEY, &new.width.into())?;
               project.set_role(&new.name, COUNT_KEY, &count.into())?;
               project.set_role(&new.name, DEFAULT_KEY, &new.default.into())
            });

            if changed.is_some() {
               self.choose_role(new.name);
            }
         }
      }
   }

   fn place_after(&self) -> Option<i64> {
      let rows = self.desk.project.role_rows();
      let place = rows
         .iter()
         .position(|row| Some(&row.name) == self.chosen.as_ref())?;
      Some(place as i64 + 1)
   }

   fn add_engine_role(&mut self) {
      let (name, place) = (self.engine.clone(), self.place_after());

      if name.is_empty() {
         return;
      }

      let added = self.desk.edit("Add role", |project| {
         project.add_engine_role(&name, place, None, None)
      });

      if added.is_some() {
         self.choose_role(name);
      }
   }

   /// The values of the form; says so when the default is no number.
   fn new_values(&mut self) -> Option<NewValues> {
      let Ok(default) = typed_number(&self.form.default) else {
         self.desk.say("Default: a whole number");
         return None;
      };
      Some(NewValues {
         name: self.form.name.trim().to_string(),
         width: self.form.width,
         count: self.form.count,
         default: default.filter(|default| *default != 0),
      })
   }

   fn add_custom_role(&mut self) {
      let Some(values) = self.new_values() else {
         return;
      };
      let new = NewRole {
         name: &values.name,
         width: values.width,
         count: Some(values.count).filter(|count| *count != 1),
         default: values.default,
         index: self.place_after(),
      };
      let added = self
         .desk
         .edit("Add custom role", |project| project.add_custom_role(&new));

      if added.is_some() {
         self.choose_role(values.name);
      }
   }

   fn move_role(&mut self, distance: isize) {
      if let Some(name) = self.chosen.clone() {
         self
            .desk
            .edit("Move role", |project| project.move_role(&name, distance));
      }
   }

   fn change_cell(&mut self, name: &str, column: usize, text: &str) {
      let Some(row) = self.row(name) else {
         return;
      };
      let is_custom = row.kind == RoleKind::Custom;
      let (field, is_open) = match column {
         NAME_COLUMN => {
            let new = text.trim();

            if is_custom && !new.is_empty() && new != name {
               self.start(Change::Rename(name.to_string(), new.to_string()));
            }

            return self.desk.touch();
         }
         STORED_COLUMN => {
            let is_wanted = text == "true";

            if is_custom && row.is_stored != is_wanted {
               self.start(Change::Store(name.to_string(), is_wanted));
            }

            return self.desk.touch();
         }
         WIDTH_COLUMN => (WIDTH_KEY, row.most_width.is_some()),
         COUNT_COLUMN => (COUNT_KEY, row.most_count.is_some()),
         DEFAULT_COLUMN => (DEFAULT_KEY, is_custom),
         _ => return,
      };
      let now = match field {
         WIDTH_KEY => &row.width,
         COUNT_KEY => &row.count,
         _ => &row.default,
      };

      if !is_open {
         if text != plain(now) {
            self.desk.say(format!("The {field} of this role is fixed."));
         }

         return self.desk.touch();
      }

      let Ok(value) = typed_number(text) else {
         self.desk.say(format!("{field}: a whole number"));
         return self.desk.touch();
      };
      let value = Json::from(value);

      if value != *now {
         self.desk.edit(&format!("Role {field}"), |project| {
            project.set_role(name, field, &value)
         });
      }
   }

   fn set_count(&mut self, id: &str, value: i64) {
      let project = &self.desk.project;

      if id == "party_size" && value != project.party_size() {
         self.desk.edit("Party size", |project| {
            project.set_party_size(value, &project.targets_or_usual())
         });
      } else if id == "move_slots" && value != project.move_slots() {
         self
            .desk
            .edit("Move slots", |project| project.set_move_slots(value));
      }
   }
}

/// The line of a role: how its cells look, what hovering them tells, and which of them are fixed.
fn role_line(row: &RoleRow, line: Row) -> Row {
   let is_custom = row.kind == RoleKind::Custom;
   let is_engine = row.kind == RoleKind::Engine;
   let mut line = match row.kind {
      RoleKind::Unknown => line.toned(Tone::Problem),
      _ if !row.is_stored => line.toned(Tone::Faint),
      _ => line,
   };
   let editable = [
      (NAME_COLUMN, is_custom),
      (WIDTH_COLUMN, row.most_width.is_some()),
      (COUNT_COLUMN, row.most_count.is_some()),
      (DEFAULT_COLUMN, is_custom),
      (STORED_COLUMN, is_custom),
   ];

   for (column, _) in editable.into_iter().filter(|(_, is_open)| !is_open) {
      line = line.with_cell_form(column, CellForm::Text);
   }

   if is_engine {
      for column in [ID_COLUMN, NAME_COLUMN, KIND_COLUMN] {
         line = line.with_cell_tone(column, Tone::Faint);
      }
   }

   if row.is_required {
      line = line.with_cell_tip(NAME_COLUMN, "Every battle needs this role");
   } else if !row.is_stored {
      line = line.with_cell_tip(NAME_COLUMN, UNSTORED_TIP);
   }

   match row.most_width {
      Some(most) => line = line.with_cell_tip(WIDTH_COLUMN, format!("1-{most} bits")),
      None if is_engine => line = line.with_cell_tip(WIDTH_COLUMN, "Fixed by the engine"),
      None => {}
   }

   if let Some(most) = row.most_count {
      line = line.with_cell_tip(COUNT_COLUMN, format!("1-{most} elements"));
   }

   if is_custom {
      line = line.with_cell_tip(STORED_COLUMN, STORED_TIP);
   }

   if !row.is_stored {
      line = line
         .with_cell_tip(BITS_COLUMN, UNSTORED_TIP)
         .with_cell_tip(OFFSET_COLUMN, UNSTORED_TIP);
   }

   let keys: Vec<String> = row
      .transfer
      .iter()
      .filter_map(|(_, number)| number.map(|number| hash_text(Some(number))))
      .collect();

   if keys.is_empty() {
      line
   } else {
      line.with_cell_tip(TRANSFER_COLUMN, format!("Transfer keys: {}", keys.join(", ")))
   }
}

impl Panel for RecordPanel {
   fn id(&self) -> &'static str {
      "record"
   }

   fn title(&self) -> String {
      "Record".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let names = self.desk.project.role_names();

      if self.chosen.as_ref().is_none_or(|chosen| !names.contains(chosen)) {
         self.chosen = names.first().cloned();
         self.fill_form();
      }

      // What an edit or Undo changed shows in the form too; what is typed stays while the role is as it was.
      if self
         .chosen_values()
         .is_some_and(|values| self.filled.as_ref() != Some(&values))
      {
         self.fill_form();
      }

      let free = self.desk.project.free_engine_roles();

      if !free.contains(&self.engine.as_str()) {
         self.engine = free.first().copied().unwrap_or_default().to_string();
      }

      self.derived.refresh(&self.desk.project);
      self.import.refresh(&self.desk.project);
   }

   fn form(&self) -> Element {
      let rows = self.desk.project.role_rows();
      let mut elements = vec![Element::note("note", NOTE), self.counts()];
      elements.extend(self.report().into_iter().flat_map(|report| self.size(&report)));
      elements.extend([self.roles(&rows), self.buttons(), self.tabs(), self.desk.errors()]);
      column("record", elements).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      if let Some(part) = id.strip_prefix(DERIVED) {
         self.derived.input(&self.desk.project, part, &input);
         return self.desk.touch();
      }

      if let Some(part) = id.strip_prefix(IMPORT) {
         self.import.input(&mut self.desk, part, &input);
         return self.desk.touch();
      }

      match (id, &input) {
         (TABLE, Input::Value(name)) if !name.is_empty() => self.choose_role(name),
         (TABLE, Input::EditCell(name, column, text)) => self.change_cell(name, *column, text),
         (TABLE, Input::DropRow(name, onto)) => {
            let rows = self.desk.project.role_rows();
            let place = rows.iter().position(|row| row.name == *onto);
            let place = place.unwrap_or(rows.len()) as i64;
            self
               .desk
               .edit("Move role", |project| project.move_role_to(name, place));
            self.choose_role(name);
         }
         (DEFAULTS, Input::EditCell(stat, column, text)) => {
            change_default(&mut self.desk, stat, *column, text);
         }
         (TABS, Input::Value(tab)) => {
            self.tab = tab.trim_start_matches("tab.").to_string();
         }
         ("party_size" | "move_slots", _) => {
            if let Some(value) = input.number() {
               self.set_count(id, value);
            }
         }
         ("engine", Input::Value(name)) => self.engine = name.clone(),
         ("engine.add", _) => self.add_engine_role(),
         ("remove", _) => {
            if let Some(name) = self.chosen.clone() {
               self.start(Change::Remove(name));
            }
         }
         ("up", _) => self.move_role(-1),
         ("down", _) => self.move_role(1),
         ("custom.name", Input::Value(text)) => self.form.name = text.clone(),
         ("custom.default", Input::Value(text)) => self.form.default = text.clone(),
         ("custom.width", _) => self.form.width = input.number().unwrap_or(self.form.width),
         ("custom.count", _) => self.form.count = input.number().unwrap_or(self.form.count),
         ("custom.add", _) => self.add_custom_role(),
         ("custom.apply", _) => {
            let is_custom = self.chosen_row().is_some_and(|row| row.kind == RoleKind::Custom);

            if let (true, Some(old), Some(new)) = (is_custom, self.chosen.clone(), self.new_values()) {
               self.start(Change::Apply(old, new));
            }
         }
         _ => {}
      }

      self.desk.touch();
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if id == ASK_SENDER {
         self.import.answer(answer);
      } else if id == ASK_ANYWAY
         && let Some(change) = self.waiting.take()
      {
         self.make(change);
      }

      self.desk.touch();
   }
}
