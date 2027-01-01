//! The panel of the resources: every pool a battler spends or loses, in the order costs are paid.

use std::rc::Rc;

use super::named_table::{NamedTable, TableAction, budget_text};
use crate::battle::structure::resources::{NewResource, ResourceRow};
use crate::compilers::battle::resources::{BATTLER, EMPTY_RULES, MAX_FORMULAS, MOVE, REGEN_RANGE, SCOPES};
use crate::json::{Json, plain};
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, cell_choice, column, row};
use crate::studio::form::{CellForm, Element, Input, MenuItem, Row};
use crate::studio::page::Answer;

const NOTE: &str = "Resources are the pools a battler spends or loses, paid in this order. A battler resource has one \
                    pool per battler (its maximum is a stat); a move resource one per move slot (each move states its \
                    base field; the maximum is a named formula of (base, raises), or the base). A persist role keeps \
                    the pool in the record between battles; without one it is refilled at the start of every battle. \
                    Exactly one resource faints its battler when empty: the hit points. Moves pay their cost \
                    (Content > Moves; default 1 of every move resource).";

/// What a pool says that no record role keeps.
const REFILL_TEXT: &str = "(refill each battle)";

/// What a field says that names nothing.
const NONE_TEXT: &str = "-";

const TABLE: &str = "table";

/// The start of the questions for a new resource's name; its scope follows.
const ASK_NAME: &str = "add.name.";

/// The table's columns: the field each shows, and its title.
const COLUMNS: [(&str, &str); 12] = [
   ("index", "#"),
   ("name", "Name"),
   ("label", "Label"),
   ("scope", "Scope"),
   ("stat", "Stat (max)"),
   ("base", "Base field"),
   ("max", "Max formula"),
   ("raises", "Raises"),
   ("persist", "Persist"),
   ("empty", "Empty"),
   ("regen", "Regen"),
   ("payers", "Paid by"),
];

/// The column of what a pool gains or loses every turn.
const REGEN_COLUMN: usize = 10;

/// The panel.
pub struct ResourcesPanel {
   desk: Desk,
   table: NamedTable,
   rows: Vec<ResourceRow>,
   stats: Vec<String>,
   formulas: Vec<String>,
   budget: (String, bool),
}

/// A field as the panel shows it.
fn shown(row: &ResourceRow, key: &str) -> String {
   match (key, row.field(key)) {
      ("persist", Json::Null) => REFILL_TEXT.to_string(),
      ("base", Json::Null) => String::new(),
      (_, Json::Null) => NONE_TEXT.to_string(),
      (_, value) => plain(&value),
   }
}

impl ResourcesPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let tips = [
         "",
         "Remove the selected one (no move cost or effect logic may name it)",
         "Rename it; costs and logic follow",
         "Earlier in the payment order",
         "Later in the payment order",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         table: NamedTable::new("resource", tips),
         rows: Vec::new(),
         stats: Vec::new(),
         formulas: Vec::new(),
         budget: (String::new(), false),
      }
   }

   fn names(&self) -> Vec<String> {
      self.rows.iter().map(|row| row.name.clone()).collect()
   }

   fn count_budget(&mut self) {
      let project = &self.desk.project;
      let budgets = project
         .resource_budget(&project.targets_or_usual())
         .unwrap_or_default();
      let formulas = project.resource_formula_count();
      let mut parts: Vec<String> = budgets
         .iter()
         .map(|own| {
            format!(
               "{}/{} battler, {}/{} move ({})",
               own.battler, own.most_battler, own.of_moves, own.most_of_moves, own.target
            )
         })
         .collect();
      parts.push(format!("{formulas}/{MAX_FORMULAS} formulas"));
      let is_over = formulas > MAX_FORMULAS || budgets.iter().any(|own| own.is_over());
      self.budget = (parts.join("; "), is_over);
   }

   /// How a field of a resource is changed in the table. A field its scope has no use for only reads.
   fn cell_form(&self, own: &ResourceRow, key: &str) -> CellForm {
      let with = |first: &str, names: &[String]| {
         let options = std::iter::once(first.to_string()).chain(names.iter().cloned());
         cell_choice(&shown(own, key), options)
      };
      let roles = || {
         self
            .desk
            .project
            .resource_role_choices(&own.scope, Some(&own.name))
      };

      match (key, own.is_of_moves()) {
         ("name" | "label" | "regen", _) | ("base", true) => CellForm::Edit,
         ("scope", _) => cell_choice(&own.scope, SCOPES),
         ("stat", false) => cell_choice(&shown(own, key), self.stats.iter().cloned()),
         ("empty", false) => cell_choice(&own.empty, EMPTY_RULES),
         ("max", true) => with(NONE_TEXT, &self.formulas),
         ("raises", true) => with(NONE_TEXT, &roles()),
         ("persist", _) => with(REFILL_TEXT, &roles()),
         _ => CellForm::Text,
      }
   }

   fn resource_table(&self) -> Element {
      let columns = COLUMNS.map(|(_, title)| (title, CellForm::Text));
      let (low, high) = REGEN_RANGE;
      let regen_tip = format!(
         "a whole number from {low} to {high} (the engine's REGEN_RANGE) or a named formula of (value, max); none: no \
          regen"
      );
      let row = |(at, row): (usize, &ResourceRow)| {
         let cells = COLUMNS.map(|(key, _)| match key {
            "index" => at.to_string(),
            "name" => row.name.clone(),
            "scope" => row.scope.clone(),
            "empty" => row.empty.clone(),
            "payers" => format!("{} move(s)", row.payers),
            key => shown(row, key),
         });
         let line = Row::new(&row.name, cells).with_cell_tip(REGEN_COLUMN, &regen_tip);
         let forms = COLUMNS.iter().enumerate();
         forms.fold(line, |line, (column, (key, _))| {
            line.with_cell_form(column, self.cell_form(row, key))
         })
      };
      let rows = self.rows.iter().enumerate().map(row).collect();
      Element::table(TABLE, self.table.chosen_text(), columns, rows).growing()
   }

   fn buttons(&self) -> Element {
      let mut buttons = vec![
         Element::button(
            "add.battler",
            "Add battler...",
            "Add a battler resource (one pool per battler; its maximum is a stat)",
         ),
         Element::button(
            "add.move",
            "Add move...",
            "Add a move resource (one pool per move slot; every move gets its base field)",
         ),
      ];
      let own = self.table.buttons().children;
      buttons.extend(own.into_iter().filter(|button| button.id != "add"));
      row("buttons", buttons)
   }

   /// Sets a field from what was typed or chosen.
   fn set(&mut self, name: &str, key: &str, text: &str) {
      let text = text.trim();
      let value = Some(text).filter(|text| ![NONE_TEXT, REFILL_TEXT, ""].contains(text));
      let Some(own) = self.rows.iter().find(|row| row.name == name) else {
         return;
      };
      let now = Some(own.field(key)).filter(|now| !now.is_null());

      if now.as_ref().map(plain).as_deref() == value || (key == "base" && !own.is_of_moves()) {
         self.desk.touch();
         return;
      }

      let value: Json = value.map(str::to_string).into();
      self.desk.edit(&format!("Resource {key}"), |project| {
         project.set_resource(name, key, &value)
      });
   }

   fn rename(&mut self, old: &str, new: &str) {
      let scenarios = self.desk.project.scenarios_with_resource(old);
      let renamed = self
         .desk
         .edit("Rename resource", |project| project.rename_resource(old, new));

      if renamed.is_some() {
         self.table.choose(new);

         if !scenarios.is_empty() {
            let places = scenarios.join(", ");
            self
               .desk
               .say(format!("bench scenarios follow the rename: {places}"));
         }
      }
   }

   fn act(&mut self, action: TableAction) {
      match action {
         TableAction::Add => {}
         TableAction::Remove(name) => {
            self
               .desk
               .edit("Remove resource", |project| project.remove_resource(&name));
         }
         TableAction::Rename(old, new) => self.rename(&old, &new),
         TableAction::Move(name, distance) => {
            self
               .desk
               .edit("Move resource", |project| project.move_resource(&name, distance));
         }
      }
   }

   fn change_cell(&mut self, name: &str, column: usize, text: &str) {
      match COLUMNS.get(column) {
         Some(("name", _)) => {
            if let Some(action) = NamedTable::renamed(name, text) {
               self.act(action);
            }
         }
         Some(("scope", _)) => {
            if self.rows.iter().any(|row| row.name == name && row.scope != text) {
               self
                  .desk
                  .edit("Resource scope", |project| project.set_resource_scope(name, text));
            }
         }
         Some((key, _)) => self.set(name, key, text),
         None => {}
      }
   }
}

