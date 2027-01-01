//! The panel of the combination methods: what creatures and items become together.

mod inherited;
mod preview;
mod rules;
mod slots;

use std::rc::Rc;

use indexmap::IndexMap;

use self::preview::PreviewInput;
use super::named_list::{NamedList, RecordActions};
use crate::battle::BattleProject;
use crate::battle::structure::combination::{
   AFTERWARDS_KEY, CombineMethod, DELIVERY_KEY, EGGS_KEY, LABEL_KEY, LEVEL_KEY, MESSAGES_KEY, VALUE_KEY,
   VALUE_KEYS, most_inputs, takes_from_boxes,
};
use crate::compilers::battle::combine::{
   AFTERWARDS, DEFAULT_COUNT, DELIVERIES, FROM_BOXES_KEY, HELD_ITEMS, HELD_KEY, KINDS, MAX_LABEL_CHARS,
   MESSAGE_MOMENTS, MIN_INPUTS, RESULT_CHOOSER_KEY,
};
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::studio::battle::{
   BattleSession, Desk, Manifest, NONE_TEXT, Panel, choice_of, chosen, column, cut, row,
};
use crate::studio::form::{Element, Input, Kind};
use crate::studio::page::Answer;

const NOTE: &str = "A combination method makes one creature out of others, items from the bag, or both: a script runs \
                    it (`combine open NAME`), the player picks the inputs, each slot's requirement must hold, then \
                    the first result rule that matches names the result (none: refused; or one is picked among all \
                    that match). Its level, its moves and what the inputs leave it (the `on combine` logic: inherit \
                    ...) follow; consumed inputs go once it is placed.";

/// The label of most changes of a method.
const SET_LABEL: &str = "Set combination method";

/// The pages and the one that shows first.
const TABS: &str = "tabs";
const METHOD_TAB: &str = "method";

/// What the ids of the messages start with.
const MESSAGE_PREFIX: &str = "message.";

/// The key of a method's kind, and the id of its choice.
const KIND: &str = "kind";

const COUNT_LEAST: &str = "count.least";
const COUNT_MOST: &str = "count.most";

/// The choices of a method: their keys, labels and options.
const CHOICES: [(&str, &str, &[&str]); 4] = [
   (KIND, "Kind", &KINDS),
   (DELIVERY_KEY, "Delivery", &DELIVERIES),
   (AFTERWARDS_KEY, "Inputs afterwards", &AFTERWARDS),
   (HELD_KEY, "Their held items", &HELD_ITEMS),
];

/// The expressions of a method: their keys, labels and what an empty one means.
const EXPRESSIONS: [(&str, &str, &str); 3] = [
   (LEVEL_KEY, "Level", "e.g. level_avg, first.level + 1"),
   (
      VALUE_KEYS[0],
      "Odds (of 100)",
      "(none: always) e.g. 50 if same_species",
   ),
   (VALUE_KEYS[1], "Fee", "(none: free) e.g. result.level * 10"),
];

/// The panel.
pub struct CombinationPanel {
   desk: Desk,
   list: NamedList,
   /// The chosen method and what the list tells of it.
   method: Option<(Json, CombineMethod)>,
   /// Who names it.
   users: Vec<String>,
   messages: Vec<String>,
   /// The roles a list can inherit, with their elements.
   list_roles: IndexMap<String, i64>,
   /// The page in front, and the one inside Moves.
   tab: String,
   inherited_tab: String,
   table: Option<String>,
   /// The rows of the chosen slot, source and rule.
   slot: String,
   source: String,
   rule: usize,
   /// The role of the chosen list.
   list_role: Option<String>,
   preview: PreviewInput,
   /// The edits and the method all this was read after.
   read: Option<(Vec<u64>, Option<String>)>,
}

/// A page behind a tab.
fn tab(id: &str, title: &str, children: Vec<Element>) -> Element {
   Element {
      label: title.to_string(),
      ..Element::group(Kind::Scroll, id, children)
   }
}

/// What a value of a method, a slot or a rule says; nothing for one that is not there.
fn text_of(holder: &Json, key: &str) -> String {
   holder.get(key).map(plain).unwrap_or_default()
}

/// Nothing for an empty text.
fn given(text: &str) -> Option<Json> {
   Some(text).filter(|text| !text.is_empty()).map(Json::from)
}

/// The buttons under a list: remove, up and down.
fn list_buttons(prefix: &str, tip: &str, count: usize, is_chosen: bool) -> [Element; 3] {
   let button = |part: &str, label: &str, tip: &str| {
      Element::button(format!("{prefix}.{part}"), label, tip).when(is_chosen && count > 0)
   };
   [
      button("remove", "Remove", tip),
      button("up", "Up", ""),
      button("down", "Down", ""),
   ]
}

