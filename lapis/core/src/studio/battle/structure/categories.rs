//! The panel of the move categories: the stats their damage uses, and where a damaging move's category comes from.

use std::rc::Rc;

use super::named_table::{NamedTable, TableAction};
use crate::battle::Kind as ListKind;
use crate::battle::structure::move_categories::{CategoryRow, CategorySource, TypeCategory};
use crate::compilers::battle::stats::MAX_CATEGORIES;
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, cell_choice, choices, column};
use crate::studio::form::{CellForm, Element, Input, Row};
use crate::studio::page::Answer;

const NOTE: &str = "A category's damage attacks with its offense stat against the target's defense stat (a category \
                    without them deals no formula damage). A move names its category (default: the first), or its \
                    type decides a damaging move's category.";
const SOURCE_TIP: &str = "By type: each type takes its moves' most common damaging category (a damaging move of \
                          another one takes its type's); by move: every move keeps its category";
const TYPE_NOTE: &str =
   "Category by type: a damaging move takes its type's category (a status move still names its own)";
const HIT_LABEL: &str = "A hit whose type is not its move's own (the move_type point changed it) takes that type's \
                         category";
const HIT_TIP: &str = "A move whose type changes when it is used: the category follows the type it hits with (the \
                       structure's hit_category_by_type; each type starts with its moves' most common damaging \
                       category)";

/// What the choice of where categories come from says.
const SOURCES: [(CategorySource, &str); 2] = [
   (CategorySource::Move, "the move (each move names its category)"),
   (CategorySource::Type, "its type (category_by_type)"),
];

const TABLE: &str = "table";
const SOURCE: &str = "mode";
const TYPE_TABLE: &str = "types";
const HITS: &str = "hit";
const HIT_TABLE: &str = "hits";

const NAME_COLUMN: usize = 1;
const DAMAGING_COLUMN: usize = 2;
const OFFENSE_COLUMN: usize = 3;
const DEFENSE_COLUMN: usize = 4;

/// The question for a new name.
const ASK_NAME: &str = "add";

/// The column of the category in the tables of the types and the hit types.
const SOURCE_CATEGORY_COLUMN: usize = 1;

/// The panel.
pub struct CategoriesPanel {
   desk: Desk,
   table: NamedTable,
}

