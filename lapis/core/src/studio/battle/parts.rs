//! Parts several panels show: name lists with check boxes, texts of a record, point handlers and budgets.

use super::desk::{Desk, choices, column, row};
use crate::battle::holders::{NEW_CODE, PointHandler};
use crate::compilers::battle::pipelines::OwnerList;
use crate::json::Json;
use crate::studio::form::{CellForm, Element, Input, Kind, Row, Tone};
use crate::studio::page::Answer;

/// A list of names with a check box each. A ticked name that is not offered is added, so it still shows.
pub fn name_checks(id: &str, names: &[String], ticked: &[String]) -> Element {
   let odd = ticked.iter().filter(|name| !names.contains(name));
   let rows = names
      .iter()
      .chain(odd)
      .map(|name| Row::new(name, [name]).ticked(ticked.contains(name)))
      .collect();
   Element::rows(id, "", rows)
}

/// The ticked names after a check box of [`name_checks`] changed, in the order they are listed.
pub fn names_after(names: &[String], ticked: &[String], input: &Input) -> Option<Vec<String>> {
   let Input::CheckRow(changed, is_ticked) = input else {
      return None;
   };
   let odd = ticked.iter().filter(|name| !names.contains(name));
   let is_kept = |name: &&String| {
      if *name == changed {
         *is_ticked
      } else {
         ticked.contains(name)
      }
   };
   Some(names.iter().chain(odd).filter(is_kept).cloned().collect())
}

// -- texts of a record -----------------------------------------------------------------------------------------------

/// The key of a text that names a message.
const MESSAGE_KEY: &str = "message";

const TEXT_WORD: &str = "text";

/// What a new text says.
const NEW_TEXT: &str = "{user}";

/// Columns of the texts whose cells can be edited.
const TEXT_KIND_COLUMN: usize = 1;
const TEXT_VALUE_COLUMN: usize = 2;

/// The column of what the engine says about a text.
const TEXT_VERDICT_COLUMN: usize = 3;

/// A text of a record.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRow {
   /// The moment it is said at.
   pub slot: String,
   /// The text, an object that names a message, or null.
   pub value: Json,
   /// What the engine says about it, if something is wrong.
   pub problem: Option<String>,
}

/// The texts of a record such as a condition: one per slot, a text of its own or one of the messages.
#[derive(Clone, Debug, Default)]
pub struct TextsTable {
   chosen: String,
}

impl TextsTable {
   /// The table. With `fixed` slots, none can be added and each is a text.
   pub fn form(&self, id: &str, rows: &[TextRow], messages: &[String], fixed: bool) -> Element {
      // A message that is gone still shows.
      let gone = rows.iter().filter_map(|row| row.value.text(MESSAGE_KEY));
      let gone = gone.filter(|name| !messages.iter().any(|message| message == name));
      let names = messages.iter().map(String::as_str).chain(gone);
      let name_form = CellForm::Choice(choices(names));
      let kinds = if fixed {
         CellForm::Text
      } else {
         CellForm::Choice(choices([TEXT_WORD, MESSAGE_KEY]))
      };
      let columns = [
         ("Slot", CellForm::Text),
         ("Kind", kinds),
         ("Text or message", CellForm::Edit),
         ("Engine says", CellForm::Text),
      ];
      let message = |row: &TextRow| row.value.text(MESSAGE_KEY).map(str::to_string);
      let shown = |row: &TextRow| {
         let named = message(row);
         let kind = if named.is_some() { MESSAGE_KEY } else { TEXT_WORD };
         let verdict = match (&named, &row.value, &row.problem) {
            (Some(_), ..) => "engine message",
            (None, Json::Text(_), Some(problem)) => problem,
            (None, Json::Null, _) => "(none)",
            _ => "fine",
         };
         let is_wrong = named.is_none() && row.value.as_text().is_some() && row.problem.is_some();
         let is_message = named.is_some();
         let text = named.or(row.value.as_text().map(str::to_string));
         let cells = [&row.slot, kind, &text.unwrap_or_default(), verdict].map(str::to_string);
         let mut shown = Row::new(&row.slot, cells);

         if is_message {
            shown = shown.with_cell_form(TEXT_VALUE_COLUMN, name_form.clone());
         }

         if is_wrong {
            shown = shown
               .toned(Tone::Problem)
               .with_cell_tip(TEXT_VERDICT_COLUMN, verdict);
         }

         shown
      };
      let chosen = rows.iter().find(|row| row.slot == self.chosen);
      let table = Element::table(
         format!("{id}.table"),
         &self.chosen,
         columns,
         rows.iter().map(shown).collect(),
      );
      let mut elements = vec![table];
      let mut buttons = Vec::new();

      if !fixed {
         let tip = "A text slot: start, already, end, skip or a name the record's logic shows";
         buttons.push(Element::button(format!("{id}.add"), "Add text...", tip));
      }

      let remove = Element::button(format!("{id}.remove"), "Remove text", "Remove the selected text");
      buttons.push(remove.when(chosen.is_some()));
      elements.push(row(&format!("{id}.buttons"), buttons));
      column(&format!("{id}.texts"), elements)
   }

