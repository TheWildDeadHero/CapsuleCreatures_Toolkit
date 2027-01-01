//! The Interactions tab: which script runs when the player faces a cell of a behavior and nothing else answers.

use std::rc::Rc;

use super::desk::{Desk, Panel, buttons, choice_of};
use crate::compilers::event_compiler::DIRECTIONS;
use crate::compilers::world::rules::{is_truthy, plain_text};
use crate::json::Json;
use crate::python_text::stripped;
use crate::studio::GameRef;
use crate::studio::form::{Element, Input, Kind, Row};
use crate::worlds::World;
use crate::worlds::{interactions, script_names};

/// A condition that is left out.
const ANY: &str = "(any)";

/// No flag.
const NO_FLAG: &str = "(none)";

/// Width the form starts with, in pixels.
const FORM_WIDTH: i32 = 380;

const NOTE: &str = "Facing a cell when no object or sign answers: the first rule that holds runs its script. Rules \
                    are tried top to bottom.";

const COLUMNS: [&str; 8] = [
   "#",
   "Behavior",
   "Facing",
   "Mode",
   "Flag",
   "Same level",
   "After actions",
   "Script",
];

/// The rule in the form.
#[derive(Clone, Debug, Default)]
struct RuleForm {
   behavior: String,
   script: String,
   facing: String,
   vehicle: String,
   flag: String,
   same_level: bool,
   after_actions: bool,
}

impl RuleForm {
   fn of(rule: &Json) -> Self {
      let text = |key: &str| rule.given(key).map(plain_text).unwrap_or_default();
      Self {
         behavior: text("behavior"),
         script: text("script"),
         facing: text("facing"),
         vehicle: text("vehicle"),
         flag: text("flag"),
         same_level: is_truthy(rule.get("same_level")),
         after_actions: is_truthy(rule.get("after_actions")),
      }
   }

   /// The fields as a rule takes them.
   fn fields(&self) -> [(&'static str, Json); 7] {
      let asked = |text: &str| match stripped(text) {
         "" | ANY | NO_FLAG => Json::Null,
         text => text.into(),
      };
      [
         ("behavior", self.behavior.as_str().into()),
         ("script", stripped(&self.script).into()),
         ("facing", asked(&self.facing)),
         ("vehicle", asked(&self.vehicle)),
         ("flag", asked(&self.flag)),
         ("same_level", self.same_level.into()),
         ("after_actions", self.after_actions.into()),
      ]
   }
}

/// The Interactions tab.
pub struct InteractionsPanel {
   desk: Desk,
   /// The place of the rule chosen.
   chosen: Option<usize>,
   rule: RuleForm,
   /// What the game's scripts name.
   scripts: Vec<String>,
   /// Whether the script field has got its first value.
   has_started: bool,
   flags: Vec<String>,
   problems: Vec<String>,
   /// The world's revision the form was read at.
   seen: u64,
}

impl InteractionsPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      let behaviors = interactions::behavior_names(&world.file().data());
      Self {
         desk: Desk::new(game, world),
         chosen: None,
         rule: RuleForm {
            behavior: behaviors.into_iter().next().unwrap_or_default(),
            ..RuleForm::default()
         },
         scripts: Vec::new(),
         has_started: false,
         flags: Vec::new(),
         problems: Vec::new(),
         seen: 0,
      }
   }

   fn choose(&mut self, place: Option<usize>) {
      let world = self.desk.world.file().data();
      let rule = place.and_then(|place| interactions::rules(&world).get(place));
      self.rule = rule.map(RuleForm::of).unwrap_or(std::mem::take(&mut self.rule));
      self.chosen = place.filter(|_| rule.is_some());
   }

   /// The rule chosen, or a line that says there is none.
   fn chosen_for(&mut self, action: &str) -> Option<i64> {
      let chosen = self.chosen.and_then(|place| i64::try_from(place).ok());

      if chosen.is_none() {
         self.desk.explain(action, "interaction rule");
      }

      chosen
   }

   fn add(&mut self) {
      let fields = self.rule.fields();
      let place = self.chosen.and_then(|place| i64::try_from(place + 1).ok());
      let added = self.desk.edit("Add interaction", |world| {
         interactions::add(world, &fields, place)
      });

      if added.is_some() {
         self.choose(added);
      }
   }

   fn shift(&mut self, by: isize) {
      let Some(place) = self.chosen_for("Move interaction") else {
         return;
      };
      let moved = self
         .desk
         .edit("Move interaction", |world| interactions::shift(world, place, by));

      if moved.is_some() {
         self.choose(moved);
      }
   }

   fn table(&self) -> Element {
      let world = self.desk.world.file().data();
      let row = |(place, rule): (usize, &Json)| {
         let rule = RuleForm::of(rule);
         let or = |text: String, none: &str| if text.is_empty() { none.to_string() } else { text };
         let yes = |is_on: bool| if is_on { "yes".to_string() } else { String::new() };
         Row::new(
            place.to_string(),
            [
               place.to_string(),
               rule.behavior,
               or(rule.facing, ANY),
               or(rule.vehicle, ANY),
               or(rule.flag, NO_FLAG),
               yes(rule.same_level),
               yes(rule.after_actions),
               rule.script,
            ],
         )
      };
      let rows = interactions::rules(&world).iter().enumerate().map(row).collect();
      let chosen = self.chosen.map(|place| place.to_string()).unwrap_or_default();
      let columns = COLUMNS.map(|title| (title, Default::default()));
      Element::group(
         Kind::Column,
         "rules_pane",
         vec![
            Element::text("note", NOTE),
            Element::table("rules", chosen, columns, rows).growing(),
            buttons(
               "order",
               [
                  ("up", "Up", "Try the chosen rule earlier"),
                  ("down", "Down", "Try the chosen rule later"),
                  ("remove", "Remove", ""),
               ],
            ),
         ],
      )
      .growing()
   }

   fn rule_form(&self) -> Element {
      let world = self.desk.world.file().data();
      let rule = &self.rule;
      let or_any = |text: &str| if text.is_empty() { ANY } else { text }.to_string();
      let with_any = |names: Vec<String>| [ANY.to_string()].into_iter().chain(names);
      let flags = [NO_FLAG.to_string()]
         .into_iter()
         .chain(self.flags.iter().cloned());
      let flag = if rule.flag.is_empty() { NO_FLAG } else { &rule.flag };
      let mut parts = vec![
         choice_of(
            "behavior",
            "Behavior",
            &rule.behavior,
            interactions::behavior_names(&world),
         )
         .with_tip("The behavior of the cell the player faces (the World page's Behaviors)"),
         Element::line("script", "Script", &rule.script)
            .suggesting(self.scripts.iter().cloned())
            .with_tip("A script of the world's scripts manifest"),
         choice_of(
            "facing",
            "Facing",
            &or_any(&rule.facing),
            with_any(DIRECTIONS.map(str::to_string).to_vec()),
         ),
         choice_of(
            "vehicle",
            "Movement mode",
            &or_any(&rule.vehicle),
            with_any(interactions::mode_names(&world)),
         ),
         Element::line("flag", "Flag set", flag)
            .suggesting(flags)
            .with_tip("A flag of the world's scripts manifest that must be set, or none"),
         Element::check(
            "same_level",
            "the faced cell is on the player's level",
            rule.same_level,
         ),
         Element::check(
            "after_actions",
            "only after the field actions had nothing to do",
            rule.after_actions,
         ),
         buttons(
            "apply_buttons",
            [
               ("add", "Add", "Add the form's rule after the chosen one (or last)"),
               ("apply", "Apply", "Change the chosen rule to the form's"),
            ],
         ),
      ];

      parts.push(if self.problems.is_empty() {
         let count = interactions::rules(&world).len();
         Element::note(
            "problems",
            format!("{count} rule(s); the map compiler takes them."),
         )
      } else if self.problems.iter().any(|problem| problem.starts_with("error")) {
         Element::problem("problems", self.problems.join("\n"))
      } else {
         Element::note("problems", self.problems.join("\n"))
      });
      Element::group(Kind::Scroll, "rule_form", parts).wide(FORM_WIDTH)
   }
}

