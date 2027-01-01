//! The panel of the AI's profiles: how the computer scores moves, switches out and uses items.

use std::rc::Rc;

use crate::battle::ai_profiles::{RuleList, RuleRow};
use crate::battle::effect_catalog::hook_catalog;
use crate::json::plain;
use crate::studio::battle::{BattleSession, Desk, Panel, choice_of, column, row};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::page::Answer;

const NOTE: &str = "An AI party names a profile (Content > Parties); a party naming none, a party of records and an \
                    unowned one use the default profile. The scoring rules run in order for every usable move and \
                    target (only a noise rule draws); the switching rules run once the best move is known, the first \
                    that says so switching out. A hook rule runs the effect hook ai_score of the move, the user's \
                    owners and the target's. The item-use rules run last: below_hp uses the item on the AI's own \
                    battler below a share of its HP, hook when the item's own ai_score beats the best move by its \
                    margin; the party carries the items (Content > Parties).";

/// The effect hook of a hook rule.
const HOOK: &str = "ai_score";

/// Follows the default profile and the numbers a rule does not state.
const DEFAULT_MARK: &str = " (default)";

/// Width the profiles start with, in pixels.
const PROFILES_WIDTH: i32 = 300;

const LIST: &str = "profiles";
const ADD: &str = "profile.add";
const COPY: &str = "profile.copy";
const REMOVE: &str = "profile.remove";
const RENAME: &str = "profile.rename";
const UP: &str = "profile.up";
const DOWN: &str = "profile.down";
const DEFAULT: &str = "profile.default";
const MIGRATE: &str = "profile.migrate";

/// Starts the name of a number's element, and of the button that puts it back.
const NUMBER: &str = "number:";
const RESET: &str = "default:";

/// What each list is called.
fn list_title(list: RuleList) -> &'static str {
   match list {
      RuleList::Scoring => "Scoring rules",
      RuleList::Switching => "Switching rules",
      RuleList::Items => "Item-use rules",
   }
}

/// One of the chosen profile's lists.
struct RuleBox {
   list: RuleList,
   chosen: Option<usize>,
   /// The rule that is added next.
   next: &'static str,
}

/// The panel.
pub struct AiPanel {
   desk: Desk,
   chosen: Option<String>,
   boxes: [RuleBox; 3],
}

impl RuleBox {
   fn new(list: RuleList) -> Self {
      Self {
         list,
         chosen: None,
         next: list.rule_names().first().copied().unwrap_or_default(),
      }
   }

   fn id(&self, part: &str) -> String {
      format!("{}.{part}", self.list.key())
   }

   fn rows(&self, desk: &Desk, profile: Option<&str>) -> Vec<RuleRow> {
      profile
         .and_then(|profile| desk.project.ai_rules(profile, self.list).ok())
         .unwrap_or_default()
   }

   fn numbers_text(rule: &RuleRow) -> String {
      let numbers = rule.numbers.iter().filter_map(|(key, value, is_stated)| {
         let mark = if *is_stated { "" } else { DEFAULT_MARK };
         Some(format!("{key} {}{mark}", plain(value.as_ref()?)))
      });
      let numbers = numbers.collect::<Vec<_>>().join(", ");

      match &rule.item {
         Some(item) if numbers.is_empty() => item.clone(),
         Some(item) => format!("{item}; {numbers}"),
         None => numbers,
      }
   }

