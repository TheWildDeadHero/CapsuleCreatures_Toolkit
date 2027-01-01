//! The field placeholders and terms of a scripts manifest: two tables that are edited in place.

use super::script_page::{Change, Reaction};
use crate::compilers::field_placeholders::BindingKind;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::python_text::words;
use crate::scripts::ScriptProject;
use crate::scripts::placeholders::{LONGEST_NAME, PlaceholderRow};
use crate::studio::form::{CellForm, Choice, Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask};

/// The questions' names.
pub const ADD_PLACEHOLDER: &str = "scripts.add_placeholder";
/// The question for a new term.
pub const ADD_TERM: &str = "scripts.add_term";

/// Columns of the placeholders.
const NAME_COLUMN: usize = 0;
const KIND_COLUMN: usize = 1;
const VALUE_COLUMN: usize = 2;
const EXTRA_COLUMN: usize = 3;

/// Columns of the terms.
const WORD_COLUMN: usize = 1;
const PLURAL_COLUMN: usize = 2;

/// What is chosen in the tables.
#[derive(Clone, Debug, Default)]
pub struct Chosen {
   placeholder: String,
   term: String,
}

fn text_of(value: &Json) -> String {
   if value.is_null() {
      String::new()
   } else {
      plain(value)
   }
}

fn extra_text(row: &PlaceholderRow) -> String {
   let parts: Vec<String> = row
      .extra
      .iter()
      .map(|(key, value)| format!("{key} {}", plain(value)))
      .collect();
   parts.join(", ")
}

/// The panel.
pub fn elements(project: &ScriptProject, chosen: &Chosen) -> Vec<Element> {
   let placeholders = project.placeholder_rows();
   let terms = project.term_rows();
   let kinds = BindingKind::ALL.map(|kind| Choice {
      key: kind.key().to_string(),
      label: kind.key().to_string(),
   });
   let columns = [
      ("Placeholder", CellForm::Edit),
      ("Bound to", CellForm::Choice(kinds.to_vec())),
      ("Value", CellForm::Edit),
      ("Form / slot", CellForm::Edit),
      ("Prints (cells)", CellForm::Text),
      ("Uses", CellForm::Text),
   ];
   let placeholder_rows = placeholders.iter().map(|row| {
      let cells = [
         row.name.clone(),
         row.kind.map_or("", BindingKind::key).to_string(),
         text_of(&row.value),
         extra_text(row),
         row.cells.map(|cells| cells.to_string()).unwrap_or_default(),
         row.uses.to_string(),
      ];
      Row::new(row.name.clone(), cells)
   });
   let term_columns = [
      ("Concept", CellForm::Text),
      ("Word", CellForm::Edit),
      ("Plural", CellForm::Edit),
      ("Bound by", CellForm::Text),
      ("Uses", CellForm::Text),
   ];
   let term_rows = terms.iter().map(|term| {
      let bindings: Vec<String> = term.bindings.iter().map(|name| format!("{{{name}}}")).collect();
      let cells = [
         term.concept.clone(),
         text_of(&term.one),
         text_of(&term.many),
         bindings.join(", "),
         term.uses.to_string(),
      ];
      Row::new(term.concept.clone(), cells)
   });
   let has_placeholder = placeholders.iter().any(|row| row.name == chosen.placeholder);
   let has_term = terms.iter().any(|term| term.concept == chosen.term);
   let state = match project.compiled_placeholders() {
      Ok(_) => Element::note(
         "placeholder_state",
         format!("{} placeholder(s), {} term(s)", placeholders.len(), terms.len()),
      ),
      Err(problem) => Element::problem("placeholder_state", problem.message()),
   };
   vec![
      Element::check(
         "markup",
         "Field texts are markup ({name}, {prompt}, {@term})",
         project.has_markup(),
      ),
      Element::table(
         "placeholders",
         &chosen.placeholder,
         columns,
         placeholder_rows.collect(),
      )
      .growing(),
      Element::group(
         Kind::Row,
         "placeholder_buttons",
         vec![
            Element::button("add_placeholder", "Add...", "Declare a placeholder (a name slot)"),
            Element::button(
               "remove_placeholder",
               "Remove",
               "Remove the selected one (no text may use it)",
            )
            .when(has_placeholder),
            Element::button("placeholder_up", "Up", "").when(has_placeholder),
            Element::button("placeholder_down", "Down", "").when(has_placeholder),
         ],
      ),
      Element::text("terms_title", "Terms (fixed words: {@concept}, term bindings)"),
      Element::table("terms", &chosen.term, term_columns, term_rows.collect()).growing(),
      Element::group(
         Kind::Row,
         "term_buttons",
         vec![
            Element::button("add_term", "Add term...", ""),
            Element::button(
               "remove_term",
               "Remove term",
               "Remove the selected term (nothing may use it)",
            )
            .when(has_term),
         ],
      ),
      state,
   ]
}

/// The keys typed as "slot 1", "form many" or only their value.
fn typed_extra(kind: BindingKind, text: &str) -> Vec<(String, Json)> {
   let parts = text.split(',').map(words).filter(|part| !part.is_empty());
   parts
      .map(|part| {
         let own_key = kind.extra_key().unwrap_or_default();
         let key = if part.len() > 1 { part[0] } else { own_key };
         let value = part[part.len() - 1];
         (key.to_string(), number_or_text(value))
      })
      .collect()
}

fn number_or_text(text: &str) -> Json {
   let is_number = !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
   text
      .parse::<i64>()
      .ok()
      .filter(|_| is_number)
      .map_or_else(|| text.into(), Json::from)
}

fn typed_value(kind: BindingKind, text: &str) -> Json {
   if kind == BindingKind::Name {
      number_or_text(text.trim())
   } else {
      text.trim().into()
   }
}