impl Panel for InteractionsPanel {
   fn id(&self) -> &'static str {
      "interactions"
   }

   fn title(&self) -> &'static str {
      "Interactions"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let now = self.desk.world.file().edits();

      if now != self.seen {
         self.seen = now;
         self.choose(self.chosen);
      }

      let names = script_names::of(&self.desk.world).unwrap_or_default();
      self.scripts = names
         .scripts
         .as_ref()
         .map(script_names::in_order)
         .unwrap_or_default();

      // The field starts with the first script there is; after that it may be emptied.
      if !self.has_started {
         if self.rule.script.is_empty() {
            self.rule.script = self.scripts.first().cloned().unwrap_or_default();
         }

         self.has_started = !self.scripts.is_empty();
      }

      self.flags = script_names::in_order(&names.flags);
      self.problems = interactions::problems(&self.desk.world);
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "interactions_page",
         vec![self.table(), self.rule_form()],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = || input.text().unwrap_or_default().to_string();

      match id {
         "rules" => self.choose(input.text().and_then(|key| key.parse().ok())),
         "behavior" => self.rule.behavior = text(),
         "script" => self.rule.script = text(),
         "facing" => self.rule.facing = text(),
         "vehicle" => self.rule.vehicle = text(),
         "flag" => self.rule.flag = text(),
         "same_level" => self.rule.same_level = input.flag(),
         "after_actions" => self.rule.after_actions = input.flag(),
         "add" => self.add(),
         "apply" => {
            if let Some(place) = self.chosen_for("Apply interaction") {
               let fields = self.rule.fields();
               self
                  .desk
                  .edit("Interaction", |world| interactions::set(world, place, &fields));
            }
         }
         "remove" => {
            if let Some(place) = self.chosen_for("Remove interaction") {
               self
                  .desk
                  .edit("Remove interaction", |world| interactions::remove(world, place));
            }
         }
         "up" => self.shift(-1),
         "down" => self.shift(1),
         _ => {}
      }
   }
}
