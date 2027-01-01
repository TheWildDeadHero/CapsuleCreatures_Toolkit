//! The panel of the conditions: a tab for each kind with its records, above them how much of what the engine holds
//! they use.

mod record_form;

use std::rc::Rc;

use record_form::{field_label, field_value, record_fields};

use super::named_table::NamedTable;
use crate::battle::structure::conditions::{ConditionKind, condition_fields};
use crate::compilers::battle::pipelines::OwnerList;
use crate::json::Json;
use crate::studio::battle::parts::{BudgetRow, HandlersBox, TextRow, TextsTable, budget_bars};
use crate::studio::battle::{BattleSession, Desk, LIST_WIDTH, Manifest, Panel, column, row};
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::Answer;

const NOTE: &str = "A record keeps what the engine stores; its fields are templates the compiler turns into effect \
                    code (the record's own logic: Logic...). Texts take the placeholders their kind allows and \
                    {@term} words.";

const LIST: &str = "records";
const TABS: &str = "tabs";
const TEXTS: &str = "texts";

/// What the fields' element ids start with.
const FIELD_PREFIX: &str = "field.";

/// The questions of the panel.
const ASK_NAME: &str = "new";
const ASK_NEW_NAME: &str = "rename";

impl ConditionKind {
   /// The title of its tab, unless the game has a word of its own.
   fn title(self) -> &'static str {
      match self {
         Self::Status => "Statuses",
         Self::Weather => "Weathers",
         Self::Volatile => "Volatiles",
         Self::Side => "Side conditions",
         Self::Field => "Field conditions",
      }
   }

   /// The concept the game can have a word for.
   fn concept(self) -> Option<&'static str> {
      match self {
         Self::Status => Some("status"),
         Self::Weather => Some("weather"),
         _ => None,
      }
   }

   /// Its word with spaces, for titles and labels.
   fn spaced(self) -> String {
      self.word().replace('_', " ")
   }

   fn handler_list(self) -> Option<OwnerList> {
      match self {
         Self::Status => Some(OwnerList::Statuses),
         Self::Weather => Some(OwnerList::Weathers),
         Self::Volatile => Some(OwnerList::Volatiles),
         Self::Side => Some(OwnerList::SideConditions),
         Self::Field => None,
      }
   }
}

/// The records of a kind.
struct ConditionTab {
   kind: ConditionKind,
   records: NamedTable,
   texts: TextsTable,
   handlers: Option<HandlersBox>,
   text_rows: Vec<TextRow>,
   named_by: String,
}

impl ConditionTab {
   fn new(kind: ConditionKind) -> Self {
      Self {
         kind,
         records: NamedTable::new(kind.word(), [""; 5]),
         texts: TextsTable::default(),
         handlers: kind.handler_list().map(HandlersBox::new),
         text_rows: Vec::new(),
         named_by: String::new(),
      }
   }

   /// Reads what is known of the chosen record.
   fn refresh(&mut self, desk: &Desk) {
      let (project, kind) = (&desk.project, self.kind);
      self.records.follow(&project.condition_names(kind));
      let name = self.records.chosen();

      if let Some(handlers) = &mut self.handlers {
         handlers.show(name);
      }

      let Some(name) = name else {
         self.text_rows.clear();
         self.named_by.clear();
         return;
      };
      let texts = project.condition_texts(kind, name).unwrap_or_default();
      let texts = texts.into_iter().map(|text| TextRow {
         problem: text
            .value
            .as_text()
            .and_then(|_| project.condition_text_problem(kind, &text.value)),
         slot: text.slot,
         value: text.value,
      });
      self.text_rows = texts.collect();
      let mut named_by = match project.condition_uses(kind, name) {
         Ok(users) if users.is_empty() => "Named by: nothing (no effect logic yet)".to_string(),
         Ok(users) => format!("Named by: {}", users.join(", ")),
         Err(problem) => format!(
            "Named by: unknown while a source does not parse ({})",
            problem.message()
         ),
      };
      let scenarios = project.condition_scenarios(kind, name);

      if !scenarios.is_empty() {
         named_by.push_str(&format!("\nBench scenarios: {}", scenarios.join(", ")));
      }

      self.named_by = named_by;
   }

   fn record(&self, desk: &Desk) -> Option<Json> {
      desk.project.condition(self.kind, self.records.chosen()?).ok()
   }

