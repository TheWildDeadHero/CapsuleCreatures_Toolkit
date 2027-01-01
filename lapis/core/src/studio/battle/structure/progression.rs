//! The panel of progression: learning, experience, the size of the record, and how a new creature is made.

use std::rc::Rc;

use indexmap::IndexMap;

use super::turn::marked;
use crate::battle::Kind as ListKind;
use crate::battle::expressions::ExpressionNames;
use crate::battle::structure::generation::{GenerationRow, Way};
use crate::battle::structure::policies::{Policy, PolicyRow};
use crate::battle::structure::record::most_party_size;
use crate::compilers::battle::layout::MAX_MOVE_SLOTS;
use crate::compilers::battle::progression::{DERIVED_ELEMENT, MAX_GENERATION, WIDE_ORDERS};
use crate::json::{Json, plain};
use crate::studio::battle::logic::expression_code::{Draft, complete_word, expression_line};
use crate::studio::battle::{
   BattleSession, Desk, Manifest, NONE_TEXT, Panel, choice_of, chosen, column, row,
};
use crate::studio::form::{CellForm, Element, Input, Kind, Row, Tone};
use crate::studio::page::Completion;

/// What each setting of the policies is called, in their order.
const LEARN_TITLES: [&str; 2] = ["No free move slot", "Starting moves"];
const EXPERIENCE_TITLES: [&str; 3] = ["Shared by", "Received by", "Outsider bonus"];

/// The draw order of a wide range that states none.
const DEFAULT_ORDER: &str = "(engine default)";

const PARTY_SIZE: &str = "party_size";
const MOVE_SLOTS: &str = "move_slots";

/// The elements of the list, of the chosen entry and of the preview begin with these.
const ENTRIES: &str = "entries";
const ENTRY: &str = "entry";
const EXPRESSION: &str = "entry.expression";
const PREVIEW: &str = "preview";
const INPUTS: &str = "preview.inputs";
const VALUE_COLUMN: usize = 1;

/// The most elements the preview offers: a role holds no more.
const MAX_ELEMENT: i64 = 255;

/// The panel.
pub struct ProgressionPanel {
   desk: Desk,
   rows: Vec<GenerationRow>,
   /// The chosen entry.
   at: usize,
   /// The role of the next entry.
   new_role: String,
   /// What a preview reads, with the numbers typed in.
   inputs: IndexMap<String, i64>,
   /// The names an expression can use.
   names: ExpressionNames,
   /// What is typed for the chosen entry's expression.
   draft: Draft,
   species: Option<String>,
   element: i64,
   /// What the last preview gave.
   result: String,
   /// The edits all this was read after.
   read: Option<Vec<u64>>,
}

/// The words between an entry's role and its draws, and its draws.
fn way_and_draws(entry: &GenerationRow) -> (String, String) {
   let text = entry.text(0);
   let (_, rest) = text.split_once(": ").unwrap_or_default();
   let mut parts = rest.split(';');
   let way = parts.next().unwrap_or_default().to_string();
   let draws = text.split("; ").nth(1).unwrap_or_default().to_string();
   (way, draws)
}

/// The two numbers of a typed range; nothing for none. The error tells that they are none.
fn range_of(text: &str) -> Result<Option<(i64, i64)>, ()> {
   let parts: Vec<&str> = text.split_whitespace().collect();

   match parts[..] {
      [] => Ok(None),
      [low, high] => match (low.parse(), high.parse()) {
         (Ok(low), Ok(high)) => Ok(Some((low, high))),
         _ => Err(()),
      },
      _ => Err(()),
   }
}

fn range_text(range: Option<&Json>) -> String {
   let numbers = range.and_then(Json::as_array).into_iter().flatten();
   numbers.map(plain).collect::<Vec<_>>().join(" ")
}

