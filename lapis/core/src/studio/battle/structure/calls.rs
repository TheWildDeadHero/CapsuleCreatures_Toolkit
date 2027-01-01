//! The panel of the contact lists and the call methods.

use std::rc::Rc;

use crate::battle::Kind;
use crate::battle::structure::calls::{
   ACCEPTS_KEY, ARRIVAL_FIELDS, ARRIVAL_MOMENTS, ARRIVES_KEY, CAPACITY_KEY, CHECK_KEY, CallChange, CallKind,
   DIRECTION_KEY, LIST_FIELDS, METHOD_FIELDS, NEW_CAPACITY, OUT_OF_FIELDS,
};
use crate::compilers::battle::call::{
   CALL_PARTS, DEFAULT_OUT_OF, DIRECTIONS, EVENTS, INCOMING, MAX_CAPACITY, MAX_LABEL_CHARS, MOMENTS, RECORDS,
};
use crate::compilers::battle::call_preview::Call;
use crate::json::{Json, plain};
use crate::studio::battle::{
   BattleSession, Desk, Manifest, NONE_TEXT, Panel, choice_of, chosen, column, cut, row,
};
use crate::studio::form::{CellForm, Element, Input, Kind as Shape, Row};
use crate::studio::page::Answer;

const NOTE: &str = "A contact list keeps creatures outside the party and the boxes; a call method is a rule for \
                    reaching one of them. What they are (a phone, letters, a whistle) is the game's: scripts use \
                    them with `contact`. Values are numbers or expressions over the contact (callee), the first \
                    party member (caller), the call, the context values, flags and variables.";

/// The methods' fields with their labels, and what an empty one means.
const METHOD_LABELS: [(&str, &str, &str); METHOD_FIELDS.len()] = [
   ("label", "Label", ""),
   ("list", "Contact list", ""),
   (DIRECTION_KEY, "Direction", ""),
   (CHECK_KEY, "Check (step effect)", ""),
   ("requires", "Condition", "(always) or e.g. callee.level >= 10"),
   ("odds", "Odds", "(always) or e.g. 50 + calls"),
   ("out_of", "Odds out of", ""),
   ("fee", "Fee", "(free) or e.g. callee.level * 10"),
   (ARRIVES_KEY, "An answered contact sets out and arrives", ""),
   (
      ARRIVAL_FIELDS[0],
      "Arrives after (steps)",
      "(at once) or e.g. 200",
   ),
   (ARRIVAL_FIELDS[1], "Arrival odds", "(always) or e.g. 90"),
   (ARRIVAL_FIELDS[2], "Arrival odds out of", ""),
   ("rest", "Rest (steps)", "(none) or e.g. 100"),
];

/// The same for what may join a list.
const ACCEPTS_HINT: &str = "(every creature) or e.g. alike < 2";

/// What the events' scripts run for.
const EVENT_LABELS: [&str; EVENTS.len()] = ["A call rings", "A contact arrived", "A contact was lost"];

/// The column of a change's value.
const VALUE_COLUMN: usize = 2;

/// The most odds can be out of.
const MAX_OUT_OF: i64 = 0xFFFF;

/// The highest level a record holds.
const MAX_LEVEL: i64 = 0xFF;

/// The field that is a name for the player.
const LABEL_KEY: &str = "label";

/// The level of the preview's creature at first.
const PREVIEW_LEVEL: i64 = 10;

/// The first id parts of the two boxes.
const KINDS: [(CallKind, &str); 2] = [(CallKind::Lists, "lists"), (CallKind::Methods, "methods")];

/// The entries of a kind and the one shown.
#[derive(Default)]
struct Shown {
   names: Vec<String>,
   name: Option<String>,
}

impl Shown {
   fn follow(&mut self, names: Vec<String>) {
      if self.name.as_ref().is_none_or(|name| !names.contains(name)) {
         self.name = names.first().cloned();
      }

      self.names = names;
   }
}

