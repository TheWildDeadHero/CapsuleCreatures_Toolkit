//! The table of the ruleset's modifier points: who holds each, whose handlers run, and what its value is kept to.

use crate::battle::pipelines::range_bound;
use crate::battle::points::{
   DEFAULT_HOLDER, POINTS_KEY, RESERVED_POINTS, add_point, point_names, point_sources, set_point,
};
use crate::compilers::ruleset::contract::HOLDERS;
use crate::json::{Json, plain};
use crate::studio::battle::{Desk, choices, column, row};
use crate::studio::form::{CellForm, Element, Input, Row};
use crate::studio::page::Answer;

const TABLE: &str = "points";
const ADD: &str = "point.add";
const REMOVE: &str = "point.remove";

const NAME_COLUMN: usize = 0;
const HOLDER_COLUMN: usize = 1;
const SOURCES_COLUMN: usize = 2;
const LOWEST_COLUMN: usize = 3;
const HIGHEST_COLUMN: usize = 4;
const USERS_COLUMN: usize = 5;

/// Between the sources of a point.
const SOURCE_SEPARATOR: char = ',';

/// The table of the points.
#[derive(Default)]
pub struct PointsView {
   chosen: Option<String>,
   rows: Vec<Row>,
   /// The state of the battle's documents the rows are of.
   seen: Vec<u64>,
}

fn note() -> String {
   let reserved = RESERVED_POINTS
      .map(|(name, text)| format!("{name}: {text}"))
      .join("; ");
   format!(
      "Sources run in the order listed, then their handlers; the point's range clamps its result once at the end. \
       Hover over Users to see what uses a point. Reserved point names (declare one to use it) - {reserved}"
   )
}

/// The line of a point with what hovering over its cells tells.
fn with_tips(row: Row, name: &str, users: &[String]) -> Row {
   let sources = point_sources().collect::<Vec<_>>().join(", ");
   let users = if users.is_empty() {
      "Nothing uses this point".to_string()
   } else {
      users.join("\n")
   };
   let row = row
      .with_cell_tip(SOURCES_COLUMN, format!("One of: {sources}"))
      .with_cell_tip(USERS_COLUMN, users);

   match RESERVED_POINTS.iter().find(|(own, _)| *own == name) {
      Some((name, text)) => row.with_cell_tip(NAME_COLUMN, format!("{name}: {text}")),
      None => row,
   }
}

fn rows_of(desk: &Desk) -> Vec<Row> {
   let ruleset = desk.project.ruleset().data();
   let rows = point_names(&ruleset).into_iter().map(|name| {
      let point = ruleset.get(POINTS_KEY).and_then(|points| points.get(&name));
      let holder = point.and_then(|point| point.get("holder"));
      let list = |key: &str| {
         let entries = point.map_or(&[][..], |point| point.entries(key));
         entries.iter().map(plain).collect::<Vec<_>>()
      };
      let range = list("range");
      let bound = |at: usize| range.get(at).cloned().unwrap_or_default();
      let users = desk.project.point_users(&name);
      let cells = [
         name.clone(),
         holder.map_or(DEFAULT_HOLDER.to_string(), plain),
         list("sources").join(", "),
         bound(0),
         bound(1),
         users.len().to_string(),
      ];
      with_tips(Row::new(&name, cells), &name, &users)
   });
   rows.collect()
}

impl PointsView {
   /// Follows the battle data.
   pub fn refresh(&mut self, desk: &Desk) {
      let now = desk.project.revisions();

      if self.seen != now {
         self.seen = now;
         self.rows = rows_of(desk);
      }

      let rows = &self.rows;
      self.chosen = self
         .chosen
         .take()
         .filter(|name| rows.iter().any(|row| row.key == *name));
   }

   /// Everything it shows.
   pub fn form(&self) -> Element {
      let columns = [
         ("Point", CellForm::Text),
         ("Holder", CellForm::Choice(choices(HOLDERS))),
         ("Sources (in order)", CellForm::Edit),
         ("Lowest", CellForm::Edit),
         ("Highest", CellForm::Edit),
         ("Users", CellForm::Text),
      ];
      let chosen = self.chosen.as_deref().unwrap_or_default();
      let add = Element::button(ADD, "Add point...", "Add a point (its id is the next one)");
      let remove = Element::button(
         REMOVE,
         "Remove point",
         "Remove the selected point (refused while a step or handler uses it)",
      );
      column(
         "points_page",
         vec![
            Element::note("points_note", note()),
            Element::table(TABLE, chosen, columns, self.rows.clone()).growing(),
            row("points_buttons", vec![add, remove.when(self.chosen.is_some())]),
         ],
      )
   }

   fn set(desk: &mut Desk, name: &str, key: &str, value: &Json) {
      let is_same = {
         let ruleset = desk.project.ruleset().data();
         let point = ruleset.get(POINTS_KEY).and_then(|points| points.get(name));
         point.and_then(|point| point.get(key)) == Some(value)
      };

      if is_same {
         return;
      }

      let label = format!("Point {key}");
      desk.edit(&label, |project| {
         project
            .ruleset()
            .edit(&label, |ruleset| set_point(ruleset, name, key, value))
      });
   }

   fn cell_edited(&self, desk: &mut Desk, name: &str, column: usize, text: &str) {
      match column {
         HOLDER_COLUMN => Self::set(desk, name, "holder", &text.into()),
         SOURCES_COLUMN => {
            let sources = text.split(SOURCE_SEPARATOR).map(str::trim);
            let sources = Json::array(sources.filter(|source| !source.is_empty()));
            Self::set(desk, name, "sources", &sources);
         }
         LOWEST_COLUMN | HIGHEST_COLUMN => {
            let row = self.rows.iter().find(|row| row.key == name);
            let other = |column: usize| row.map_or("", |row| row.cells[column].as_str());
            let (lowest, highest) = if column == LOWEST_COLUMN {
               (text, other(HIGHEST_COLUMN))
            } else {
               (other(LOWEST_COLUMN), text)
            };

            if lowest.trim().is_empty() || highest.trim().is_empty() {
               desk.say("A point's range needs both ends.");
               desk.touch();
               return;
            }

            let range = Json::Array(vec![range_bound(lowest), range_bound(highest)]);
            Self::set(desk, name, "range", &range);
         }
         _ => {}
      }
   }

   /// Takes what the user did with one of its elements. Tells whether it was one.
   pub fn input(&mut self, desk: &mut Desk, id: &str, input: &Input) -> bool {
      match (id, input, self.chosen.clone()) {
         (TABLE, Input::Value(name), _) => self.chosen = Some(name.clone()),
         (TABLE, Input::EditCell(name, column, text), _) => self.cell_edited(desk, name, *column, text),
         (TABLE, ..) => {}
         (ADD, ..) => desk.ask_name(ADD, "Add point", "Name (lower-case):", ""),
         (REMOVE, _, Some(name)) => {
            desk.edit("Remove point", |project| {
               project.remove_point(&name, "Remove point")
            });
         }
         _ => return false,
      }

      true
   }

   /// Takes the answer to the question for a new point's name.
   pub fn answer(&mut self, desk: &mut Desk, id: &str, answer: &Answer) {
      let Some(name) = answer.name("name").filter(|_| id == ADD) else {
         return;
      };
      let label = "Add point";
      let added = desk.edit(label, |project| {
         project.ruleset().edit(label, |ruleset| {
            add_point(ruleset, name, DEFAULT_HOLDER, &Json::Array(Vec::new()), None)
         })
      });

      if added.is_some() {
         self.chosen = Some(name.to_string());
      }
   }
}
