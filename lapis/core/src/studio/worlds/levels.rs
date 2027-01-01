//! The Levels tab: the world's 16 elevation levels, whom movers on each meet, what arriving on one does and how
//! sprites on it are drawn.

use std::rc::Rc;

use super::desk::{Desk, Panel, buttons, choices, verdict};
use crate::compilers::world::rules::{MEETS_WORDS, ON_ARRIVE, plain_text};
use crate::json::{self, Json};
use crate::python_text::stripped;
use crate::studio::GameRef;
use crate::studio::form::{CellForm, Element, Input, Kind, Row, Tone};
use crate::worlds::World;
use crate::worlds::field::{self, levels};
use crate::worlds::format::MAX_PRIORITY;

const NOTE: &str = "A cell's elevation is one of 16 levels. Movers on two levels meet when either level names the \
                    other (\"all\": every level; \"same\": only itself; or a list such as 1, bridge). Arriving on \
                    a \"keep\" level keeps the mover's own level (bridges).";

/// The columns, by their place.
const NAME: usize = 1;
const MEETS: usize = 2;
const ON_ARRIVE_COLUMN: usize = 4;
const PRIORITY: usize = 5;

/// The Levels tab.
pub struct LevelsPanel {
   desk: Desk,
}

impl LevelsPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      Self {
         desk: Desk::new(game, world),
      }
   }

   fn edit_cell(&mut self, row: &str, column: usize, text: &str) {
      let Ok(index) = row.parse::<i64>() else {
         return;
      };
      let (field, value) = match column {
         NAME => {
            self
               .desk
               .edit("Rename level", |world| levels::rename(world, index, text));
            return;
         }
         MEETS => ("meets", parsed_meets(text)),
         ON_ARRIVE_COLUMN => ("on_arrive", text.into()),
         PRIORITY => ("priority", text.parse::<i64>().map_or(text.into(), Json::from)),
         _ => return,
      };
      self
         .desk
         .edit("Level", |world| levels::set(world, index, field, value));
   }
}

/// Whom a level meets, as the table shows it: a word, or the list.
fn shown_meets(meets: &Json) -> String {
   meets
      .as_text()
      .map_or_else(|| json::format_flat(meets), str::to_string)
}

/// What was typed for whom a level meets: a word, or a list of levels ("1, bridge", or as JSON).
fn parsed_meets(text: &str) -> Json {
   let text = stripped(text);

   if MEETS_WORDS.contains(&text) {
      return text.into();
   }

   let listed = || {
      let names = text.split(',').map(stripped).filter(|name| !name.is_empty());
      Json::array(names.map(Json::from))
   };
   let numbered = |level: &Json| {
      let digits = level
         .as_text()
         .filter(|name| !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_digit()));
      digits
         .and_then(|digits| digits.parse::<i64>().ok())
         .map_or(level.clone(), Json::from)
   };

   match json::parse(text).unwrap_or_else(|_| listed()) {
      Json::Array(levels) => Json::array(levels.iter().map(numbered)),
      other => other,
   }
}

impl Panel for LevelsPanel {
   fn id(&self) -> &'static str {
      "levels"
   }

   fn title(&self) -> &'static str {
      "Levels"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      let world = self.desk.world.file().data();
      let are_default = levels::are_default(&world);
      let tone = if are_default { Tone::Faint } else { Tone::Plain };
      let state = if are_default {
         "The engine's default rule (the world has no levels of its own)."
      } else {
         "The world's own levels."
      };
      let row = |(index, level): (usize, levels::LevelRow)| {
         let met: Vec<String> = level.met.iter().map(usize::to_string).collect();
         Row::new(
            index.to_string(),
            [
               index.to_string(),
               level.name.as_ref().map_or("None".to_string(), plain_text),
               shown_meets(&level.meets),
               met.join(", "),
               plain_text(&level.on_arrive),
               plain_text(&level.priority),
            ],
         )
         .toned(tone)
      };
      let priorities = (0..=MAX_PRIORITY).map(|priority| priority.to_string());
      let columns = [
         ("#", CellForm::Text),
         ("Name", CellForm::Edit),
         ("Meets (as written)", CellForm::Edit),
         ("Meets", CellForm::Text),
         ("On arrive", CellForm::Choice(choices(ON_ARRIVE))),
         ("Sprite priority", CellForm::Choice(choices(priorities))),
      ];
      let rows = levels::rows(&world).into_iter().enumerate().map(row).collect();
      let reset = (
         "reset",
         "Engine default",
         "The engine's default rule (0 meets all, 15 meets all and keeps, the rest themselves)",
      );
      Element::group(
         Kind::Column,
         "levels_page",
         vec![
            Element::text("note", NOTE),
            Element::text("state", state),
            Element::table("levels", "", columns, rows).growing(),
            buttons("level_buttons", [reset]),
            verdict(&field::check_movement(&world)),
         ],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id, input) {
         ("levels", Input::EditCell(row, column, text)) => self.edit_cell(&row, column, &text),
         ("reset", _) => {
            self.desk.edit("Default levels", |world| {
               levels::reset(world);
               Ok(())
            });
         }
         _ => {}
      }
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_whom_a_level_meets() {
      let shown = |text| shown_meets(&parsed_meets(text));
      assert_eq!(shown(" all "), "all");
      assert_eq!(shown("1, bridge"), r#"[1, "bridge"]"#);
      assert_eq!(shown(r#"[2, "3"]"#), "[2, 3]");
      assert_eq!(shown(""), "[]");
   }
}
