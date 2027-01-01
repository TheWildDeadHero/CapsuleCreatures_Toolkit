//! The game's own block in a test save.

use super::{OpenSave, boxed};
use crate::battle::test_saves::{TestSave, bytes_of_hex};
use crate::studio::battle::{Desk, row};
use crate::studio::form::{Element, Input, Kind};

const TITLE: &str = "Game block (the image's Game section: the game's own save data)";
const NO_BLOCK: &str = "(no game block: the image has no Game section)";

/// The biggest block that can be typed.
const MAX_SIZE: i64 = 0x7FFF_FFFF;

/// The block as typed, until "Apply" writes it.
#[derive(Default)]
pub struct GameBlock {
   /// The test save's state the values are of.
   shown: Option<(String, u64)>,
   version: i64,
   size: i64,
   digits: String,
   info: String,
}

impl GameBlock {
   /// Shows what the test save has, when it changed.
   pub fn refresh(&mut self, save: Option<&TestSave>) {
      let now = save.map(|save| {
         let document = save.document();
         (document.path().display().to_string(), document.revision())
      });

      if now.is_some() && now == self.shown {
         return;
      }

      let own = save.and_then(|save| {
         let data = save.document().data();
         let block = data.get("game").filter(|block| block.as_object().is_some())?;
         let number = |key: &str, missing: i64| block.integer(key).unwrap_or(missing);
         let numbers = (number("version", 0), number("size", 1));
         let digits = save.game_rows().map(|rows| {
            let lines = rows.into_iter().map(|(_, line)| line);
            lines.collect::<Vec<_>>().join("\n")
         });
         let (digits, info) = match digits {
            Ok(digits) => (digits, save.game_lines().join("; ")),
            Err(problem) => (String::new(), problem.message().to_string()),
         };
         Some((numbers, digits, info))
      });
      let ((version, size), digits, info) =
         own.unwrap_or_else(|| ((0, 1), String::new(), NO_BLOCK.to_string()));
      *self = Self {
         shown: now,
         version,
         size,
         digits,
         info,
      };
   }

   /// The block.
   pub fn form(&self, save: Option<&TestSave>) -> Element {
      let is_open = save.is_some();
      let button = |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(is_open);
      let version = Element::number("game.version", "Version", self.version, 0, i64::from(u16::MAX))
         .with_tip("The version the game passes in its save::GameBlock (another one: not loaded)");
      let size = Element::number("game.size", "Size", self.size, 1, MAX_SIZE)
         .with_tip("The game's game_block_bytes() (another size: not loaded)");
      let digits = Element::new(Kind::Lines, "game.digits", "")
         .with_value(&self.digits)
         .with_hint("hex bytes (the rest of the block is zeros)");
      boxed(
         "game",
         TITLE,
         vec![
            row(
               "game.buttons",
               vec![
                  version.when(is_open),
                  size.when(is_open),
                  button("game.apply", "Apply", "Write the version, size and bytes"),
                  button(
                     super::FROM_FILE,
                     "From a save file...",
                     "Take the Game section of a save the game wrote",
                  ),
                  button("game.remove", "Remove", "The image has no Game section"),
               ],
            ),
            digits.when(is_open),
            Element::text("game.info", &self.info),
         ],
      )
   }

   /// Takes what the user did with an element.
   pub fn input(&mut self, desk: &mut Desk, open: &OpenSave, id: &str, input: &Input) {
      match id {
         "version" => self.version = input.number().unwrap_or(self.version),
         "size" => self.size = input.number().unwrap_or(self.size),
         "digits" => self.digits = input.text().unwrap_or_default().to_string(),
         "apply" => {
            let digits: String = self.digits.split_whitespace().collect();
            let label = "Game block";

            match bytes_of_hex(&digits) {
               Ok(bytes) => open.change(desk, label, |save| {
                  save.set_game_block(self.version, self.size, &bytes)
               }),
               Err(_) => desk.warn(label, "the bytes are hex digits, two per byte"),
            }
         }
         "remove" => open.change(desk, "No game block", |save| {
            save.clear_game_block();
            Ok(())
         }),
         _ => {}
      }
   }
}