fn set_placeholder(
   project: &mut ScriptProject,
   name: &str,
   kind: BindingKind,
   value: Json,
   extra: &[(String, Json)],
) -> Outcome<()> {
   let extra: Vec<(&str, Json)> = extra
      .iter()
      .map(|(key, value)| (key.as_str(), value.clone()))
      .collect();
   project.set_placeholder(name, kind.key(), value, &extra)
}

fn edit_placeholder(project: &mut ScriptProject, name: &str, column: usize, text: &str) -> Outcome<()> {
   if column == NAME_COLUMN {
      return if text.trim() == name {
         Ok(())
      } else {
         project.rename_placeholder(name, text).map(|_| ())
      };
   }

   let rows = project.placeholder_rows();
   let Some(row) = rows.iter().find(|row| row.name == name) else {
      return Ok(());
   };
   let own_kind = row.kind.unwrap_or(BindingKind::Name);
   let (value, extra) = (text_of(&row.value), extra_text(row));

   match column {
      // The value stays; the other keys belong to the old kind.
      KIND_COLUMN => match BindingKind::ALL.into_iter().find(|kind| kind.key() == text) {
         Some(kind) => set_placeholder(project, name, kind, typed_value(kind, &value), &[]),
         None => Ok(()),
      },
      VALUE_COLUMN => set_placeholder(
         project,
         name,
         own_kind,
         typed_value(own_kind, text),
         &typed_extra(own_kind, &extra),
      ),
      EXTRA_COLUMN => set_placeholder(
         project,
         name,
         own_kind,
         typed_value(own_kind, &value),
         &typed_extra(own_kind, text),
      ),
      _ => Ok(()),
   }
}

fn edit_term(project: &mut ScriptProject, concept: &str, column: usize, text: &str) -> Outcome<()> {
   let rows = project.term_rows();
   let Some(term) = rows.iter().find(|term| term.concept == concept) else {
      return Ok(());
   };
   let (word, plural) = (text_of(&term.one), text_of(&term.many));
   let (word, plural) = match column {
      WORD_COLUMN => (text, plural.trim()),
      PLURAL_COLUMN => (word.as_str(), text.trim()),
      _ => return Ok(()),
   };
   project.set_term(concept, word, Some(plural).filter(|plural| !plural.is_empty()))
}

/// Takes what the user did with the panel; nothing when the element is not one of its own. The label names a change
/// for Undo.
pub fn input(chosen: &mut Chosen, id: &str, input: &Input) -> Option<Reaction> {
   let step = |label: &str, change: Change| Some(Reaction::Change(label.to_string(), change));
   let (placeholder, term) = (chosen.placeholder.clone(), chosen.term.clone());

   match (id, input) {
      ("markup", Input::Value(_)) => {
         let on = input.flag();
         step("Markup", Box::new(move |project| project.set_markup(on)))
      }
      ("placeholders", Input::Value(name)) => {
         chosen.placeholder.clone_from(name);
         Some(Reaction::Shown)
      }
      ("terms", Input::Value(concept)) => {
         chosen.term.clone_from(concept);
         Some(Reaction::Shown)
      }
      ("placeholders", Input::EditCell(name, column, text)) => {
         let (name, column, text) = (name.clone(), *column, text.clone());

         if column == NAME_COLUMN && chosen.placeholder == name {
            chosen.placeholder = text.trim().to_string();
         }

         let label = if column == NAME_COLUMN {
            "Rename placeholder"
         } else {
            "Placeholder"
         };
         step(
            label,
            Box::new(move |project| edit_placeholder(project, &name, column, &text)),
         )
      }
      ("terms", Input::EditCell(concept, column, text)) => {
         let (concept, column, text) = (concept.clone(), *column, text.clone());
         step(
            "Term",
            Box::new(move |project| edit_term(project, &concept, column, &text)),
         )
      }
      ("add_placeholder", _) => Some(Reaction::Ask(Ask::form(
         ADD_PLACEHOLDER,
         "Add placeholder",
         "Add",
         vec![Element::line("name", "Name (lower case)", "")],
      ))),
      ("add_term", _) => Some(Reaction::Ask(Ask::form(
         ADD_TERM,
         "Add term",
         "Add",
         vec![
            Element::line("concept", "Concept (lower case)", ""),
            Element::line("word", "Word", ""),
         ],
      ))),
      ("remove_placeholder", _) => step(
         "Remove placeholder",
         Box::new(move |project| project.remove_placeholder(&placeholder)),
      ),
      ("placeholder_up" | "placeholder_down", _) => {
         let by = if id == "placeholder_up" { -1 } else { 1 };
         step(
            "Move placeholder",
            Box::new(move |project| project.move_placeholder(&placeholder, by).map(|_| ())),
         )
      }
      ("remove_term", _) => step("Remove term", Box::new(move |project| project.remove_term(&term))),
      _ => None,
   }
}

/// Takes the answer to one of the panel's questions; nothing when it is another's.
pub fn answer(id: &str, answer: &Answer) -> Option<Reaction> {
   let value = |key: &str| answer.value(key).map(str::to_string);

   match id {
      ADD_PLACEHOLDER => value("name").map(|name| {
         Reaction::Change(
            "Add placeholder".to_string(),
            Box::new(move |project| {
               let room = Json::from(LONGEST_NAME as i64);
               project.add_placeholder(&name, BindingKind::Name.key(), room, &[])
            }),
         )
      }),
      ADD_TERM => value("concept").zip(value("word")).map(|(concept, word)| {
         Reaction::Change(
            "Term".to_string(),
            Box::new(move |project| project.set_term(&concept, &word, None)),
         )
      }),
      _ => None,
   }
}
