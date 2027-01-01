//! The panel of the draw a battle's start makes for the items of creatures met without an owner.

use std::rc::Rc;

use crate::compilers::battle::unowned_items::{EMPTY_PLACES, MAX_OUTCOMES};
use crate::json::Json;
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, choice_of, column, row};
use crate::studio::form::{Element, Input, Kind};

const NOTE: &str = "When a battle starts, every battler of an unowned party that holds no item draws once against its \
                    species' unowned held items (Content > Species: Unowned items): the draw falls into an item's \
                    share, in the list's order, or into the share of no item. The draw's outcomes are by default the \
                    least common multiple of the chances; give a size when the game rolls a fixed number (100, 256) \
                    that every chance divides.";

/// The size shown before the data gives one: a draw of percents.
const START_OUTCOMES: i64 = 100;

/// The panel.
pub struct UnownedRollPanel {
   desk: Desk,
}

impl UnownedRollPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
      }
   }

   /// The size the draw has or would have.
   fn outcomes(&self) -> i64 {
      let given = self.desk.project.item_draw().outcomes;
      let given = given.as_ref().and_then(Json::as_integer);
      let drawn = || {
         let table = self.desk.project.unowned_item_table();
         table.map(|table| table.outcomes)
      };
      given.or_else(drawn).unwrap_or(START_OUTCOMES)
   }

   fn set_size(&mut self, outcomes: Option<i64>) {
      self.desk.edit("Unowned item draw size", |project| {
         project.set_item_draw(outcomes, None)
      });
   }
}

impl Panel for UnownedRollPanel {
   fn id(&self) -> &'static str {
      "unowned_roll"
   }

   fn title(&self) -> String {
      "Unowned held items".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      let draw = self.desk.project.item_draw();
      let is_default = draw.outcomes.is_none();
      let size = Element::number("outcomes", "Draw size (out_of)", self.outcomes(), 1, MAX_OUTCOMES);
      let lines = self.desk.project.item_draw_lines();
      let lines = lines.iter().enumerate();
      let lines = lines.map(|(at, line)| Element::text(format!("draw.{at}"), line));
      column(
         "unowned_roll",
         vec![
            Element::note("note", NOTE),
            row(
               "size",
               vec![
                  size.when(!is_default),
                  Element::check(
                     "default",
                     "Default (the chances' least common multiple)",
                     is_default,
                  ),
               ],
            ),
            choice_of("empty", "No item's share", &draw.empty, EMPTY_PLACES),
            Element::text("draw_title", "The draw:"),
            Element::group(Kind::Scroll, "draw", vec![column("draw_lines", lines.collect())]).growing(),
            self.desk.errors(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match id {
         "default" if input.flag() => self.set_size(None),
         "default" => self.set_size(Some(self.outcomes())),
         "outcomes" => {
            if let Some(outcomes) = input.number() {
               self.set_size(Some(outcomes));
            }
         }
         "empty" => {
            let outcomes = self.desk.project.item_draw().outcomes;
            let outcomes = outcomes.as_ref().and_then(Json::as_integer);
            self.desk.edit("Unowned item draw empty share", |project| {
               project.set_item_draw(outcomes, input.text())
            });
         }
         _ => {}
      }
   }
}