/// The panel.
pub struct CallsPanel {
   desk: Desk,
   lists: Shown,
   methods: Shown,
   list: Vec<(&'static str, Json)>,
   method: Vec<(&'static str, Json)>,
   changes: Vec<CallChange>,
   /// The row of the chosen change.
   change: Option<usize>,
   /// The moment, the role and the value of a new change.
   new_change: [String; 3],
   roles: Vec<String>,
   scripts: Vec<String>,
   species: String,
   level: i64,
   preview: String,
}

/// Every word expressions read.
fn readable_words() -> String {
   let records = RECORDS.iter().map(|record| format!("{record}.ROLE"));
   let others = CALL_PARTS.iter().chain(&["flag.NAME", "var.NAME"]);
   let words: Vec<String> = records.chain(others.map(ToString::to_string)).collect();
   words.join(", ")
}

/// A line for an expression.
fn expression_line(id: String, label: &str, value: String, empty: &str) -> Element {
   Element::line(id, label, value)
      .with_hint(empty)
      .with_tip(readable_words())
}

fn field<'a>(fields: &'a [(&'static str, Json)], key: &str) -> Option<&'a Json> {
   fields.iter().find(|(own, _)| *own == key).map(|(_, value)| value)
}

impl CallsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
         lists: Shown::default(),
         methods: Shown::default(),
         list: Vec::new(),
         method: Vec::new(),
         changes: Vec::new(),
         change: None,
         new_change: Default::default(),
         roles: Vec::new(),
         scripts: Vec::new(),
         species: String::new(),
         level: PREVIEW_LEVEL,
         preview: String::new(),
      }
   }

   fn shown(&self, kind: CallKind) -> &Shown {
      match kind {
         CallKind::Lists => &self.lists,
         CallKind::Methods => &self.methods,
      }
   }

   fn shown_mut(&mut self, kind: CallKind) -> &mut Shown {
      match kind {
         CallKind::Lists => &mut self.lists,
         CallKind::Methods => &mut self.methods,
      }
   }

   fn has_arrival(&self) -> bool {
      field(&self.method, ARRIVES_KEY).is_some_and(Json::is_true)
   }

   /// The moments a new change can be at.
   fn moments(&self) -> Vec<&'static str> {
      let has_arrival = self.has_arrival();
      let mut moments = MOMENTS.to_vec();
      moments.retain(|moment| has_arrival || !ARRIVAL_MOMENTS.contains(moment));
      moments
   }

   /// Reads the entries shown.
   fn read_shown(&mut self) {
      let project = &self.desk.project;
      let list = self.lists.name.as_ref();
      let list = list.and_then(|name| project.contact_list(name).ok());
      self.list = list.map(Vec::from).unwrap_or_default();
      let method = self.methods.name.as_ref();
      self.method = method
         .and_then(|name| project.call_method(name).ok())
         .unwrap_or_default();
      self.changes = method
         .and_then(|name| project.call_changes(name).ok())
         .unwrap_or_default();
      self.change = self.change.filter(|at| *at < self.changes.len());
      let moments = self.moments();

      if !moments.contains(&self.new_change[0].as_str()) {
         self.new_change[0] = moments.first().map(ToString::to_string).unwrap_or_default();
      }

      if !self.roles.contains(&self.new_change[1]) {
         self.new_change[1] = self.roles.first().cloned().unwrap_or_default();
      }

      self.show_preview();
   }

   fn show_preview(&mut self) {
      let project = &self.desk.project;
      self.preview = match &self.methods.name {
         Some(name) if !self.species.is_empty() => {
            let record = project.test_contact(&self.species, self.level, &[]);
            let parts = [CALL_PARTS[1], CALL_PARTS[2]].map(|part| (part.to_string(), 1));
            let call = Call {
               callee: record.clone(),
               caller: Some(record),
               parts: parts.into_iter().collect(),
               ..Call::default()
            };
            let preview = project.preview_call(name, &call);
            preview.map(|preview| preview.text()).unwrap_or_default()
         }
         _ => String::new(),
      };
   }

