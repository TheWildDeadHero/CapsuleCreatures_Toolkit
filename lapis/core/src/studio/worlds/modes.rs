//! The Movement modes tab: the world's vehicle classes, how fast each moves and what it may enter.

use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, Panel, buttons, choice_of, name_checks, names_after, verdict};
use crate::compilers::world::rules::{MAX_FIRST_ANIMATION, MAX_TURN_FRAMES, VEHICLE_SPEEDS, plain_text};
use crate::json::{Json, repr_text};
use crate::python_text::stripped;
use crate::studio::GameRef;
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask};
use crate::worlds::World;
use crate::worlds::field::modes::{self, ModeRow};
use crate::worlds::field::{self};

/// The question for a new mode's name.
const ADD: &str = "add";

/// The question for a mode's other name.
const RENAME: &str = "rename";

/// The question that tells which scripts name the mode.
const SCRIPTS: &str = "scripts";

/// What waits for an answer about the game's scripts.
#[derive(Clone, Debug)]
enum Change {
   Rename(String),
   Remove,
}

/// The Movement modes tab.
pub struct ModesPanel {
   desk: Desk,
   selected: Option<String>,
   waiting: Option<Change>,
}

fn name_of(row: &ModeRow) -> String {
   row.name.as_ref().map_or("None".to_string(), plain_text)
}

/// A number that may be missing or wrong; then 0 shows.
fn number_of(value: &Json) -> i64 {
   match value {
      Json::Integer(number) => *number,
      _ => 0,
   }
}

impl ModesPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      let mut panel = Self {
         desk: Desk::new(game, world),
         selected: None,
         waiting: None,
      };
      panel.refresh();
      panel
   }

   fn rows(&self) -> Vec<ModeRow> {
      modes::rows(&self.desk.world.file().data())
   }

   /// The mode chosen, with its number.
   fn chosen(&self) -> Option<(usize, ModeRow)> {
      let selected = self.selected.as_ref()?;
      self
         .rows()
         .into_iter()
         .enumerate()
         .find(|(_, row)| name_of(row) == *selected)
   }

   fn behaviors(&self) -> Vec<String> {
      let world = self.desk.world.file().data();
      let behaviors = world.entries("behaviors").iter();
      behaviors
         .filter(|behavior| behavior.as_object().is_some())
         .map(|behavior| behavior.get("name").map_or("None".to_string(), plain_text))
         .collect()
   }

   fn set(&mut self, field: &str, value: Option<Json>) {
      if let Some(name) = self.selected.clone() {
         self
            .desk
            .edit("Mode", |world| modes::set(world, &name, field, value));
      }
   }

   /// Makes a change that the game's scripts would notice, once the user agreed to it.
   fn change(&mut self, change: Change) {
      let Some(name) = self.selected.clone() else {
         return;
      };
      let users = modes::users(&self.desk.world, &name);

      if users.is_empty() {
         self.carry_out(change);
         return;
      }

      let text = format!(
         "The game's scripts name {}:\n{}\n\nThey are not rewritten. Go ahead?",
         repr_text(&name),
         users.join("\n")
      );
      self.waiting = Some(change);
      self.desk.ask(Ask::form(
         SCRIPTS,
         "Movement mode",
         "Yes",
         vec![Element::text("text", text)],
      ));
   }

   fn carry_out(&mut self, change: Change) {
      let Some(name) = self.selected.clone() else {
         return;
      };

      match change {
         Change::Rename(new) => {
            let renamed = self
               .desk
               .edit("Rename mode", |world| modes::rename(world, &name, &new));

            if renamed.is_some() {
               self.selected = Some(stripped(&new).to_string());
            }
         }
         Change::Remove => {
            self.desk.edit("Remove mode", |world| modes::remove(world, &name));
         }
      }
   }

   fn shift(&mut self, by: isize) {
      match self.selected.clone() {
         Some(name) => {
            self
               .desk
               .edit("Move mode", |world| modes::shift(world, &name, by));
         }
         None => self.desk.explain("Move movement mode", "movement mode"),
      }
   }

   fn list(&self) -> Element {
      let row = |(index, mode): (usize, &ModeRow)| {
         let name = name_of(mode);
         Row::new(&name, [format!("{index} {name}")])
      };
      let rows = self.rows().iter().enumerate().map(row).collect();
      Element::group(
         Kind::Column,
         "modes_pane",
         vec![
            Element::text("note", "Class 0 is on foot; scripts switch with `vehicle NAME;`."),
            Element::rows("modes", self.selected.as_deref().unwrap_or_default(), rows).growing(),
            buttons(
               "mode_buttons",
               [
                  ("add", "Add...", ""),
                  ("rename", "Rename...", ""),
                  ("remove", "Remove", ""),
               ],
            ),
            buttons(
               "order_buttons",
               [
                  ("up", "Up", "Lower class number (class 0 stays on foot)"),
                  ("down", "Down", "Higher class number"),
               ],
            ),
         ],
      )
      .wide(LIST_WIDTH)
   }

   fn mode_form(&self, index: usize, mode: &ModeRow) -> Vec<Element> {
      let speeds = || VEHICLE_SPEEDS.map(|speed| speed.to_string());
      let speed = |id, label, value| choice_of(id, label, &plain_text(value), speeds());
      let passable = mode.passable.clone().unwrap_or_default();
      let enters = if mode.enters.is_empty() {
         "nothing".to_string()
      } else {
         mode.enters.join(", ")
      };
      vec![
         speed("walk", "Walk speed (pixels per frame)", &mode.walk),
         speed("run", "Run speed (pixels per frame)", &mode.run),
         Element::check("can_run", "may run", mode.can_run),
         Element::check(
            "dismount",
            "steps back onto land on foot (dismount)",
            mode.dismounts,
         )
         .when(index != 0),
         Element::number(
            "turn_frames",
            "Turn in place (frames)",
            number_of(&mode.turn_frames),
            0,
            MAX_TURN_FRAMES,
         )
         .lowest_as("default")
         .with_tip("Frames a turn in place takes in this mode (default: the field's own)"),
         Element::check("bumps", "bumps into what blocks it (walks in place)", mode.bumps),
         Element::check(
            "keeps_moving",
            "keeps moving into another held direction (no turn first)",
            mode.keeps_moving,
         ),
         Element::number(
            "first_animation",
            "First animation",
            number_of(&mode.first_animation),
            0,
            MAX_FIRST_ANIMATION,
         ),
         Element::check(
            "every",
            "Passable: every behavior that lets it in",
            mode.passable.is_none(),
         ),
         name_checks("passable", &self.behaviors(), &passable, mode.passable.is_some()),
         Element::text("enters", format!("Enters: {enters}")),
      ]
   }
}