   /// Takes what the user did with an element of it; `part` is the end of the element's name, after "ID.". Gives the
   /// slot to change with its new value (null: none). `offered` are the slots a new text is proposed for.
   pub fn input(
      &mut self,
      desk: &mut Desk,
      id: &str,
      part: &str,
      input: &Input,
      (rows, messages, offered): (&[TextRow], &[String], &[String]),
   ) -> Option<(String, Json)> {
      let naming = |name: &str| Json::object([(MESSAGE_KEY, name.into())]);

      match (part, input) {
         ("table", Input::Value(slot)) => {
            self.chosen = slot.clone();
            None
         }
         ("table", Input::EditCell(slot, TEXT_KIND_COLUMN, kind)) => {
            let first = messages.first().map(String::as_str).unwrap_or_default();
            let is_message = kind == MESSAGE_KEY;
            let value = if is_message {
               naming(first)
            } else {
               NEW_TEXT.into()
            };
            self.chosen = slot.clone();
            Some((slot.clone(), value))
         }
         ("table", Input::EditCell(slot, TEXT_VALUE_COLUMN, text)) => {
            let is_message = rows
               .iter()
               .any(|row| row.slot == *slot && row.value.text(MESSAGE_KEY).is_some());
            let value = match text.trim() {
               "" => Json::Null,
               name if is_message => naming(name),
               _ => text.as_str().into(),
            };
            Some((slot.clone(), value))
         }
         ("remove", _) => Some((self.chosen.clone(), Json::Null)),
         ("add", _) => {
            desk.ask_choice(&format!("{id}.add"), "Add text", "Slot:", offered, true);
            None
         }
         _ => None,
      }
   }

   /// The slot to add, from the answer to the question of "Add text...".
   pub fn answer(&mut self, answer: &Answer) -> Option<(String, Json)> {
      let slot = answer.name("name")?;
      self.chosen = slot.to_string();
      Some((slot.to_string(), NEW_TEXT.into()))
   }
}

// -- point handlers --------------------------------------------------------------------------------------------------

const MANIFEST_TITLE: &str = "Manifest point handlers";
const LOGIC_TITLE: &str = "Point handlers (effect logic)";
const MANIFEST_NOTE: &str = "Each runs at a ruleset point (the text after `point NAME` of a .ceffect point member); \
                             the entry's other logic is on Logic > Effects.";
const LOGIC_NOTE: &str = "Each is a `point NAME` member of the entry's .ceffect logic (written into its logic block; \
                          a new block when it has none) and runs at a ruleset point whose sources take this kind. \
                          The entry's other logic is on Logic > Effects.";

const POINT_COLUMN: usize = 0;
const CODE_COLUMN: usize = 1;

/// Starts a comment in effect logic: such code is not put on one line.
const COMMENT_MARK: char = '#';

/// The point handlers of an entry.
pub struct HandlersBox {
   list: OwnerList,
   owner: Option<String>,
   chosen: Option<usize>,
}

/// Code on one line, unless it has comments.
fn one_line(code: &str) -> String {
   if code.contains(COMMENT_MARK) {
      return code.to_string();
   }

   let lines = code.lines().map(str::trim).filter(|line| !line.is_empty());
   lines.collect::<Vec<_>>().join(" ")
}

impl HandlersBox {
   /// The handlers of a list's entries.
   pub fn new(list: OwnerList) -> Self {
      Self {
         list,
         owner: None,
         chosen: None,
      }
   }

   /// Follows the entry shown.
   pub fn show(&mut self, owner: Option<&str>) {
      if self.owner.as_deref() != owner {
         self.owner = owner.map(str::to_string);
         self.chosen = None;
      }
   }

   fn handlers(&self, desk: &Desk) -> Option<Vec<PointHandler>> {
      let owner = self.owner.as_ref()?;
      desk.project.point_handlers(self.list, owner).ok()
   }

