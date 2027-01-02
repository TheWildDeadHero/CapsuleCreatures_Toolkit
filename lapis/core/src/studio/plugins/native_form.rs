//! A plugin's native panel as a page's elements: what the Python editor's `plugins/native.py` describes, and what it
//! calls the things a user does.

use std::collections::HashMap;

use crate::json::Json;
use crate::studio::form::{CellForm, Choice, Element, Input, Kind, MenuItem, Row, Tone};

/// Parts an id made here from the panel's own one in front of it.
const PART_MARK: char = '\u{1F}';

/// The end of the id of a group's title.
const TITLE_PART: &str = "title";

/// What the user did with parts of a form that the panel does not hear of, by their ids.
#[derive(Clone, Debug, Default)]
pub struct Kept {
   /// Whether sections are open.
   sections: HashMap<String, bool>,
   /// Whether rows are open, by their table and key.
   rows: HashMap<(String, String), bool>,
   /// The page in front of tabs.
   fronts: HashMap<String, String>,
   /// The chosen row of a table; the panel's own choice goes first.
   chosen: HashMap<String, String>,
}

fn text(node: &Json, key: &str) -> String {
   node.text(key).unwrap_or_default().to_string()
}

fn is_set(node: &Json, key: &str) -> bool {
   node.get(key).is_some_and(Json::is_true)
}

fn part(id: &str, name: impl std::fmt::Display) -> String {
   format!("{id}{PART_MARK}{name}")
}

/// Options as the form has them: the value and what the user reads.
fn options(node: &Json) -> Vec<(String, String)> {
   let own = node.entries("choices").iter();
   own.filter_map(|own| match own.as_array()?.as_slice() {
      [Json::Text(value), Json::Text(label)] => Some((value.clone(), label.clone())),
      _ => None,
   })
   .collect()
}

fn tone(node: &Json) -> Tone {
   match node.text("tone") {
      Some("faint") => Tone::Faint,
      Some("problem") => Tone::Problem,
      Some("warning") => Tone::Warning,
      _ => Tone::Plain,
   }
}

fn cell_form(cell: &Json) -> CellForm {
   match cell.text("kind") {
      Some("edit") => CellForm::Edit,
      Some("check") => CellForm::Check,
      Some("choice") => {
         let choices = options(cell).into_iter();
         CellForm::Choice(choices.map(|(key, label)| Choice { key, label }).collect())
      }
      _ => CellForm::Text,
   }
}

/// A control of the form with an id, and whether it and everything around it can be used.
fn found<'a>(node: &'a Json, id: &str) -> Option<&'a Json> {
   if node.text("id") == Some(id) {
      return Some(node);
   }

   node.entries("children").iter().find_map(|child| found(child, id))
}

impl Kept {
   fn is_open(&self, id: &str, at_first: bool) -> bool {
      self.sections.get(id).copied().unwrap_or(at_first)
   }

   fn rows(&self, id: &str, node: &Json) -> Vec<Row> {
      let all = node.entries("rows");
      let depth = |row: &Json| usize::try_from(row.integer("depth").unwrap_or_default()).unwrap_or_default();
      let show = |(at, row): (usize, &Json)| {
         let key = text(row, "key");
         let is_group = all.get(at + 1).is_some_and(|next| depth(next) > depth(row));
         let cells: Vec<&str> = row.entries("cells").iter().filter_map(Json::as_text).collect();
         let shown = Row::new(key.clone(), cells)
            .below(depth(row))
            .toned(tone(row))
            .with_tip(text(row, "tip"));

         if is_group {
            shown.grouping(self.rows.get(&(id.to_string(), key)).copied().unwrap_or(true))
         } else {
            shown
         }
      };
      all.iter().enumerate().map(show).collect()
   }

   /// The chosen row's key: the one the panel names, else the user's while it is there.
   fn chosen(&self, id: &str, node: &Json) -> String {
      let named = text(node, "value");

      if !named.is_empty() {
         return named;
      }

      let is_there = |key: &&String| {
         node
            .entries("rows")
            .iter()
            .any(|row| row.text("key") == Some(key))
      };
      self.chosen.get(id).filter(is_there).cloned().unwrap_or_default()
   }

   fn table(&self, id: &str, node: &Json) -> Element {
      let titles: Vec<&str> = node.entries("columns").iter().filter_map(Json::as_text).collect();
      let forms = node.entries("cells").iter().map(cell_form);
      let mut table = Element::table(
         id,
         self.chosen(id, node),
         titles.iter().copied().zip(forms),
         self.rows(id, node),
      );

      // A list without titles has no header.
      if titles.iter().all(|title| title.is_empty()) {
         table.columns.clear();
      }

      table
   }

   fn tabs(&self, id: &str, node: &Json, pages: Vec<Element>) -> Element {
      let titles = node.entries("titles").iter().filter_map(Json::as_text);
      let show = |(at, (title, page)): (usize, (&str, Element))| {
         let mut shown = Element::group(Kind::Column, part(id, at), vec![page]).growing();
         shown.label = title.to_string();
         shown
      };
      let pages: Vec<Element> = titles.zip(pages).enumerate().map(show).collect();
      let kept = self
         .fronts
         .get(id)
         .filter(|front| pages.iter().any(|page| page.id == **front));
      let front = kept
         .or(pages.first().map(|page| &page.id))
         .cloned()
         .unwrap_or_default();
      Element::group(Kind::Tabs, id, pages).with_value(front)
   }