   fn form(&self, desk: &Desk) -> Element {
      let rows = desk.project.condition_names(self.kind);
      let rows = rows.iter().map(|name| Row::new(name, [name])).collect();
      let is_chosen = self.records.chosen().is_some();
      let button = |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(is_chosen);
      let list = vec![
         Element::rows(LIST, self.records.chosen_text(), rows).growing(),
         row(
            "records.make",
            vec![
               Element::button("add", "New...", "Add a record"),
               button("copy", "Copy", "Add a copy of the selected record"),
               button("rename", "Rename...", "Rename it; the effect logic follows"),
            ],
         ),
         row(
            "records.change",
            vec![
               button("remove", "Delete", "Remove it (no effect logic may name it)"),
               button("up", "Up", "Lower engine index"),
               button("down", "Down", "Higher engine index"),
            ],
         ),
         button("logic", "Logic...", "Show its .ceffect logic on Logic > Effects"),
      ];
      let messages = desk.project.message_keys();
      let is_fixed = !self.kind.fixed_slots().is_empty();
      let record = self.record(desk);
      let mut fields = record_fields(desk, self.kind, record.as_ref());
      fields.push(Element::heading("texts.title", "Texts"));
      fields.push(self.texts.form(TEXTS, &self.text_rows, &messages, is_fixed));
      fields.extend(self.handlers.as_ref().map(|handlers| handlers.form(desk)));
      fields.push(Element::note("named_by", &self.named_by));
      let parts = vec![
         column("list", list).wide(LIST_WIDTH),
         Element::group(Kind::Scroll, "form", fields).growing(),
      ];
      Element::group(Kind::Split, "split", parts).growing()
   }

   fn set_field(&self, desk: &mut Desk, key: &str, value: Json) {
      let (kind, Some(name)) = (self.kind, self.records.chosen()) else {
         return;
      };
      let now = self.record(desk).and_then(|record| record.get(key).cloned());

      if now.unwrap_or_default() != value {
         desk.edit(&field_label(key), |project| {
            project.set_condition_field(kind, name, key, &value)
         });
      }
   }

   fn set_text(&self, desk: &mut Desk, slot: &str, value: &Json) {
      let (kind, Some(name)) = (self.kind, self.records.chosen()) else {
         return;
      };
      let own = self.text_rows.iter().find(|row| row.slot == slot);

      if own.map(|row| &row.value).unwrap_or(&Json::Null) != value {
         desk.edit("Condition text", |project| {
            project.set_condition_text(kind, name, slot, value)
         });
      }
   }

   fn add(&mut self, desk: &mut Desk, name: &str, copy_of: Option<&str>) {
      let kind = self.kind;
      let place = self.records.place_after(&desk.project.condition_names(kind));
      let added = desk.edit(&format!("New {}", kind.spaced()), |project| {
         project.add_condition(kind, name, copy_of, place)
      });

      if added.is_some() {
         self.records.choose(name.trim());
      }
   }

   fn input_text(&mut self, desk: &mut Desk, part: &str, input: &Input) {
      let messages = desk.project.message_keys();
      let mut free = self.kind.usual_slots();
      free.retain(|slot| self.text_rows.iter().all(|row| row.slot != *slot));
      let free: Vec<String> = free.into_iter().map(str::to_string).collect();
      let change = self
         .texts
         .input(desk, TEXTS, part, input, (&self.text_rows, &messages, &free));

      if let Some((slot, value)) = change {
         self.set_text(desk, &slot, &value);
      }
   }

   fn input(&mut self, desk: &mut Desk, id: &str, input: &Input) {
      let (kind, words) = (self.kind, self.kind.spaced());

      if let (LIST, Input::Value(name)) = (id, input) {
         self.records.choose(name);
         return;
      }

      if id == "add" {
         desk.ask_name(ASK_NAME, &format!("New {words}"), "Name:", "");
         return;
      }

      let Some(name) = self.records.chosen().map(str::to_string) else {
         return;
      };

      if let Some(part) = id.strip_prefix("texts.") {
         self.input_text(desk, part, input);
         return;
      }

      if let Some(field) = id.strip_prefix(FIELD_PREFIX) {
         let key = field.split('.').next().unwrap_or_default();
         let form = condition_fields(kind).iter().find(|(own, _)| *own == key);
         let record = self.record(desk);

         if let (Some((_, form)), Some(record)) = (form, record)
            && let Some(value) = field_value(desk, *form, record.get(key), field, input)
         {
            self.set_field(desk, key, value);
         }

         return;
      }

      match id {
         "copy" => self.add(desk, &format!("{name} copy"), Some(&name)),
         "rename" => desk.ask_name(ASK_NEW_NAME, "Rename", "New name:", &name),
         "remove" => {
            desk.edit(&format!("Delete {words}"), |project| {
               project.remove_condition(kind, &name)
            });
         }
         "up" | "down" => {
            let distance = if id == "up" { -1 } else { 1 };
            desk.edit(&format!("Move {words}"), |project| {
               project.move_condition(kind, &name, distance)
            });
         }
         "logic" => desk.open_logic(&format!("{}:{name}", kind.word())),
         _ => {
            if let Some(handlers) = &mut self.handlers {
               handlers.input(desk, id, input);
            }
         }
      }
   }