impl ProgressionPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
         rows: Vec::new(),
         at: 0,
         new_role: String::new(),
         inputs: IndexMap::new(),
         names: ExpressionNames::default(),
         draft: Draft::default(),
         species: None,
         element: 0,
         result: String::new(),
         read: None,
      }
   }

   fn entry(&self) -> Option<&GenerationRow> {
      self.rows.get(self.at)
   }

   // -- the top ------------------------------------------------------------------------------------------------------

   fn policy(&self, policy: Policy, title: &str, titles: &[&str]) -> Element {
      let shown = |(row, title): (&PolicyRow, &&str)| {
         let id = format!("{}.{}", policy.key(), row.setting.key);
         let value = Some(&row.value).filter(|value| !value.is_null());
         let value = value.map(plain).unwrap_or_default();
         let choice = choice_of(&id, title, &value, row.setting.words.iter().copied());
         marked(choice, row.is_default)
      };
      let rows = self.desk.project.policy(policy);
      let elements = rows.iter().zip(titles).map(shown).collect();
      Element::section(policy.key(), title, true, elements)
   }

   fn record(&self) -> Element {
      let project = &self.desk.project;
      let most = most_party_size(&project.targets_or_usual()).unwrap_or(1);
      let (size, slots) = (project.party_size(), project.move_slots());
      let per_party = format!("Creatures per {}", self.desk.word("party"));
      Element::section(
         "record",
         "Record (also on the Record page)",
         true,
         vec![
            Element::number(PARTY_SIZE, per_party, size, 1, most.max(size)),
            Element::number(MOVE_SLOTS, "Move slots", slots, 1, MAX_MOVE_SLOTS),
         ],
      )
   }

   // -- the entries --------------------------------------------------------------------------------------------------

   fn list(&self) -> Vec<Element> {
      let project = &self.desk.project;
      let is_default = project.has_default_generation();
      let columns = ["#", "Role", "Fills it with", "Random draws", "Kind", "Problem"];
      let columns = columns.map(|title| (title, CellForm::Text));
      let shown = |(index, entry): (usize, &GenerationRow)| {
         let (way, draws) = way_and_draws(entry);
         let cells = [
            index.to_string(),
            entry.role.clone(),
            way.clone(),
            draws,
            entry.kind.clone().unwrap_or_default(),
            entry.problem.clone().unwrap_or_default(),
         ];
         let line = Row::new(index.to_string(), cells).with_tip(way);
         if is_default { line.toned(Tone::Faint) } else { line }
      };
      let rows = self.rows.iter().enumerate().map(shown).collect();
      let state = if is_default {
         "engine default (the manifest has no generation list)".to_string()
      } else {
         format!("{}/{MAX_GENERATION} entries", self.rows.len())
      };
      let button =
         |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(!self.rows.is_empty());
      vec![
         Element::text(
            "entries.title",
            "Generation of a new record, in random-draw order:",
         ),
         Element::note("entries.state", state),
         Element::table(ENTRIES, self.at.to_string(), columns, rows).growing(),
         row(
            "entries.buttons",
            vec![
               choice_of("new_role", "", &self.new_role, project.generation_roles()),
               Element::button(
                  "add",
                  "Add",
                  "Add a random entry for the role after the selected one",
               ),
               button("remove", "Remove", "Remove the selected entry"),
               button("up", "Up", "Draw earlier"),
               button("down", "Down", "Draw later"),
               Element::button("reset", "Engine default", "The engine's generation list"),
            ],
         ),
      ]
   }

   fn entry_form(&self) -> Element {
      let blank = GenerationRow::default();
      let entry = self.entry();
      let is_way = |way: Way| entry.is_some_and(|entry| entry.way == Some(way));
      let row_of = entry.unwrap_or(&blank);
      let text = |value: &Json| {
         let value = Some(value).filter(|value| !value.is_null());
         value.map(plain).unwrap_or_default()
      };
      let orders = WIDE_ORDERS.map(|(order, _)| order);
      let order_tip = format!(
         "Which half of a wide range is drawn first (default {})",
         orders[0]
      );
      let orders = std::iter::once(DEFAULT_ORDER).chain(orders);
      let is_random = is_way(Way::Random);
      let ExpressionNames {
         inputs: names,
         constants,
         ..
      } = &self.names;
      let is_wrong = |text: &str| self.names.problem(text).is_some();
      let expression = self
         .draft
         .shown(&self.at.to_string(), &row_of.expression, is_wrong);
      let problem = self
         .names
         .problem(expression.trim())
         .filter(|_| is_way(Way::Derived));
      let note = if is_way(Way::Derived) {
         format!("Reads: {}. Constants: {}", names.join(", "), constants.join(", "))
      } else {
         String::new()
      };
      let way = row_of.way.map(Way::key).unwrap_or_default();
      Element::section(
         "entry.part",
         "Selected entry",
         true,
         vec![
            choice_of(
               "entry.role",
               "Role",
               &row_of.role,
               self.desk.project.generation_roles(),
            )
            .when(entry.is_some()),
            choice_of("entry.way", "Fills it with", way, Way::ALL.map(Way::key)).when(entry.is_some()),
            row(
               "entry.bounds",
               vec![
                  Element::line("entry.low", "Random range", text(&row_of.bounds.0)).when(is_random),
                  Element::line("entry.high", "to", text(&row_of.bounds.1)).when(is_random),
               ],
            ),
            choice_of(
               "entry.order",
               "Draw order",
               row_of.order.as_deref().unwrap_or(DEFAULT_ORDER),
               orders,
            )
            .with_tip(order_tip)
            .when(row_of.is_wide),
            Element::line("entry.constant", "Constant", text(&row_of.value)).when(is_way(Way::Constant)),
            expression_line(EXPRESSION, "Derived", expression, Some(&self.names)).when(is_way(Way::Derived)),
            Element::problem("entry.problem", problem.unwrap_or_default()),
            Element::line("entry.range", "Derived range", range_text(row_of.range.as_ref()))
               .with_hint("the role's values")
               .when(is_way(Way::Derived)),
            Element::note("entry.reads", note),
         ],
      )
   }

   fn preview(&self) -> Element {
      let is_derived = self.entry().is_some_and(|entry| entry.way == Some(Way::Derived));
      let rows = self.inputs.iter();
      let rows = rows.map(|(name, value)| Row::new(name, [name.clone(), value.to_string()]));
      let columns = [("Input", CellForm::Text), ("Value", CellForm::Edit)];
      let species = self.desk.project.names(ListKind::Species).into_iter();
      let species = std::iter::once(NONE_TEXT.to_string()).chain(species);
      Element::section(
         PREVIEW,
         "Preview (derived entries: rules::derive())",
         true,
         vec![
            Element::table(INPUTS, "", columns, rows.collect())
               .growing()
               .when(is_derived),
            choice_of(
               "preview.species",
               "Species",
               self.species.as_deref().unwrap_or(NONE_TEXT),
               species,
            )
            .when(is_derived),
            row(
               "preview.run_row",
               vec![
                  Element::number("preview.element", "Element", self.element, 0, MAX_ELEMENT)
                     .when(is_derived),
                  Element::button(
                     "preview.run",
                     "Run",
                     "Evaluate the expression as the engine would",
                  ),
                  Element::text("preview.result", &self.result),
               ],
            ),
         ],
      )
      .growing()
   }

   // -- input --------------------------------------------------------------------------------------------------------

   /// Takes over the chosen species' values of its fields.
   fn take_species(&mut self) {
      let values = self.desk.project.species_inputs(self.species.as_deref());

      for (name, value) in values {
         if let Some(own) = self.inputs.get_mut(&name) {
            *own = value;
         }
      }
   }

   fn preview_input(&mut self, part: &str, input: &Input) {
      match (part, input) {
         ("inputs", Input::EditCell(name, VALUE_COLUMN, text)) => {
            let value = text.trim().parse::<i32>();

            if let (Some(own), Ok(value)) = (self.inputs.get_mut(name), value) {
               *own = value.into();
            }
         }
         ("species", Input::Value(name)) => {
            self.species = chosen(name).map(str::to_string);
            self.take_species();
         }
         ("element", _) => self.element = input.number().unwrap_or(self.element),
         ("run", _) => {
            let values = self.inputs.clone();
            let value = self.desk.project.preview_generation(
               self.at as i64,
               values,
               self.element,
               self.species.as_deref(),
            );
            self.result = value.map_or_else(|problem| problem.to_string(), |value| format!("= {value}"));
         }
         _ => {}
      }
   }

   fn set_expression(&mut self, text: &str, range: &str) {
      let at = self.at as i64;
      let Ok(range) = range_of(range) else {
         self
            .desk
            .say("The range is two whole numbers (or empty: the role's values).");
         return self.desk.touch();
      };
      self.desk.edit("Generation expression", |project| {
         project.set_generation_expression(at, text, range)
      });
   }

   /// Keeps an expression that is right; another one stays as it is typed until it is.
   fn expression_typed(&mut self, text: &str, entry: &GenerationRow) {
      self.draft = Draft::new(self.at.to_string(), text);
      let text = text.trim();

      if text != entry.expression && self.names.problem(text).is_none() {
         self.set_expression(text, &range_text(entry.range.as_ref()));
      }
   }

   fn entry_input(&mut self, part: &str, text: &str) {
      let Some(entry) = self.entry().cloned() else {
         return;
      };
      let at = self.at as i64;
      let text = text.trim();

      match part {
         "role" => {
            self
               .desk
               .edit("Generation role", |project| project.set_generation_role(at, text));
         }
         "way" => {
            self.desk.edit("Generation way", |project| {
               project.set_generation_way(at, Way::named(text)?)
            });
         }
         "low" | "high" => {
            let (low, high) = entry.bounds;
            let bounds = if part == "low" {
               (text.into(), high)
            } else {
               (low, text.into())
            };
            self.desk.edit("Generation range", |project| {
               project.set_generation_range(at, &bounds.0, &bounds.1)
            });
         }
         "order" => {
            let order = Some(text).filter(|order| *order != DEFAULT_ORDER);
            self.desk.edit("Generation draw order", |project| {
               project.set_generation_order(at, order)
            });
         }
         "constant" => match text.parse::<i64>().ok().filter(|value| *value >= 0) {
            Some(value) => {
               self.desk.edit("Generation constant", |project| {
                  project.set_generation_constant(at, value)
               });
            }
            None => {
               self.desk.say("A constant is a whole number.");
               self.desk.touch();
            }
         },
         "expression" => self.expression_typed(text, &entry),
         "range" => self.set_expression(&entry.expression, text),
         _ => {}
      }
   }

   fn move_entry(&mut self, distance: isize) {
      let at = self.at as i64;
      let moved = self.desk.edit("Move generation entry", |project| {
         project.move_generation_entry(at, distance)
      });

      if moved == Some(true) {
         self.at = self.at.saturating_add_signed(distance);
      }
   }

   fn list_input(&mut self, id: &str) {
      let at = self.at as i64;

      match id {
         "add" => {
            let role = self.new_role.clone();
            let place = (!self.rows.is_empty()).then_some(at + 1);
            let added = self.desk.edit("Add generation entry", |project| {
               project.add_generation_entry(&role, Way::Random, place)
            });
            self.at = added.unwrap_or(self.at);
         }
         "remove" => {
            self.desk.edit("Remove generation entry", |project| {
               project.remove_generation_entry(at)
            });
         }
         "up" => self.move_entry(-1),
         "down" => self.move_entry(1),
         "reset" => {
            self
               .desk
               .edit("Engine generation", |project| Ok(project.reset_generation()));
         }
         _ => {}
      }
   }

   fn set_record(&mut self, id: &str, value: i64) {
      let project = &self.desk.project;

      if id == PARTY_SIZE && value != project.party_size() {
         self.desk.edit("Party size", |project| {
            project.set_party_size(value, &project.targets_or_usual())
         });
      } else if id == MOVE_SLOTS && value != project.move_slots() {
         self
            .desk
            .edit("Move slots", |project| project.set_move_slots(value));
      }
   }
}