   fn form(&self, desk: &Desk, profile: Option<&str>) -> Element {
      let rules = self.rows(desk, profile);
      let rows = rows_of(&rules);
      let chosen = self.chosen.filter(|at| *at < rules.len());
      let has_profile = profile.is_some();
      let button = |part: &str, label: &str, tip: &str| {
         Element::button(self.id(part), label, tip).when(has_profile && chosen.is_some())
      };
      let columns = ["#", "Rule", "Numbers"].map(|title| (title, CellForm::Text));
      let table = Element::table(
         self.id("table"),
         chosen.map(|at| at.to_string()).unwrap_or_default(),
         columns,
         rows,
      );
      let mut elements = vec![
         table.growing(),
         row(
            &self.id("buttons"),
            vec![
               choice_of(&self.id("next"), "", self.next, self.list.rule_names()).when(has_profile),
               Element::button(self.id("add"), "Add", "Add the rule after the selected one")
                  .when(has_profile),
               button("remove", "Remove", ""),
               button("up", "Up", "Runs earlier"),
               button("down", "Down", "Runs later"),
            ],
         ),
      ];

      if let Some(rule) = chosen.map(|at| &rules[at]) {
         elements.extend(self.numbers(desk, rule));
      }

      Element::section(self.id("box"), list_title(self.list), true, elements).growing()
   }

   /// The item and the numbers of the chosen rule.
   fn numbers(&self, desk: &Desk, rule: &RuleRow) -> Vec<Element> {
      let mut elements = Vec::new();

      if self.list == RuleList::Items {
         let item = rule.item.as_deref().unwrap_or_default();
         elements.push(choice_of(
            &self.id("item"),
            "item",
            item,
            desk.project.ai_item_choices(),
         ));
      }

      for argument in self.list.arguments(&rule.rule).unwrap_or_default() {
         let key = argument.key;
         let (lowest, highest) = argument.range;
         let given = rule.numbers.iter().find(|(own, ..)| *own == key);
         let value = given.and_then(|(_, value, _)| value.as_ref()?.as_integer());
         let tip = match argument.default {
            Some(default) => format!("{lowest} to {highest}; the engine's default {default}"),
            None => format!("{lowest} to {highest}; none stated: not used"),
         };
         let number = Element::number(
            self.id(&format!("{NUMBER}{key}")),
            key,
            value.or(argument.default).unwrap_or(lowest),
            lowest,
            highest,
         );
         let reset = Element::button(
            self.id(&format!("{RESET}{key}")),
            "default",
            "Back to the engine's default",
         );
         let is_stated = given.is_some_and(|(.., is_stated)| *is_stated);
         elements.push(row(
            &self.id(&format!("row:{key}")),
            vec![number.with_tip(tip).by_default(!is_stated), reset.when(is_stated)],
         ));
      }

      elements
   }

   /// Takes what the user did with one of its elements.
   fn input(&mut self, desk: &mut Desk, profile: &str, part: &str, input: &Input) {
      let list = self.list;
      let at = self.chosen.map(|at| at as i64);

      match (part, at) {
         ("table", _) => self.chosen = input.text().and_then(|at| at.parse().ok()),
         ("next", _) => {
            let mut names = list.rule_names().into_iter();
            self.next = names
               .rfind(|name| input.text() == Some(name))
               .unwrap_or(self.next);
         }
         ("add", _) => {
            let (rule, place) = (self.next, at.map(|at| at + 1));
            let added = desk.edit("Add AI rule", |project| {
               project.add_ai_rule(profile, list, rule, place, &[], None)
            });

            if added.is_some() {
               let last = self.rows(desk, Some(profile)).len().checked_sub(1);
               self.chosen = self.chosen.map(|at| at + 1).or(last);
            }
         }
         ("remove", Some(at)) => {
            desk.edit("Remove AI rule", |project| {
               project.remove_ai_rule(profile, list, at)
            });
         }
         ("up" | "down", Some(at)) => {
            let distance = if part == "up" { -1 } else { 1 };
            let moved = desk.edit("Move AI rule", |project| {
               project.move_ai_rule(profile, list, at, distance)
            });
            let next = usize::try_from(at + distance as i64).ok();

            if moved.is_some() && next.is_some_and(|next| next < self.rows(desk, Some(profile)).len()) {
               self.chosen = next;
            }
         }
         ("item", Some(at)) => {
            if let Some(item) = input.text().filter(|item| !item.is_empty()) {
               desk.edit("Set AI rule item", |project| {
                  project.set_ai_rule_item(profile, at, item)
               });
            }
         }
         (_, Some(at)) => {
            let change = match part.strip_prefix(NUMBER) {
               Some(key) => input.number().map(|number| (key, Some(number))),
               None => part.strip_prefix(RESET).map(|key| (key, None)),
            };

            if let Some((key, value)) = change {
               desk.edit("Set AI rule", |project| {
                  project.set_ai_rule_number(profile, list, at, key, value)
               });
            }
         }
         _ => {}
      }
   }