   /// The top of a box: which entry it shows, its name, and its buttons.
   fn entry_rows(&self, kind: CallKind, prefix: &str) -> Vec<Element> {
      let shown = self.shown(kind);
      let word = kind.word();
      let name = shown.name.clone().unwrap_or_default();
      let is_there = shown.name.is_some();
      let is_ready = kind == CallKind::Lists || !self.lists.names.is_empty();
      let can_add = is_ready && (shown.names.len() as i64) < kind.most();
      let id = |part: &str| format!("{prefix}.{part}");
      let button = |part: &str, label: &str, tip: String, is_on: bool| {
         Element::button(id(part), label, tip).when(is_on)
      };
      let title = word[..1].to_uppercase() + &word[1..];
      let is_first = shown.names.first() == shown.name.as_ref();
      let is_last = shown.names.last() == shown.name.as_ref();
      vec![
         choice_of(&id("which"), &title, &name, shown.names.clone()).when(is_there),
         row(
            &id("buttons"),
            vec![
               button("add", "Add", format!("Add a {word} after the others"), can_add),
               button("remove", "Remove", format!("Remove this {word}"), is_there),
               button("up", "Up", format!("Move this {word} up"), is_there && !is_first),
               button(
                  "down",
                  "Down",
                  format!("Move this {word} down"),
                  is_there && !is_last,
               ),
            ],
         ),
         Element::line(id("name"), "Name", name).when(is_there),
      ]
   }

   fn list_box(&self) -> Element {
      let is_there = !self.list.is_empty();
      let value = |key: &str| field(&self.list, key).map(plain).unwrap_or_default();
      let capacity = field(&self.list, CAPACITY_KEY).and_then(Json::as_integer);
      let mut rows = self.entry_rows(CallKind::Lists, "lists");
      rows.extend([
         Element::line("lists.field.label", "Label", value(LIST_FIELDS[0])).when(is_there),
         Element::number(
            "lists.field.capacity",
            "Holds",
            capacity.unwrap_or(NEW_CAPACITY),
            1,
            MAX_CAPACITY,
         )
         .when(is_there),
         expression_line(
            "lists.field.accepts".to_string(),
            "Accepts",
            value(ACCEPTS_KEY),
            ACCEPTS_HINT,
         )
         .when(is_there),
      ]);
      Element::section("lists", "Contact lists", true, rows)
   }

   fn event_box(&self) -> Element {
      let choice = |(event, label): (&str, &str)| {
         let script = self.desk.project.call_script(event);
         let names = std::iter::once(NONE_TEXT.to_string()).chain(self.scripts.iter().cloned());
         let script = script.unwrap_or(NONE_TEXT.to_string());
         choice_of(&format!("event.{event}"), label, &script, names).when(!self.list.is_empty())
      };
      let choices = EVENTS.into_iter().zip(EVENT_LABELS).map(choice).collect();
      Element::section("events", "Events (scripts)", true, choices)
   }

   fn method_field(&self, key: &str, label: &str, empty: &str) -> Element {
      let id = format!("methods.field.{key}");
      let given = field(&self.method, key);
      let value = given.map(plain).unwrap_or_default();
      let is_incoming = field(&self.method, DIRECTION_KEY).and_then(Json::as_text) == Some(INCOMING);
      let odds = OUT_OF_FIELDS.iter().find(|(own, _)| *own == key);
      let has_odds =
         odds.is_none_or(|(_, odds)| field(&self.method, odds).is_some_and(|odds| *odds != "".into()));
      let is_used = match key {
         CHECK_KEY => is_incoming,
         "fee" => !is_incoming,
         key if ARRIVAL_FIELDS.contains(&key) => self.has_arrival(),
         _ => true,
      };
      let element = match key {
         "label" => Element::line(id, label, value),
         "list" => choice_of(&id, label, &value, self.lists.names.clone()),
         DIRECTION_KEY => choice_of(&id, label, &value, DIRECTIONS),
         CHECK_KEY => choice_of(&id, label, &value, self.desk.project.step_effect_names()),
         ARRIVES_KEY => Element::check(id, label, self.has_arrival()),
         _ if odds.is_some() => {
            let out_of = given.and_then(Json::as_integer).unwrap_or(DEFAULT_OUT_OF);
            Element::number(id, label, out_of, 1, MAX_OUT_OF)
         }
         _ => expression_line(id, label, value, empty),
      };
      element.when(!self.method.is_empty() && is_used && has_odds)
   }

