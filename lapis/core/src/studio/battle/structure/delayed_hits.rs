//! The panel of the delayed hits.

use std::rc::Rc;

use super::named_list::{NamedList, RecordActions, used_by};
use crate::battle::BattleProject;
use crate::battle::structure::delayed_hits::{DelayedHit, MAX_ACCURACY};
use crate::compilers::battle::delayed::{AT_USE, HIT_FLAGS};
use crate::error::Outcome;
use crate::studio::battle::parts::{name_checks, names_after};
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, choice_of, column, row};
use crate::studio::form::{Element, Input};
use crate::studio::page::Answer;

const NOTE: &str = "A move's `delay_hit WHO TURNS NAME;` keeps a snapshot of its user at the target's position; when it \
                    lands (the end-of-turn phase delayed), the move's land phase `damage;` works the hit out through \
                    the damage pipeline. The record says what the landing takes from the time of use, whether the hit \
                    has a type and may be critical, and its accuracy check when it lands.";

const AT_USE_BOXES: &str = "at_use";
const ACCURACY: &str = "accuracy";
const MISS: &str = "miss";

/// The panel.
pub struct DelayedHitsPanel {
   desk: Desk,
   list: NamedList,
   hits: Vec<DelayedHit>,
}

impl DelayedHitsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let actions = RecordActions {
         word: "delayed hit",
         ask: "Name:",
         add: BattleProject::add_delayed_hit,
         remove: BattleProject::remove_delayed_hit,
         rename: |project, old, new| project.rename_delayed_hit(old, new).map(drop),
         step: BattleProject::move_delayed_hit,
      };
      let tips = [
         "Add a delayed hit after the selected one",
         "Remove it (refused while logic names it)",
         "Rename it; effect logic follows",
         "",
         "",
      ];
      Self {
         desk: Desk::of(session, Manifest::Structure),
         list: NamedList::new(actions, tips),
         hits: Vec::new(),
      }
   }

   fn chosen(&self) -> Option<&DelayedHit> {
      let name = self.list.chosen()?;
      self.hits.iter().find(|hit| hit.name == name)
   }

   fn fields(&self, hit: &DelayedHit) -> Vec<Element> {
      let flags = HIT_FLAGS.iter().zip(hit.flags);
      let flags = flags.map(|(flag, is_on)| Element::check(format!("flag.{flag}"), *flag, is_on));
      let messages = self.desk.project.message_keys();
      vec![
         Element::heading("at_use.title", "Taken on use"),
         name_checks(AT_USE_BOXES, &AT_USE.map(str::to_string), &hit.at_use),
         Element::heading("flags.title", "Flags"),
         row("flags", flags.collect()),
         Element::number(ACCURACY, "Accuracy when it lands", hit.accuracy, 0, MAX_ACCURACY)
            .lowest_as("no check"),
         choice_of(MISS, "A miss says", &hit.miss_message, messages),
         used_by(&hit.name, &hit.users),
      ]
   }

   fn set(&mut self, change: impl FnOnce(&BattleProject) -> Outcome<()>) {
      self.desk.edit("Set delayed hit", |project| change(project));
   }
}

impl Panel for DelayedHitsPanel {
   fn id(&self) -> &'static str {
      "delayed_hits"
   }

   fn title(&self) -> String {
      "Delayed hits".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.list.refresh(self.desk.project.delayed_hit_names());
      self.hits = self.desk.project.delayed_hits().unwrap_or_default();
   }

   fn form(&self) -> Element {
      let fields = self.chosen().map(|hit| self.fields(hit)).unwrap_or_default();
      let [body, buttons] = self.list.form(fields);
      let parts = vec![Element::note("note", NOTE), body, buttons, self.desk.errors()];
      column("delayed_hits", parts).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.list.input(&mut self.desk, id, &input) {
         return;
      }

      let Some(hit) = self.chosen().cloned() else {
         return;
      };
      let name = hit.name.as_str();

      match id {
         AT_USE_BOXES => {
            if let Some(parts) = names_after(&AT_USE.map(str::to_string), &hit.at_use, &input) {
               self.set(|project| project.set_delayed_at_use(name, &parts));
            }
         }
         ACCURACY => {
            if let Some(accuracy) = input.number().filter(|number| *number != hit.accuracy) {
               self.set(|project| project.set_delayed_accuracy(name, accuracy));
            }
         }
         MISS => {
            if let Some(message) = input.text().filter(|message| *message != hit.miss_message) {
               self.set(|project| project.set_delayed_miss(name, message));
            }
         }
         _ => {
            if let Some(flag) = id.strip_prefix("flag.") {
               self.set(|project| project.set_delayed_flag(name, flag, input.flag()));
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.list.answer(&mut self.desk, id, answer);
   }

   fn choose(&mut self, what: &str) -> bool {
      self.list.choose(what)
   }
}