   /// Keeps the chosen rule inside the list.
   fn refresh(&mut self, desk: &Desk, profile: Option<&str>) {
      let last = self.rows(desk, profile).len().checked_sub(1);
      self.chosen = self.chosen.zip(last).map(|(at, last)| at.min(last));
   }
}

fn rows_of(rules: &[RuleRow]) -> Vec<Row> {
   let rows = rules.iter().enumerate().map(|(at, rule)| {
      let cells = [at.to_string(), rule.rule.clone(), RuleBox::numbers_text(rule)];
      Row::new(at.to_string(), cells)
   });
   rows.collect()
}

impl AiPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::new(session),
         chosen: None,
         boxes: RuleList::ALL.map(RuleBox::new),
      }
   }

   fn pick(&mut self, name: &str) {
      if self.chosen.as_deref() != Some(name) {
         self.chosen = Some(name.to_string());
         self.boxes.iter_mut().for_each(|own| own.chosen = None);
      }
   }

   fn profiles(&self) -> Element {
      let project = &self.desk.project;
      let default = project.default_ai_profile();
      let rows = project.ai_profile_names().into_iter().map(|name| {
         let mark = if default.as_ref() == Some(&name) {
            DEFAULT_MARK
         } else {
            ""
         };
         Row::new(&name, [format!("{name}{mark}")])
      });
      let list = Element::rows(LIST, self.chosen.as_deref().unwrap_or_default(), rows.collect());
      let has_chosen = self.chosen.is_some();
      let button = |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(has_chosen);
      let mut buttons = vec![
         Element::button(ADD, "Add...", "A new profile (the engine's implicit rules)"),
         button(COPY, "Copy...", "A copy of this profile"),
         button(REMOVE, "Remove", "Refused while a party names it"),
         button(RENAME, "Rename...", "Parties and bench scenarios follow"),
         button(UP, "Up", ""),
         button(DOWN, "Down", ""),
         button(DEFAULT, "Default", "The profile of parties naming none"),
      ];

      if !project.parties_with_ai_flags().is_empty() {
         let tip = "Turn the parties' former AI flags into profiles (tools/battle_ai.py)";
         buttons.push(Element::button(MIGRATE, "Migrate AI flags", tip));
      }

      column(
         "profile_list",
         vec![row(
            "profile_row",
            vec![list.growing(), column("profile_buttons", buttons)],
         )],
      )
      .wide(PROFILES_WIDTH)
   }

   fn users(&self) -> String {
      let Some(chosen) = &self.chosen else {
         return String::new();
      };
      let users = self.desk.project.ai_profile_users(chosen);
      let users = if users.is_empty() {
         "no party".to_string()
      } else {
         users.join(", ")
      };
      format!("{chosen} is used by: {users}")
   }

   /// Adds a profile behind the chosen one.
   fn add(&mut self, name: &str, like: Option<&str>) {
      let names = self.desk.project.ai_profile_names();
      let at = names.iter().position(|own| Some(own) == self.chosen.as_ref());
      let at = at.map(|at| at as i64 + 1);
      let added = self
         .desk
         .edit("Add AI profile", |project| project.add_ai_profile(name, like, at));

      if added.is_some() {
         self.pick(name.trim());
      }
   }
}