   fn change_rows(&self) -> Vec<Element> {
      let columns = [
         ("When", CellForm::Text),
         ("Role", CellForm::Text),
         ("New value", CellForm::Edit),
      ];
      let rows = self.changes.iter().enumerate();
      let rows = rows.map(|(at, own)| {
         Row::new(
            at.to_string(),
            [own.moment, own.role.as_str(), own.value.as_str()],
         )
      });
      let chosen = self.change.map(|at| at.to_string()).unwrap_or_default();
      let can_add = !self.method.is_empty() && !self.roles.is_empty();
      let [moment, role, value] = &self.new_change;
      vec![
         Element::heading("changes.title", "What a call writes into the contact's record"),
         Element::table("changes", chosen, columns, rows.collect()),
         row(
            "change.row",
            vec![
               choice_of("change.moment", "", moment, self.moments()).when(can_add),
               choice_of("change.role", "", role, self.roles.clone()).when(can_add),
               Element::line("change.value", "", value)
                  .with_hint("e.g. callee.ROLE + 1")
                  .when(can_add)
                  .growing(),
            ],
         ),
         row(
            "change.buttons",
            vec![
               Element::button("change.add", "Add", "Add this change").when(can_add),
               Element::button("change.remove", "Remove", "Remove the selected change")
                  .when(can_add && self.change.is_some()),
            ],
         ),
      ]
   }

   fn method_box(&self) -> Element {
      let mut rows = self.entry_rows(CallKind::Methods, "methods");
      let fields = METHOD_LABELS.iter();
      rows.extend(fields.map(|(key, label, empty)| self.method_field(key, label, empty)));
      rows.extend(self.change_rows());
      let species = self.desk.project.names(Kind::Species);
      rows.extend([
         row(
            "preview.row",
            vec![
               choice_of("preview.species", "A call to", &self.species, species).growing(),
               Element::number("preview.level", "level", self.level, 1, MAX_LEVEL),
            ],
         ),
         Element::text("preview", &self.preview),
      ]);
      Element::section("methods", "Call methods", true, rows)
   }

   fn entry_input(&mut self, kind: CallKind, part: &str, input: &Input) {
      let word = kind.word();
      let shown = self.shown(kind).name.clone();

      match (part, input, shown) {
         ("which", Input::Value(name), _) => {
            self.shown_mut(kind).name = Some(name.clone());
            self.read_shown();
         }
         ("add", ..) => {
            let name = self.desk.project.new_call_name(kind);
            let added = self.desk.edit(&format!("Add {word}"), |project| match kind {
               CallKind::Lists => project.add_contact_list(&name, NEW_CAPACITY),
               CallKind::Methods => project.add_call_method(&name, None),
            });

            if added.is_some() {
               self.shown_mut(kind).name = Some(name);
            }
         }
         ("remove", _, Some(name)) => {
            self.desk.edit(&format!("Remove {word}"), |project| {
               project.remove_call_entry(kind, &name)
            });
         }
         ("up" | "down", _, Some(name)) => {
            let distance = if part == "up" { -1 } else { 1 };
            self.desk.edit(&format!("Move {word}"), |project| {
               project.move_call_entry(kind, &name, distance)
            });
         }
         ("name", Input::Value(new), Some(name)) if new.trim() != name => {
            let new = new.trim();
            let renamed = self.desk.edit(&format!("Rename {word}"), |project| {
               project.rename_call_entry(kind, &name, new)?;
               project.follow_call_entry_in_scripts(kind, &name, new)
            });

            if renamed.is_some() {
               self.shown_mut(kind).name = Some(new.to_string());
            }
         }
         (part, Input::Value(_), Some(name)) => {
            if let Some(key) = part.strip_prefix("field.") {
               self.set(kind, &name, key, input);
            }
         }
         _ => {}
      }
   }

   fn set(&mut self, kind: CallKind, name: &str, key: &str, input: &Input) {
      let is_number = key == CAPACITY_KEY || OUT_OF_FIELDS.iter().any(|(own, _)| *own == key);
      let value: Json = match input.number().filter(|_| is_number) {
         Some(number) => number.into(),
         None if key == ARRIVES_KEY => input.flag().into(),
         None if key == LABEL_KEY => cut(input.text().unwrap_or_default(), MAX_LABEL_CHARS).into(),
         None => input.text().unwrap_or_default().into(),
      };
      let now = match kind {
         CallKind::Lists => field(&self.list, key),
         CallKind::Methods => field(&self.method, key),
      };

      if now == Some(&value) {
         return;
      }

      let word = kind.word();
      let label = format!("{}{} {key}", word[..1].to_uppercase(), &word[1..]);
      self.desk.edit(&label, |project| match kind {
         CallKind::Lists => project.set_contact_list(name, key, &value),
         CallKind::Methods => project.set_call_method(name, key, &value),
      });
   }