   /// The elements for a panel's form.
   pub fn element(&self, node: &Json) -> Element {
      self.element_inside(node, true)
   }

   /// The element for a control; `enabled`: whether what it is in can be used.
   fn element_inside(&self, node: &Json, enabled: bool) -> Element {
      let id = text(node, "id");
      let label = text(node, "label");
      let value = text(node, "value");
      let number = |key: &str| node.integer(key).unwrap_or_default();
      let enabled = enabled && node.get("enabled").is_none_or(Json::is_true);
      let children: Vec<Element> = node
         .entries("children")
         .iter()
         .map(|child| self.element_inside(child, enabled))
         .collect();
      let holds_growing = children.iter().any(|child| child.grows);
      let group = |kind: Kind, children: Vec<Element>| Element::group(kind, id.clone(), children);

      // Each control, and whether it takes the room that is left when the form does not say.
      let (mut shown, grows) = match node.text("kind").unwrap_or_default() {
         "row" => (group(Kind::Row, children), holds_growing),
         "panes" => (group(Kind::Split, children), true),
         "scroll" => (group(Kind::Scroll, children), true),
         "group" => {
            let title = Element::heading(part(&id, TITLE_PART), label);
            let inside = std::iter::once(title).chain(children).collect();
            (group(Kind::Column, inside), holds_growing)
         }
         "section" => {
            let is_open = self.is_open(&id, is_set(node, "open"));
            (
               Element::section(id, label, is_open, children),
               is_open && holds_growing,
            )
         }
         "tabs" => (self.tabs(&id, node, children), true),
         "heading" => (Element::heading(id, label), false),
         "text" if tone(node) == Tone::Problem => (Element::problem(id, label), false),
         "text" => (Element::text(id, label).toned(tone(node)), false),
         "button" => (Element::new(Kind::Button, id, label), false),
         "menu" => {
            let items = options(node).into_iter();
            let items = items.map(|(key, label)| MenuItem::new(key, label)).collect();
            (Element::menu(id, label, items), false)
         }
         "check" => (Element::check(id, label, is_set(node, "value")), false),
         "choice" => (Element::choice(id, label, value, options(node)), false),
         "number" => {
            let field = Element::number(id, label, number("value"), number("lowest"), number("highest"));
            (field.in_unit(text(node, "unit")), false)
         }
         "slider" => {
            let mut slider = Element::number(id, label, number("value"), number("lowest"), number("highest"));
            slider.kind = Kind::Slider;
            (slider, false)
         }
         "line" => (
            Element::line(id, label, value).with_hint(text(node, "hint")),
            false,
         ),
         "lines" => {
            let kind = if is_set(node, "code") {
               Kind::Code
            } else {
               Kind::Lines
            };
            (Element::new(kind, id, label).with_value(value), true)
         }
         "color" => (Element::new(Kind::Color, id, label).with_value(value), false),
         "progress" => {
            let bar = Element::new(Kind::Progress, id, label);
            (bar.with_value(number("value")), false)
         }
         "table" => (self.table(&id, node), true),
         _ => (group(Kind::Column, children), holds_growing),
      };
      shown.tip = text(node, "tip");
      shown.enabled = enabled;
      shown.grows = node.get("grows").map_or(grows, Json::is_true);
      shown
   }

   /// What the panel hears of something the user did with a control of its form; nothing when only the editor
   /// remembers it, or when it changes nothing.
   pub fn event(&mut self, form: &Json, id: &str, input: &Input) -> Option<Json> {
      let node = found(form, id)?;
      let kind = node.text("kind").unwrap_or_default();
      let event = |action: &str, given: &[(&str, Json)]| {
         Some(Json::object([("id", id.into()), ("do", action.into())]).with(given))
      };

      match (kind, input) {
         ("button", Input::Press) => event("press", &[]),
         ("section", Input::Value(_)) => {
            self.sections.insert(id.to_string(), input.flag());
            None
         }
         ("tabs", Input::Value(front)) => {
            self.fronts.insert(id.to_string(), front.clone());
            None
         }
         ("table", Input::OpenRow(key, is_open)) => {
            self.rows.insert((id.to_string(), key.clone()), *is_open);
            None
         }
         ("table", Input::Value(key)) => {
            let is_new = self.chosen(id, node) != *key;
            self.chosen.insert(id.to_string(), key.clone());

            if !is_new || key.is_empty() {
               return None;
            }

            event("value", &[("value", key.as_str().into())])
         }
         ("table", Input::ActivateRow(key)) => event("activate", &[("value", key.as_str().into())]),
         ("table", Input::EditCell(row, column, text)) => event(
            "edit",
            &[
               ("value", text.as_str().into()),
               ("row", row.as_str().into()),
               ("column", i64::try_from(*column).ok()?.into()),
            ],
         ),
         ("menu", Input::Value(chosen)) => event("value", &[("value", chosen.as_str().into())]),
         (_, Input::Value(given)) => {
            let value: Json = match kind {
               "check" => input.flag().into(),
               "number" | "slider" => input.number()?.into(),
               _ => given.as_str().into(),
            };

            // A field that was left without a change says its value too.
            if node.get("value") == Some(&value) {
               return None;
            }

            event("value", &[("value", value)])
         }
         _ => None,
      }
   }
}