   fn answer(&mut self, desk: &mut Desk, id: &str, answer: &Answer) {
      let kind = self.kind;
      let given = answer.value("name").unwrap_or_default().trim();

      match id {
         ASK_NAME => self.add(desk, given, None),
         ASK_NEW_NAME => {
            let old = self.records.chosen_text();

            if given.is_empty() || given == old {
               return;
            }

            let renamed = desk.edit(&format!("Rename {}", kind.spaced()), |project| {
               project.rename_condition(kind, &old, given)
            });

            if renamed.is_some() {
               self.records.choose(given);
            }
         }
         _ => {
            if let Some((slot, value)) = self.texts.answer(answer) {
               self.set_text(desk, &slot, &value);
            }
         }
      }
   }
}

/// The panel.
pub struct ConditionsPanel {
   desk: Desk,
   tabs: [ConditionTab; 5],
   /// The tab at the front.
   front: usize,
}

impl ConditionsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
         tabs: ConditionKind::ALL.map(ConditionTab::new),
         front: 0,
      }
   }

   /// The title of a tab: the game's word when its data give one.
   fn tab_title(&self, kind: ConditionKind) -> String {
      let terms = self.desk.project.value("terms");
      let has_word = |concept: &&str| terms.as_ref().is_some_and(|terms| terms.has(concept));

      match kind.concept().filter(has_word) {
         Some(concept) => self.desk.words(concept),
         None => kind.title().to_string(),
      }
   }
}

impl Panel for ConditionsPanel {
   fn id(&self) -> &'static str {
      "conditions"
   }

   fn title(&self) -> String {
      "Conditions".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.tabs[self.front].refresh(&self.desk);
   }

   fn form(&self) -> Element {
      let budgets = self.desk.project.condition_budgets().into_iter();
      let budgets: Vec<BudgetRow> = budgets
         .map(|budget| BudgetRow {
            label: budget.label.to_string(),
            used: budget.used as i64,
            most: budget.most as i64,
            note: budget.note,
         })
         .collect();
      let shown = |(at, tab): (usize, &ConditionTab)| {
         let inside = (at == self.front).then(|| tab.form(&self.desk));
         let mut shown = column(tab.kind.word(), inside.into_iter().collect());
         shown.label = self.tab_title(tab.kind);
         shown
      };
      let tabs = self.tabs.iter().enumerate().map(shown).collect();
      let front = self.tabs[self.front].kind.word();
      column(
         "conditions",
         vec![
            Element::note("note", NOTE),
            budget_bars("budget", &budgets),
            Element::group(Kind::Tabs, TABS, tabs).with_value(front).growing(),
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      if id == TABS {
         let wanted = input.text().unwrap_or_default();
         let wanted = wanted.rsplit(['.', '/', ':']).next().unwrap_or_default();
         let tab = self.tabs.iter().position(|tab| tab.kind.word() == wanted);
         self.front = tab.unwrap_or(self.front);
      } else {
         self.tabs[self.front].input(&mut self.desk, id, &input);
      }

      self.refresh();
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.tabs[self.front].answer(&mut self.desk, id, answer);
      self.refresh();
   }

   fn choose(&mut self, what: &str) -> bool {
      let Some((kind, name)) = what.split_once(':') else {
         return false;
      };
      let Some(at) = self.tabs.iter().position(|tab| tab.kind.word() == kind) else {
         return false;
      };
      let names = self.desk.project.condition_names(self.tabs[at].kind);

      if !names.iter().any(|own| own == name) {
         return false;
      }

      self.front = at;
      self.tabs[at].records.choose(name);
      self.refresh();
      true
   }
}