fn rename(project: &BattleProject, old: &str, new: &str) -> Outcome<()> {
   project.rename_combine_method(old, new)?;
   Ok(())
}

impl CombinationPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let actions = RecordActions {
         word: "combination method",
         ask: "Name (lower case):",
         add: |project, name, place| project.add_combine_method(name, DEFAULT_COUNT, place),
         remove: BattleProject::remove_combine_method,
         rename,
         step: BattleProject::move_combine_method,
      };
      let tips = [
         "Add an immediate method after the selected one",
         "Remove it (refused while effect logic or a script names it)",
         "Rename it; the effect logic and the game's scripts follow",
         "",
         "",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         list: NamedList::new(actions, tips),
         method: None,
         users: Vec::new(),
         messages: Vec::new(),
         list_roles: IndexMap::new(),
         tab: METHOD_TAB.to_string(),
         inherited_tab: inherited::MOVES_PAGE.to_string(),
         table: None,
         slot: String::new(),
         source: String::new(),
         rule: 0,
         list_role: None,
         preview: PreviewInput::default(),
         read: None,
      }
   }

   /// Changes the chosen method as one step. Tells whether it went through.
   fn change<T>(&mut self, label: &str, change: impl FnOnce(&BattleProject, &str) -> Outcome<T>) -> bool {
      let Some(name) = self.list.chosen().map(str::to_string) else {
         return false;
      };
      self.desk.edit(label, |project| change(project, &name)).is_some()
   }

   fn read_method(&mut self) {
      let project = &self.desk.project;
      let name = self.list.chosen();
      let method = name.and_then(|name| project.combine_method(name).ok());
      let users = |name: &str| {
         // Logic that is being typed may not parse: its users come back when it does.
         let mut users = project.combine_method_users(name).unwrap_or_default();
         users.extend(project.scripts_with_combine_method(name).unwrap_or_default());
         users
      };
      self.users = name.map(users).unwrap_or_default();
      self.messages = project.message_keys();
      self.list_roles = project.combine_list_roles();
      self.method = method.map(|method| {
         let shown = project.combine_method_row(&method);
         (method, shown)
      });
      self.follow_table();
      self.follow_rule();
      self.follow_list();
      self.read_preview_choices();
      self.run_preview();
   }

   fn method_tab(&self, method: &Json, shown: &CombineMethod) -> Element {
      let mut elements = vec![
         Element::line(LABEL_KEY, "Label", &shown.label)
            .with_tip(format!("What menus show: at most {MAX_LABEL_CHARS} characters")),
      ];
      elements.extend(CHOICES.map(|(key, label, options)| {
         let value = match key {
            KIND => &shown.kind,
            DELIVERY_KEY => &shown.delivery,
            AFTERWARDS_KEY => &shown.afterwards,
            _ => &shown.held_items,
         };
         choice_of(key, label, value, options.iter().copied())
      }));
      let takes_eggs = method.get(EGGS_KEY).is_some_and(Json::is_true);
      elements.extend([
         Element::check(EGGS_KEY, "Eggs may be inputs", takes_eggs),
         Element::check(
            FROM_BOXES_KEY,
            "Inputs may come out of the storage boxes",
            takes_from_boxes(method),
         ),
         row(
            "count",
            vec![
               Element::number(COUNT_LEAST, "Inputs", shown.least, MIN_INPUTS, most_inputs()),
               Element::number(COUNT_MOST, "to", shown.most, MIN_INPUTS, most_inputs()),
            ],
         ),
      ]);
      elements.extend(EXPRESSIONS.map(|(key, label, empty)| {
         let value = if key == LEVEL_KEY {
            text_of(method, key)
         } else {
            let given = method.get(key);
            given.map(|given| text_of(given, VALUE_KEY)).unwrap_or_default()
         };
         Element::line(key, label, value).with_hint(empty)
      }));
      tab(METHOD_TAB, "Method", elements)
   }

   fn messages_tab(&self, method: &Json) -> Element {
      let given = method.get(MESSAGES_KEY);
      let choice = |moment: &str| {
         let key = given.and_then(|given| given.text(moment)).unwrap_or(NONE_TEXT);
         let options = std::iter::once(NONE_TEXT.to_string()).chain(self.messages.iter().cloned());
         choice_of(&format!("{MESSAGE_PREFIX}{moment}"), moment, key, options)
      };
      tab(
         "messages",
         "Messages",
         MESSAGE_MOMENTS.into_iter().map(choice).collect(),
      )
   }

   fn tabs(&self) -> Element {
      let Some((method, shown)) = &self.method else {
         return Element::text("none", "(no method)").growing();
      };
      let pages = vec![
         self.method_tab(method, shown),
         self.slots_tab(method),
         self.tables_tab(method),
         self.rules_tab(method),
         self.inherited_tab(method),
         self.messages_tab(method),
      ];
      Element::group(Kind::Tabs, TABS, pages)
         .with_value(&self.tab)
         .growing()
   }

   /// Takes a change of the method's own page. Tells whether it was one.
   fn method_input(&mut self, id: &str, input: &Input) -> bool {
      let text = input.text().unwrap_or_default().trim().to_string();
      let is_on = input.flag();

      match id {
         LABEL_KEY => {
            let label = cut(&text, MAX_LABEL_CHARS);
            self.change(SET_LABEL, |project, name| project.set_combine_label(name, &label))
         }
         EGGS_KEY | FROM_BOXES_KEY => self.change(SET_LABEL, |project, name| {
            project.set_combine_switch(name, id, is_on)
         }),
         LEVEL_KEY => self.change(SET_LABEL, |project, name| project.set_combine_level(name, &text)),
         COUNT_LEAST | COUNT_MOST => self.set_count(id, input),
         _ if id == RESULT_CHOOSER_KEY || CHOICES.iter().any(|(key, ..)| *key == id) => self
            .change(SET_LABEL, |project, name| {
               project.set_combine_choice(name, id, &text)
            }),
         _ if VALUE_KEYS.contains(&id) => self.change(SET_LABEL, |project, name| {
            project.set_combine_value(name, id, &text)
         }),
         _ => {
            let Some(moment) = id.strip_prefix(MESSAGE_PREFIX) else {
               return false;
            };
            self.change("Combination message", |project, name| {
               project.set_combine_message(name, moment, chosen(&text))
            })
         }
      };
      true
   }

   fn set_count(&mut self, id: &str, input: &Input) -> bool {
      let (Some(number), Some((_, shown))) = (input.number(), &self.method) else {
         return false;
      };
      let (least, most) = if id == COUNT_LEAST {
         (number, shown.most)
      } else {
         (shown.least, number)
      };
      self.change("Combination inputs", |project, name| {
         project.set_combine_count(name, least, most.max(least))
      })
   }
}