   fn change_input(&mut self, part: &str, input: &Input) {
      let places = ["moment", "role", "value"];

      if let (Some(at), Input::Value(text)) = (places.iter().position(|own| *own == part), input) {
         self.new_change[at].clone_from(text);
         return;
      }

      let Some(method) = self.methods.name.clone() else {
         return;
      };

      match (part, self.change) {
         ("add", _) => {
            let [moment, role, value] = self.new_change.clone();
            let added = self.desk.edit("Add call change", |project| {
               project.add_call_change(&method, &moment, &role, &value)
            });

            if added.is_some() {
               self.new_change[VALUE_COLUMN].clear();
            }
         }
         ("remove", Some(at)) => {
            self.desk.edit("Remove call change", |project| {
               project.remove_call_change(&method, at as i64)
            });
         }
         _ => {}
      }
   }

   fn table_input(&mut self, input: &Input) {
      match input {
         Input::Value(row) => self.change = row.parse().ok(),
         Input::EditCell(row, VALUE_COLUMN, text) => {
            let at = row.parse::<usize>().ok().filter(|at| *at < self.changes.len());

            if let (Some(at), Some(method)) = (at, self.methods.name.clone())
               && self.changes[at].value != *text
            {
               self.desk.edit("Call change value", |project| {
                  project.set_call_change(&method, at as i64, text)
               });
            }
         }
         _ => {}
      }
   }
}

impl Panel for CallsPanel {
   fn id(&self) -> &'static str {
      "calls"
   }

   fn title(&self) -> String {
      "Contacts".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let project = Rc::clone(&self.desk.project);

      for (kind, _) in KINDS {
         self.shown_mut(kind).follow(project.call_names(kind));
      }

      self.roles = project.egg_role_choices();
      self.scripts = project.game_script_names().scripts.clone();
      let species = project.names(Kind::Species);

      if !species.contains(&self.species) {
         self.species = species.into_iter().next().unwrap_or_default();
      }

      self.read_shown();
   }

   fn form(&self) -> Element {
      let left = column("left", vec![self.list_box(), self.event_box()]);
      let boxes = row("boxes", vec![left.growing(), self.method_box().growing()]);
      let parts = vec![
         Element::note("note", NOTE),
         Element::group(Shape::Scroll, "scroll", vec![boxes]).growing(),
         self.desk.errors(),
      ];
      column("calls", parts).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      for (kind, prefix) in KINDS {
         let part = id.strip_prefix(prefix).and_then(|part| part.strip_prefix('.'));

         if let Some(part) = part {
            self.entry_input(kind, part, &input);
            return;
         }
      }

      if let Some(part) = id.strip_prefix("change.") {
         self.change_input(part, &input);
         return;
      }

      if let (Some(event), Input::Value(script)) = (id.strip_prefix("event."), &input) {
         let script = chosen(script);

         if self.desk.project.call_script(event).as_deref() != script {
            self.desk.edit(&format!("Calls {event} script"), |project| {
               project.set_call_script(event, script)
            });
         }

         return;
      }

      match (id, &input) {
         ("changes", _) => self.table_input(&input),
         ("preview.species", Input::Value(species)) => {
            self.species.clone_from(species);
            self.show_preview();
         }
         ("preview.level", _) => {
            self.level = input.number().unwrap_or(self.level);
            self.show_preview();
         }
         _ => {}
      }
   }

   fn answer(&mut self, _id: &str, _answer: &Answer) {}

   fn choose(&mut self, what: &str) -> bool {
      for (kind, _) in KINDS {
         if self.shown(kind).names.iter().any(|name| name == what) {
            self.shown_mut(kind).name = Some(what.to_string());
            self.read_shown();
            return true;
         }
      }

      false
   }
}