   /// The table with its buttons.
   pub fn form(&self, desk: &Desk) -> Element {
      let is_manifest = OwnerList::WITH_MANIFEST_HANDLERS.contains(&self.list);
      let (title, note) = if is_manifest {
         (MANIFEST_TITLE, MANIFEST_NOTE)
      } else {
         (LOGIC_TITLE, LOGIC_NOTE)
      };
      let handlers = self.handlers(desk);
      let is_there = handlers.is_some();
      let handlers = handlers.unwrap_or_default();
      let mut points = desk.project.point_choices(self.list);
      let odd = handlers.iter().map(|handler| &handler.point);
      let odd: Vec<String> = odd.filter(|point| !points.contains(point)).cloned().collect();
      points.extend(odd);
      let columns = [
         ("Point", CellForm::Choice(choices(&points))),
         ("Code (after point NAME)", CellForm::Edit),
      ];
      let rows = handlers.iter().enumerate();
      let rows = rows.map(|(at, handler)| {
         Row::new(at.to_string(), [handler.point.clone(), one_line(&handler.code)])
            .with_cell_tip(CODE_COLUMN, &handler.code)
      });
      let chosen = self.chosen.filter(|at| *at < handlers.len());
      let button = |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(chosen.is_some());
      let buttons = vec![
         Element::button(
            "handlers.add",
            "Add",
            "A handler of the first point it may handle, x1",
         )
         .when(is_there && !points.is_empty()),
         button("handlers.remove", "Remove", "Remove the selected handler"),
         button(
            "handlers.up",
            "Up",
            "Earlier (handlers of one point run in order)",
         ),
         button("handlers.down", "Down", "Later"),
      ];
      let chosen = chosen.map(|at| at.to_string()).unwrap_or_default();
      let table = Element::table("handlers.table", chosen, columns, rows.collect()).when(is_there);
      Element::section(
         "handlers",
         title,
         true,
         vec![
            Element::note("handlers.note", note),
            table,
            row("handlers.buttons", buttons),
         ],
      )
   }

   /// Takes what the user did with one of its elements. Tells whether it was one.
   pub fn input(&mut self, desk: &mut Desk, id: &str, input: &Input) -> bool {
      let Some(part) = id.strip_prefix("handlers.") else {
         return false;
      };
      let Some(owner) = self.owner.clone() else {
         return true;
      };
      let list = self.list;
      let at = self.chosen.map(|at| at as i64);
      let choices = desk.project.point_choices(list);

      match (part, input, at) {
         ("table", Input::Value(row), _) => self.chosen = row.parse().ok(),
         ("table", Input::EditCell(row, column, text), _) => {
            let index = row.parse().unwrap_or_default();
            let (label, change) = match *column {
               POINT_COLUMN => ("Point handler point", (Some(text.as_str()), None)),
               CODE_COLUMN => ("Point handler code", (None, Some(text.as_str()))),
               _ => return true,
            };
            let choices = change.0.is_some().then_some(choices.as_slice());
            desk.edit(label, |project| {
               project.set_point_handler(list, &owner, index, change, choices)
            });
         }
         ("add", ..) => {
            let Some(point) = choices.first() else {
               return true;
            };
            let handler = PointHandler {
               point: point.clone(),
               code: NEW_CODE.to_string(),
            };
            let added = desk.edit("Add point handler", |project| {
               project.add_point_handler(list, &owner, &handler, Some(&choices), None)
            });
            self.chosen = added.or(self.chosen);
         }
         ("remove", _, Some(at)) => {
            desk.edit("Remove point handler", |project| {
               project.remove_point_handler(list, &owner, at)
            });
         }
         ("up" | "down", _, Some(at)) => {
            let distance = if part == "up" { -1 } else { 1 };
            let moved = desk.edit("Move point handler", |project| {
               project.move_point_handler(list, &owner, at, distance)
            });

            if moved == Some(true) {
               self.chosen = usize::try_from(at + distance as i64).ok();
            }
         }
         _ => {}
      }

      true
   }
}

// -- budgets ---------------------------------------------------------------------------------------------------------

/// How much of something the engine holds is used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BudgetRow {
   /// What it is.
   pub label: String,
   /// What is used.
   pub used: i64,
   /// The most there can be.
   pub most: i64,
   /// More about it.
   pub note: String,
}

/// Everything, in percent.
const FULL: i64 = 100;

/// A bar for each budget, which says what it is and how much is used; one that is over shows as a problem.
pub fn budget_bars(id: &str, rows: &[BudgetRow]) -> Element {
   budget_bars_saying(id, rows, |budget| {
      format!("{} {}/{}", budget.label, budget.used, budget.most)
   })
}

/// A bar for each budget, with words of its own; one that is over shows as a problem.
pub fn budget_bars_saying(id: &str, rows: &[BudgetRow], words: impl Fn(&BudgetRow) -> String) -> Element {
   let bar = |(at, budget): (usize, &BudgetRow)| {
      let text = words(budget);
      let tip = if budget.note.is_empty() {
         &budget.label
      } else {
         &budget.note
      };
      let own_id = format!("{id}.{at}");

      if budget.used > budget.most {
         return Element::problem(own_id, text).with_tip(tip);
      }

      let part = budget.used.max(0) * FULL / budget.most.max(1);
      Element::new(Kind::Progress, own_id, text)
         .with_value(part)
         .with_tip(tip)
   };
   row(id, rows.iter().enumerate().map(bar).collect())
}