fn hook_text() -> String {
   let hooks = hook_catalog(None).unwrap_or_default();
   let Some(hook) = hooks.iter().find(|hook| hook.name == HOOK) else {
      return String::new();
   };
   let verdicts = if hook.results.is_empty() {
      "none".to_string()
   } else {
      let mut results = hook.results.to_vec();
      results.sort_unstable();
      results.join(", ")
   };
   format!(
      "Hook {HOOK}: {}. Verdicts: {verdicts}; pure: reads, modify and block only.",
      hook.binds
   )
}

impl Panel for AiPanel {
   fn id(&self) -> &'static str {
      "ai"
   }

   fn title(&self) -> String {
      "AI".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let names = self.desk.project.ai_profile_names();

      if !self.chosen.as_ref().is_some_and(|chosen| names.contains(chosen)) {
         self.chosen = names.into_iter().next();
      }

      for own in &mut self.boxes {
         own.refresh(&self.desk, self.chosen.as_deref());
      }
   }

   fn form(&self) -> Element {
      let chosen = self.chosen.as_deref();
      let mut rules: Vec<Element> = self
         .boxes
         .iter()
         .map(|own| own.form(&self.desk, chosen))
         .collect();
      rules.push(Element::text("users", self.users()));
      column(
         "ai",
         vec![
            Element::note("note", NOTE),
            Element::group(
               Kind::Split,
               "ai.split",
               vec![
                  self.profiles(),
                  Element::group(Kind::Scroll, "ai.rules", rules).growing(),
               ],
            )
            .growing(),
            Element::note("hook", hook_text()),
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      let chosen = self.chosen.clone();
      let desk = &mut self.desk;

      match (id, chosen) {
         (LIST, _) => {
            if let Some(name) = input.text().filter(|name| !name.is_empty()) {
               self.pick(name);
            }
         }
         (ADD | COPY, _) => desk.ask_name(id, "Add AI profile", "Name:", ""),
         (RENAME, Some(name)) => desk.ask_name(RENAME, "Rename AI profile", "New name:", &name),
         (REMOVE, Some(name)) => {
            if desk
               .edit("Remove AI profile", |project| project.remove_ai_profile(&name))
               .is_some()
            {
               self.chosen = None;
            }
         }
         (UP | DOWN, Some(name)) => {
            let distance = if id == UP { -1 } else { 1 };
            desk.edit("Move AI profile", |project| {
               project.move_ai_profile(&name, distance)
            });
         }
         (DEFAULT, Some(name)) => {
            desk.edit("Default AI profile", |project| {
               project.set_default_ai_profile(&name)
            });
         }
         (MIGRATE, _) => {
            desk.edit("Migrate AI flags", |project| project.migrate_ai_flags());
         }
         (_, Some(name)) => {
            let own = self.boxes.iter_mut().find_map(|own| {
               let part = id.strip_prefix(own.list.key())?.strip_prefix('.')?;
               Some((own, part))
            });

            if let Some((own, part)) = own {
               own.input(&mut self.desk, &name, part, &input);
            }
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      // An empty name is refused in words of its own.
      let (Some(name), chosen) = (answer.value("name"), self.chosen.clone()) else {
         return;
      };

      match (id, chosen) {
         (ADD, _) => self.add(name, None),
         (COPY, like) => self.add(name, like.as_deref()),
         (RENAME, Some(old)) if !name.trim().is_empty() && name.trim() != old => {
            let renamed = self.desk.edit("Rename AI profile", |project| {
               project.rename_ai_profile(&old, name)
            });

            if renamed.is_some() {
               self.chosen = Some(name.trim().to_string());
            }
         }
         _ => {}
      }
   }

   fn choose(&mut self, what: &str) -> bool {
      let is_there = self.desk.project.ai_profile_names().iter().any(|own| own == what);

      if is_there {
         self.pick(what);
      }

      is_there
   }
}