impl CategoriesPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let tips = [
         "Add a non-damaging category",
         "Remove the selected one (nothing may name it)",
         "Rename it; moves and logic follow",
         "Lower index (the first is the moves' default)",
         "Higher index",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         table: NamedTable::new("category", tips),
      }
   }

   fn names(&self) -> Vec<String> {
      let rows = self.desk.project.categories().into_iter();
      rows.map(|row| row.name).collect()
   }

   fn category_table(&self, rows: &[CategoryRow]) -> Element {
      let mut stats = self.desk.project.damage_stats();

      for stat in rows.iter().flat_map(|row| [&row.offense, &row.defense]).flatten() {
         if !stats.contains(stat) {
            stats.push(stat.clone());
         }
      }

      let columns = [
         ("#", CellForm::Text),
         ("Name", CellForm::Edit),
         ("Damaging", CellForm::Check),
         ("Offense", CellForm::Choice(choices(&stats))),
         ("Defense", CellForm::Choice(choices(&stats))),
         ("Moves", CellForm::Text),
         ("Self-hit", CellForm::Text),
      ];
      let shown = |(index, row): (usize, &CategoryRow)| {
         let cells = [
            index.to_string(),
            row.name.clone(),
            row.is_damaging.to_string(),
            row.offense.clone().unwrap_or_default(),
            row.defense.clone().unwrap_or_default(),
            row.moves.to_string(),
            if row.is_self_hit { "yes" } else { "" }.to_string(),
         ];
         let line = Row::new(&row.name, cells);

         if row.is_damaging {
            line
         } else {
            line
               .with_cell_form(OFFENSE_COLUMN, CellForm::Text)
               .with_cell_form(DEFENSE_COLUMN, CellForm::Text)
         }
      };
      let rows = rows.iter().enumerate().map(shown).collect();
      Element::table(TABLE, self.table.chosen_text(), columns, rows).growing()
   }

   /// Where a damaging move's category comes from, with the tables of the types.
   fn sources(&self) -> Vec<Element> {
      let project = &self.desk.project;
      let source = project.category_source();
      let options = SOURCES.map(|(source, text)| (source.word(), text));
      let damaging = project.damaging_categories().unwrap_or_default();
      let label = "A damaging move's category comes from";
      let mut elements = vec![Element::choice(SOURCE, label, source.word(), options).with_tip(SOURCE_TIP)];

      if source == CategorySource::Type {
         let columns = [
            ("Type", CellForm::Text),
            ("Category", CellForm::Text),
            ("Damaging moves", CellForm::Text),
         ];
         let shown = |row: TypeCategory| {
            let category = row.category.unwrap_or_default();
            let form = cell_choice(&category, &damaging);
            Row::new(
               &row.type_name,
               [row.type_name.clone(), category, row.moves.to_string()],
            )
            .with_cell_form(SOURCE_CATEGORY_COLUMN, form)
         };
         let rows = project.type_categories().unwrap_or_default();
         let rows = rows.into_iter().map(shown).collect();
         elements.push(Element::note("types.note", TYPE_NOTE));
         elements.push(Element::table(TYPE_TABLE, "", columns, rows).growing());
         return elements;
      }

      let rows = project.hit_categories();
      elements.push(Element::check(HITS, HIT_LABEL, !rows.is_empty()).with_tip(HIT_TIP));

      if !rows.is_empty() {
         let columns = [("Hit type", CellForm::Text), ("Category", CellForm::Text)];
         let shown = |(name, category): (String, Option<String>)| {
            let category = category.unwrap_or_default();
            let form = cell_choice(&category, &damaging);
            Row::new(&name, [name.clone(), category]).with_cell_form(SOURCE_CATEGORY_COLUMN, form)
         };
         let rows = rows.into_iter().map(shown).collect();
         elements.push(Element::table(HIT_TABLE, "", columns, rows).growing());
      }

      elements
   }

   fn set_damage(&mut self, name: &str, offense: Option<&str>, defense: Option<&str>) {
      self.desk.edit("Category damage", |project| {
         project.set_category_damage(name, offense, defense)
      });
   }

   fn change_cell(&mut self, row: &CategoryRow, column: usize, text: &str) {
      let (offense, defense) = (row.offense.as_deref(), row.defense.as_deref());

      match column {
         NAME_COLUMN => {
            if let Some(action) = NamedTable::renamed(&row.name, text) {
               self.act(action);
            }
         }
         DAMAGING_COLUMN => {
            let stats = self.desk.project.damage_stats();
            let offense = stats.first().filter(|_| text == "true").map(String::as_str);
            let defense = stats.get(1).map(String::as_str).or(offense);
            self.set_damage(&row.name, offense, defense.filter(|_| offense.is_some()));
         }
         OFFENSE_COLUMN if row.is_damaging && offense != Some(text) => {
            self.set_damage(&row.name, Some(text), defense);
         }
         DEFENSE_COLUMN if row.is_damaging && defense != Some(text) => {
            self.set_damage(&row.name, offense, Some(text));
         }
         _ => {}
      }
   }

   fn act(&mut self, action: TableAction) {
      match action {
         TableAction::Add => self.desk.ask_name(ASK_NAME, "Add category", "Name:", ""),
         TableAction::Remove(name) => {
            self
               .desk
               .edit("Remove category", |project| project.remove_category(&name));
         }
         TableAction::Rename(old, new) => {
            let renamed = self.desk.edit("Rename category", |project| {
               project.rename_entry(ListKind::Categories, &old, &new)
            });

            if renamed.is_some() {
               self.table.choose(new);
            }
         }
         TableAction::Move(name, distance) => {
            self.desk.edit("Move category", |project| {
               project.move_entry(ListKind::Categories, &name, distance)
            });
         }
      }
   }
}

impl Panel for CategoriesPanel {
   fn id(&self) -> &'static str {
      "categories"
   }

   fn title(&self) -> String {
      self.desk.words("category")
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.table.follow(&self.names());
   }

   fn form(&self) -> Element {
      let rows = self.desk.project.categories();
      let budget = format!("{}/{MAX_CATEGORIES} categories", rows.len());
      let budget = if rows.len() > MAX_CATEGORIES {
         Element::problem("budget", budget)
      } else {
         Element::text("budget", budget)
      };
      let mut elements = vec![Element::note("note", NOTE), budget, self.category_table(&rows)];
      elements.extend(self.sources());
      elements.push(self.table.buttons());
      elements.push(self.desk.errors());
      column("categories", elements).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id, &input) {
         (TABLE, Input::EditCell(name, column, text)) => {
            let rows = self.desk.project.categories();

            if let Some(row) = rows.into_iter().find(|row| row.name == *name) {
               self.change_cell(&row, *column, text);
            }
         }
         (SOURCE, Input::Value(word)) => {
            if let Ok(source) = CategorySource::of(word) {
               self.desk.edit("Category mode", |project| {
                  project.set_category_source(source, None)
               });
            }
         }
         (TYPE_TABLE, Input::EditCell(name, _, category)) => {
            self.desk.edit("Type category", |project| {
               project.set_type_category(name, category)
            });
         }
         (HITS, _) => {
            self.desk.edit("Hit categories", |project| {
               project.use_hit_categories(input.flag(), None)
            });
         }
         (HIT_TABLE, Input::EditCell(name, _, category)) => {
            self.desk.edit("Hit type category", |project| {
               project.set_hit_category(name, category)
            });
         }
         _ => {
            if let Some(action) = self.table.input(&mut self.desk, TABLE, id, &input) {
               self.act(action);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if id != ASK_NAME {
         if let Some(action) = self.table.answer(id, answer) {
            self.act(action);
         }

         return;
      }

      let name = answer.value("name").unwrap_or_default();
      let place = self.table.place_after(&self.names());
      let added = self.desk.edit("Add category", |project| {
         project.add_category(name, (None, None), place)
      });

      if added.is_some() {
         self.table.choose(name.trim());
      }
   }
}