impl Panel for ModesPanel {
   fn id(&self) -> &'static str {
      "movement_modes"
   }

   fn title(&self) -> &'static str {
      "Movement modes"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let names: Vec<String> = self.rows().iter().map(name_of).collect();

      if !self.selected.as_ref().is_some_and(|name| names.contains(name)) {
         self.selected = names.into_iter().next();
      }
   }

   fn form(&self) -> Element {
      let mut parts = self
         .chosen()
         .map(|(index, mode)| self.mode_form(index, &mode))
         .unwrap_or_default();
      parts.push(verdict(&field::check_movement(&self.desk.world.file().data())));
      let form = Element::group(Kind::Scroll, "mode_form", parts).growing();
      Element::group(Kind::Split, "modes_page", vec![self.list(), form])
   }

   fn input(&mut self, id: &str, input: Input) {
      let is_on = |is_on: bool| is_on.then_some(Json::Bool(true));
      let number = || input.number().filter(|number| *number != 0).map(Json::from);

      match id {
         "modes" => self.selected = input.text().map(str::to_string).or(self.selected.take()),
         "add" => self.desk.ask_name(ADD, "Add movement mode", "Name:", ""),
         "rename" => match self.selected.clone() {
            Some(name) => self
               .desk
               .ask_name(RENAME, "Rename movement mode", "New name:", &name),
            None => self.desk.explain("Rename movement mode", "movement mode"),
         },
         "remove" => match self.selected {
            Some(_) => self.change(Change::Remove),
            None => self.desk.explain("Remove movement mode", "movement mode"),
         },
         "up" => self.shift(-1),
         "down" => self.shift(1),
         "walk" | "run" => self.set(id, input.number().map(Json::from)),
         "can_run" => self.set(id, (!input.flag()).then_some(Json::Bool(false))),
         "dismount" | "bumps" | "keeps_moving" => self.set(id, is_on(input.flag())),
         "turn_frames" | "first_animation" => self.set(id, number()),
         "every" => {
            let none = Json::Array(Vec::new());
            self.set("passable", (!input.flag()).then_some(none));
         }
         "passable" => {
            let ticked = self
               .chosen()
               .and_then(|(_, mode)| mode.passable)
               .unwrap_or_default();

            if let Some(names) = names_after(&self.behaviors(), &ticked, &input) {
               self.set("passable", Some(Json::array(names)));
            }
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      match id {
         ADD => {
            let added = answer.value("name").and_then(|name| {
               self.desk.edit("Add mode", |world| modes::add(world, name))?;
               Some(stripped(name).to_string())
            });
            self.selected = added.or(self.selected.take());
         }
         RENAME => {
            if let Some(name) = answer.value("name") {
               self.change(Change::Rename(name.to_string()));
            }
         }
         SCRIPTS => {
            let waiting = self.waiting.take();

            if let Some(change) = waiting.filter(|_| matches!(answer, Answer::Accept(_))) {
               self.carry_out(change);
            }
         }
         _ => {}
      }
   }
}
