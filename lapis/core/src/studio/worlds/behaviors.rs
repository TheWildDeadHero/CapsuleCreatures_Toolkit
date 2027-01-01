//! The Behaviors tab: what the cells of each kind of terrain do to who walks there.

use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, Panel, choice_of, name_checks, names_after};
use crate::compilers::event_compiler::DIRECTIONS;
use crate::compilers::world::rules::{BEHAVIOR_KINDS, is_truthy, plain_text};
use crate::studio::GameRef;
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::Answer;
use crate::worlds::World;
use crate::worlds::behaviors::{self, BehaviorRow};
use crate::worlds::field::modes;

/// Starts the id of the check box of a side with a wall.
const WALL_PREFIX: &str = "wall:";

/// The Behaviors tab.
pub struct BehaviorsPanel {
   desk: Desk,
   selected: Option<String>,
}

fn name_of(row: &BehaviorRow) -> String {
   row.name.as_ref().map_or("None".to_string(), plain_text)
}

/// The direction the form shows.
fn direction_of(row: &BehaviorRow) -> String {
   let direction = row.direction.as_ref().filter(|to| is_truthy(Some(to)));
   direction.map_or(DIRECTIONS[0].to_string(), plain_text)
}

impl BehaviorsPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      let mut panel = Self {
         desk: Desk::new(game, world),
         selected: None,
      };
      panel.refresh();
      panel
   }

   fn rows(&self) -> Vec<BehaviorRow> {
      behaviors::rows(&self.desk.world.file().data())
   }

   fn chosen(&self) -> Option<BehaviorRow> {
      let selected = self.selected.as_ref()?;
      self.rows().into_iter().find(|row| name_of(row) == *selected)
   }

   fn modes(&self) -> Vec<String> {
      modes::names(&self.desk.world.file().data())
   }

   fn list(&self) -> Element {
      let row = |(index, behavior): (usize, &BehaviorRow)| {
         let name = name_of(behavior);
         Row::new(&name, [format!("{index} {name}")])
      };
      let rows = self.rows().iter().enumerate().map(row).collect();
      Element::group(
         Kind::Column,
         "behaviors_pane",
         vec![
            Element::text("heading", "Behaviors (index: the cells' behavior)"),
            Element::rows("behaviors", self.selected.as_deref().unwrap_or_default(), rows).growing(),
            Element::button("add", "Add...", "A new behavior, entered by every mode"),
         ],
      )
      .wide(LIST_WIDTH)
   }

   fn behavior_form(&self, row: &BehaviorRow) -> Vec<Element> {
      let wall = |side: &&str| {
         Element::check(
            format!("{WALL_PREFIX}{side}"),
            *side,
            row.walls.iter().any(|wall| wall == side),
         )
         .with_tip(format!(
            "A step leaving the cell {side}, or entering it from {side}, is blocked"
         ))
      };
      let mut walls = vec![Element::text("walls_label", "Walls")];
      walls.extend(DIRECTIONS.iter().map(wall));
      let passable = row.passable.clone().unwrap_or_default();
      vec![
         Element::check("solid", "solid (nothing enters)", row.is_solid),
         choice_of("kind", "Does", row.kind, BEHAVIOR_KINDS).with_tip(
            "slide: keeps the walker going until blocked; ledge: jumped over moving its direction (whatever the \
             cell's own collision), a wall otherwise; push: a forced step; counter: A facing it talks to the \
             object beyond",
         ),
         choice_of("direction", "Direction", &direction_of(row), DIRECTIONS)
            .when(behaviors::is_directed(row.kind)),
         Element::group(Kind::Row, "walls", walls),
         Element::check(
            "every",
            "Entered by: every movement mode",
            row.passable.is_none(),
         ),
         name_checks("passable", &self.modes(), &passable, row.passable.is_some()),
      ]
   }

   fn change_behavior(&mut self, id: &str, input: &Input) {
      let (Some(name), Some(row)) = (self.selected.clone(), self.chosen()) else {
         self.desk.explain("Behavior", "behavior");
         return;
      };

      match id {
         "solid" => {
            self.desk.edit("Behavior", |world| {
               behaviors::set_solid(world, &name, input.flag())
            });
         }
         "kind" | "direction" => {
            let (mut kind, mut direction) = (row.kind.to_string(), direction_of(&row));
            let changed = if id == "kind" { &mut kind } else { &mut direction };
            *changed = input.text().unwrap_or_default().to_string();
            self.desk.edit("Behavior", |world| {
               behaviors::set_kind(world, &name, &kind, Some(&direction))
            });
         }
         "every" => {
            let modes = (!input.flag()).then_some(&[][..]);
            self
               .desk
               .edit("Behavior", |world| behaviors::set_passable(world, &name, modes));
         }
         "passable" => {
            let ticked = row.passable.unwrap_or_default();

            if let Some(modes) = names_after(&self.modes(), &ticked, input) {
               self.desk.edit("Behavior", |world| {
                  behaviors::set_passable(world, &name, Some(&modes))
               });
            }
         }
         _ => {
            if let Some(changed) = id.strip_prefix(WALL_PREFIX) {
               let has_wall = |side: &&str| {
                  if *side == changed {
                     input.flag()
                  } else {
                     row.walls.iter().any(|wall| wall == side)
                  }
               };
               let sides: Vec<String> = DIRECTIONS
                  .into_iter()
                  .filter(has_wall)
                  .map(str::to_string)
                  .collect();
               self.desk.edit("Behavior walls", |world| {
                  behaviors::set_walls(world, &name, &sides)
               });
            }
         }
      }
   }
}

impl Panel for BehaviorsPanel {
   fn id(&self) -> &'static str {
      "behaviors"
   }

   fn title(&self) -> &'static str {
      "Behaviors"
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
         .map(|row| self.behavior_form(&row))
         .unwrap_or_default();
      parts.push(Element::note(
         "note",
         "Maps name behaviors in their behavior dictionaries; World > Validate compiles the world as the build \
          does.",
      ));
      let form = Element::group(Kind::Scroll, "behavior_form", parts).growing();
      Element::group(Kind::Split, "behaviors_page", vec![self.list(), form])
   }

   fn input(&mut self, id: &str, input: Input) {
      match id {
         "behaviors" => self.selected = input.text().map(str::to_string).or(self.selected.take()),
         "add" => self.desk.ask_name("add", "Add behavior", "Name:", ""),
         _ => self.change_behavior(id, &input),
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if id != "add" {
         return;
      }

      if let Some(name) = answer.name("name") {
         let added = self
            .desk
            .edit("Add behavior", |world| behaviors::add(world, name));

         if added.is_some() {
            self.selected = Some(name.to_string());
         }
      }
   }
}