impl Panel for ResourcesPanel {
   fn id(&self) -> &'static str {
      "resources"
   }

   fn title(&self) -> String {
      "Resources".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.rows = self.desk.project.resource_rows();
      self.stats = self.desk.project.stat_keys();
      self.formulas = self.desk.project.resource_formulas();
      let names = self.names();
      self.table.follow(&names);
      self.count_budget();
   }

   fn form(&self) -> Element {
      let (budget, is_over) = &self.budget;
      let mut elements = vec![
         Element::note("note", NOTE),
         budget_text("budget", budget, *is_over),
         self.resource_table(),
      ];
      elements.extend([self.buttons(), self.desk.errors()]);
      column("resources", elements).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      if let (TABLE, Input::EditCell(name, column, text)) = (id, &input) {
         self.change_cell(name, *column, text);
      } else if let Some(scope) = id.strip_prefix("add.") {
         if SCOPES.contains(&scope) {
            let title = format!("Add {scope} resource");
            self
               .desk
               .ask_name(&format!("{ASK_NAME}{scope}"), &title, "Name (lower case):", "");
         }
      } else if let Some(action) = self.table.input(&mut self.desk, TABLE, id, &input) {
         self.act(action);
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let Some(scope) = id.strip_prefix(ASK_NAME) else {
         if let Some(action) = self.table.answer(id, answer) {
            self.act(action);
         }

         return;
      };
      let name = answer.value("name").unwrap_or_default();
      let new = NewResource {
         name,
         scope: if scope == MOVE { MOVE } else { BATTLER },
         index: self.table.place_after(&self.names()),
         ..NewResource::default()
      };

      if self
         .desk
         .edit("Add resource", |project| project.add_resource(&new))
         .is_some()
      {
         self.table.choose(name.trim());
      }
   }

   fn row_menu(&self, id: &str, row: Option<&str>) -> Vec<MenuItem> {
      let own = self.rows.iter().find(|own| Some(own.name.as_str()) == row);
      let (TABLE, Some(own)) = (id, own) else {
         return Vec::new();
      };
      let now = shown(own, "regen");
      let names = std::iter::once(NONE_TEXT).chain(self.formulas.iter().map(String::as_str));
      let items = names.map(|name| MenuItem::new(name, name).marked(name == now));
      vec![MenuItem::submenu("Regen", items.collect())]
   }

   fn menu_chosen(&mut self, _id: &str, row: Option<&str>, item: &str) {
      if let Some(name) = row {
         self.set(name, "regen", item);
      }
   }

   fn choose(&mut self, what: &str) -> bool {
      let is_there = self.rows.iter().any(|row| row.name == what);

      if is_there {
         self.table.choose(what);
      }

      is_there
   }
}