impl Panel for CombinationPanel {
   fn id(&self) -> &'static str {
      "combination"
   }

   fn title(&self) -> String {
      "Combination".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.list.refresh(self.desk.project.combine_method_names());
      let name = self.list.chosen().map(str::to_string);
      let now = (self.desk.revisions(), name);

      if self.read.as_ref() == Some(&now) {
         return;
      }

      if self.read.as_ref().is_some_and(|(_, name)| *name != now.1) {
         self.table = None;
      }

      self.read = Some(now);
      self.read_method();
   }

   fn form(&self) -> Element {
      let mut parts = vec![self.tabs()];

      if self.method.is_some() {
         let users = if self.users.is_empty() {
            "no effect logic or script".to_string()
         } else {
            self.users.join(", ")
         };
         parts.push(Element::note("users", format!("Named by: {users}")));
      }

      parts.push(self.preview_box());
      let [body, buttons] = self.list.form(parts);
      column(
         "combination",
         vec![Element::note("note", NOTE), body, buttons, self.desk.errors()],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      // What is written again as it is, and what cannot be used now, changes nothing.
      let changes = |element: &Element| element.enabled && Some(element.value.as_str()) != input.text();

      if !self.form().find(id).is_some_and(changes) {
         return;
      }

      match (id, &input) {
         (TABS, Input::Value(tab)) => self.tab.clone_from(tab),
         (inherited::TABS, Input::Value(tab)) => self.inherited_tab.clone_from(tab),
         _ => {
            let _ = self.list.input(&mut self.desk, id, &input)
               || self.method_input(id, &input)
               || self.slots_input(id, &input)
               || self.tables_input(id, &input)
               || self.rules_input(id, &input)
               || self.inherited_input(id, &input)
               || self.preview_input(id, &input);
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if !(self.slots_answer(id, answer) || self.rules_answer(id, answer) || self.list_answer(id, answer)) {
         self.list.answer(&mut self.desk, id, answer);
      }
   }

   fn choose(&mut self, what: &str) -> bool {
      self.list.choose(what)
   }
}