impl Panel for ProgressionPanel {
   fn id(&self) -> &'static str {
      "progression"
   }

   fn title(&self) -> String {
      "Progression".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let revisions = self.desk.revisions();

      if self.read.as_ref() == Some(&revisions) {
         return;
      }

      self.read = Some(revisions);
      let project = &self.desk.project;
      self.rows = project.generation_rows();
      self.at = self.at.min(self.rows.len().saturating_sub(1));
      let roles = project.generation_roles();
      let species = project.names(ListKind::Species);

      if !roles.contains(&self.new_role) {
         self.new_role = roles.into_iter().next().unwrap_or_default();
      }

      if !self.species.as_ref().is_some_and(|own| species.contains(own)) {
         self.species = None;
      }

      let names = project.derived_names();
      let inputs = names.inputs.iter().filter(|name| *name != DERIVED_ELEMENT);
      let has_same = inputs.clone().eq(self.inputs.keys());

      if !has_same {
         self.inputs = inputs.map(|name| (name.clone(), 0)).collect();
      }

      self.names = names;

      if !has_same {
         self.take_species();
      }
   }

   fn form(&self) -> Element {
      let top = row(
         "top",
         vec![
            self.policy(Policy::Learn, "Learning moves", &LEARN_TITLES),
            self.policy(Policy::Experience, "Experience", &EXPERIENCE_TITLES),
            self.record(),
         ],
      );
      let lower = Element::group(
         Kind::Split,
         "lower",
         vec![
            column("lower.entry", vec![self.entry_form()]).growing(),
            column("lower.preview", vec![self.preview()]).growing(),
         ],
      );
      let mut elements = vec![top];
      elements.extend(self.list());
      elements.extend([lower.growing(), self.desk.errors()]);
      column("progression", elements).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id.split_once('.'), &input) {
         (None, Input::Value(at)) if id == ENTRIES => {
            self.at = at.parse().unwrap_or(self.at);
            self.result.clear();
         }
         (None, Input::Value(role)) if id == "new_role" => self.new_role = role.clone(),
         (None, _) if id == PARTY_SIZE || id == MOVE_SLOTS => {
            if let Some(value) = input.number() {
               self.set_record(id, value);
            }
         }
         (None, _) => self.list_input(id),
         (Some((PREVIEW, part)), _) => self.preview_input(part, &input),
         (Some((ENTRY, part)), Input::Value(text)) => self.entry_input(part, text),
         (Some((part, key)), Input::Value(word)) => {
            if let Some(policy) = Policy::ALL.into_iter().find(|policy| policy.key() == part) {
               self.desk.edit("Progression", |project| {
                  project.set_policy(policy, key, Some(word))
               });
            }
         }
         _ => {}
      }
   }

   fn complete(&self, id: &str, text: &str, cursor: usize) -> Completion {
      if id == EXPRESSION {
         complete_word(&self.names.completion_words(), text, cursor)
      } else {
         Completion::default()
      }
   }
}
