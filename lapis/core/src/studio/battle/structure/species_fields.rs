//! The panel of the species fields: the numbers every species has.

use std::rc::Rc;

use super::named_table::{NamedTable, TableAction};
use crate::battle::structure::species_fields::{FIELD_PROPERTIES, SpeciesFieldRow};
use crate::compilers::battle::content::{MAX_SPECIES_FIELD_BITS, MAX_SPECIES_FIELDS};
use crate::compilers::battle::layout::highest;
use crate::compilers::battle::progression::SPECIES_PREFIX;
use crate::json::{Json, plain};
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, column, row};
use crate::studio::form::{CellForm, Element, Input, Row, Tone};
use crate::studio::page::Answer;

const NOTE: &str = "Numeric data every species has (Content > Species gives each species' values; a species that gives \
                    none has the default). The generation list's derived expressions read a field as species.NAME. Type \
                    a name, width or default to change it.";

const TABLE: &str = "table";
const NAME_COLUMN: usize = 1;
const WIDTH_COLUMN: usize = 2;
const DEFAULT_COLUMN: usize = 3;

/// Bits of a new field.
const NEW_WIDTH: i64 = 8;

/// The fields for a new species field.
const NEW_NAME: &str = "new.name";
const NEW_BITS: &str = "new.width";
const NEW_DEFAULT: &str = "new.default";
const ADD: &str = "new.add";

/// The panel.
pub struct SpeciesFieldsPanel {
   desk: Desk,
   table: NamedTable,
   rows: Vec<SpeciesFieldRow>,
   new: NewField,
}

/// What is typed for a new field.
struct NewField {
   name: String,
   width: i64,
   default: i64,
}

impl SpeciesFieldsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let tips = [
         "",
         "Remove the selected field and every species' value of it",
         "",
         "Earlier in the list",
         "Later in the list",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         table: NamedTable::new("species field", tips).without(&["add", "rename"]),
         rows: Vec::new(),
         new: NewField {
            name: String::new(),
            width: NEW_WIDTH,
            default: 0,
         },
      }
   }

   fn new_field(&self) -> Element {
      let new = &self.new;
      row(
         "new",
         vec![
            Element::line(NEW_NAME, "Name", &new.name)
               .with_hint("lower-case name, e.g. gender_ratio")
               .growing(),
            Element::number(NEW_BITS, "Width", new.width, 1, MAX_SPECIES_FIELD_BITS),
            Element::number(NEW_DEFAULT, "Default", new.default, 0, highest(new.width)),
            Element::button(ADD, "Add", "Add the field after the selected one"),
         ],
      )
   }

   fn field_table(&self) -> Element {
      let columns = [
         ("#", CellForm::Text),
         ("Name", CellForm::Edit),
         ("Width (bits)", CellForm::Edit),
         ("Default", CellForm::Edit),
         ("Highest", CellForm::Text),
         ("Species with their own", CellForm::Text),
         ("Read by", CellForm::Text),
      ];
      let shown = |(index, row): (usize, &SpeciesFieldRow)| {
         let field = &row.field;
         let cells = [
            index.to_string(),
            field.name.clone(),
            plain(&field.width),
            plain(&field.default),
            field.highest.to_string(),
            row.species.to_string(),
            row.readers.join(", "),
         ];
         let shown = Row::new(&field.name, cells)
            .with_cell_tip(WIDTH_COLUMN, format!("1-{MAX_SPECIES_FIELD_BITS} bits"));

         if field.is_default_stated {
            shown
         } else {
            shown
               .with_cell_tip(DEFAULT_COLUMN, "Not stated: the engine's 0")
               .with_cell_tone(DEFAULT_COLUMN, Tone::Faint)
         }
      };
      let rows = self.rows.iter().enumerate().map(shown).collect();
      Element::table(TABLE, self.table.chosen_text(), columns, rows).growing()
   }

   fn set(&mut self, name: &str, property: &str, text: &str) {
      let text = text.trim();
      let value = match text.parse::<i64>() {
         Ok(value) => value.into(),
         Err(_) if text.is_empty() && property == FIELD_PROPERTIES[1] => Json::Null,
         Err(_) => {
            self.desk.say(format!("{property}: a whole number"));
            return self.desk.touch();
         }
      };
      self.desk.edit("Species field", |project| {
         project.set_species_field(name, property, value)
      });
   }

   fn act(&mut self, action: TableAction) {
      match action {
         TableAction::Add => self.add(),
         TableAction::Remove(name) => {
            self.desk.edit("Remove species field", |project| {
               project.remove_species_field(&name)
            });
         }
         TableAction::Rename(old, new) => {
            let renamed = self.desk.edit("Rename species field", |project| {
               project.rename_species_field(&old, &new)
            });

            if renamed.is_some() {
               self.table.choose(new);
            }
         }
         TableAction::Move(name, distance) => {
            self.desk.edit("Move species field", |project| {
               project.move_species_field(&name, distance)
            });
         }
      }
   }

   fn add(&mut self) {
      let name = self.new.name.trim().to_string();
      let width = self.new.width;
      let default = Some(self.new.default).filter(|default| *default != 0);
      let place = self.table.place_after(&self.desk.project.species_field_names());
      let added = self.desk.edit("Add species field", |project| {
         project.add_species_field(&name, width, default.map(Json::from), place)
      });

      if added.is_some() {
         self.table.choose(name);
         self.new.name.clear();
      }
   }
}

impl Panel for SpeciesFieldsPanel {
   fn id(&self) -> &'static str {
      "species_fields"
   }

   fn title(&self) -> String {
      "Species fields".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let project = &self.desk.project;
      self.rows = project.species_field_rows().unwrap_or_default();
      self.table.follow(&project.species_field_names());
   }

   fn form(&self) -> Element {
      let count = format!(
         "{}/{MAX_SPECIES_FIELDS} species fields (the engine's limit); each up to {MAX_SPECIES_FIELD_BITS} bits; read \
          as {SPECIES_PREFIX}NAME",
         self.rows.len()
      );
      column(
         "species_fields",
         vec![
            Element::note("note", NOTE),
            Element::text("budget", count),
            self.field_table(),
            self.table.buttons(),
            self.new_field(),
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
            let property = column
               .checked_sub(NAME_COLUMN + 1)
               .and_then(|at| FIELD_PROPERTIES.get(at));

            if let Some(property) = property {
               self.set(name, property, text);
            }
         }
         (NEW_NAME, Input::Value(name)) => self.new.name = name.clone(),
         (NEW_BITS, _) => {
            self.new.width = input.number().unwrap_or(self.new.width);
            self.new.default = self.new.default.min(highest(self.new.width));
         }
         (NEW_DEFAULT, _) => self.new.default = input.number().unwrap_or(self.new.default),
         (ADD, _) => self.add(),
         _ => {
            if let Some(action) = self.table.input(&mut self.desk, TABLE, id, &input) {
               self.act(action);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if let Some(action) = self.table.answer(id, answer) {
         self.act(action);
      }
   }
}
