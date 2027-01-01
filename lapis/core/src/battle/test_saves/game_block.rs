//! The data the game itself keeps in a test save: a block of bytes with the game's version of it.

use std::path::Path;

use super::TestSave;
use crate::compilers::battle::save_layout::{GAME_HEAD_BYTES, GAME_SECTION, MAGIC, read_image};
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// A test save's key of the block.
const GAME_KEY: &str = "game";

const VERSION_KEY: &str = "version";
const SIZE_KEY: &str = "size";
const BYTES_KEY: &str = "bytes";

/// Bytes shown per line.
pub const ROW_BYTES: usize = 16;

/// Bytes a save in a file starts at a multiple of.
const COPY_UNIT: usize = 4;

/// Bytes as hexadecimal digits.
fn hex(bytes: &[u8]) -> String {
   bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Reads hexadecimal digits, two per byte; space between them does not count.
fn read_hex(text: &str) -> Outcome<Vec<u8>> {
   let digits: Option<Vec<u32>> = text
      .chars()
      .filter(|digit| !digit.is_whitespace())
      .map(|digit| digit.to_digit(16))
      .collect();

   match digits.filter(|digits| digits.len().is_multiple_of(2)) {
      Some(digits) => Ok(digits
         .chunks(2)
         .map(|pair| (pair[0] << 4 | pair[1]) as u8)
         .collect()),
      None => refuse!("the game block's bytes are hex digits (two per byte)"),
   }
}

/// Bytes without the zeros at their end.
fn without_zeros(bytes: &[u8]) -> &[u8] {
   let used = bytes
      .iter()
      .rposition(|byte| *byte != 0)
      .map_or(0, |last| last + 1);
   &bytes[..used]
}

impl TestSave {
   fn game_entry(&self) -> Option<Json> {
      self
         .document
         .data()
         .get(GAME_KEY)
         .filter(|game| game.as_object().is_some())
         .cloned()
   }

   /// The block with the game's version of it.
   pub fn game_block(&self) -> Outcome<Option<(u16, Vec<u8>)>> {
      let Some(game) = self.game_entry() else {
         return Ok(None);
      };
      let size = game.integer(SIZE_KEY).unwrap_or_default();
      let mut data = read_hex(game.text(BYTES_KEY).unwrap_or_default())?;

      if data.len() as i64 > size {
         refuse!("the game block holds {} bytes; its size is {size}", data.len());
      }

      data.resize(size as usize, 0);
      Ok(Some((game.integer(VERSION_KEY).unwrap_or_default() as u16, data)))
   }

   /// Makes the block anew.
   pub fn set_game_block(&self, version: i64, size: i64, data: &[u8]) -> Outcome<()> {
      if u16::try_from(version).is_err() {
         refuse!("a game block's version is 0-{}", u16::MAX);
      }

      if size < 1 {
         refuse!("a game block has 1 byte or more (the game's game_block_bytes())");
      }

      if data.len() as i64 > size {
         refuse!("{} bytes do not fit a {size}-byte block", data.len());
      }

      let game = Json::object([
         (VERSION_KEY, version.into()),
         (SIZE_KEY, size.into()),
         (BYTES_KEY, hex(without_zeros(data)).into()),
      ]);
      self.document.amend(|save| save.set(GAME_KEY, game));
      Ok(())
   }

   /// Changes some bytes of the block.
   pub fn set_game_bytes(&self, offset: i64, data: &[u8]) -> Outcome<()> {
      let Some((version, mut block)) = self.game_block()? else {
         refuse!("the test save has no game block (set one first)");
      };
      let place = usize::try_from(offset)
         .ok()
         .and_then(|offset| block.get_mut(offset..offset + data.len()));
      let Some(place) = place else {
         refuse!(
            "bytes {offset}-{} are past the {}-byte block",
            offset + data.len() as i64 - 1,
            block.len()
         );
      };
      place.copy_from_slice(data);
      self.set_game_block(version.into(), block.len() as i64, &block)
   }

   /// Takes the block out.
   pub fn clear_game_block(&self) {
      self.document.amend(|save| {
         save.remove(GAME_KEY);
      });
   }

   /// Takes the block of a save file the game wrote: that of the newest copy in it. Gives its bytes.
   pub fn read_game_block(&self, path: &Path) -> Outcome<usize> {
      let data = match std::fs::read(path) {
         Ok(data) => data,
         Err(problem) => {
            return Err(StudioError::new(format!(
               "cannot read {}: {}",
               path.display(),
               system_message(&problem, path)
            )));
         }
      };
      let name = path.file_name().unwrap_or_default().to_string_lossy();
      let copies = (0..data.len())
         .step_by(COPY_UNIT)
         .filter(|at| data[*at..].starts_with(&MAGIC.to_le_bytes()));
      let mut newest = None;

      for (sequence, sections) in copies.filter_map(|at| read_image(&data[at..])) {
         if newest.as_ref().is_none_or(|(newest, _)| sequence > *newest) {
            newest = Some((sequence, sections));
         }
      }

      let Some((_, sections)) = newest else {
         refuse!("{name} holds no engine save image");
      };
      let Some(section) = sections
         .get(GAME_SECTION)
         .filter(|section| section.len() >= GAME_HEAD_BYTES)
      else {
         refuse!("{name}'s newest copy has no Game section");
      };
      let (head, body) = section.split_at(GAME_HEAD_BYTES);
      let version = u16::from_le_bytes([head[0], head[1]]);
      let size = u32::from_le_bytes([head[2], head[3], head[4], head[5]]) as usize;
      self.set_game_block(version.into(), size as i64, &body[..size.min(body.len())])?;
      Ok(size)
   }

   /// What is wrong with the block.
   pub(super) fn game_problems(&self) -> Vec<String> {
      let Some(game) = self.game_entry() else {
         return Vec::new();
      };
      let shown = |key: &str| game.get(key).map_or("None".to_string(), repr);
      let mut problems = Vec::new();

      if game
         .integer(VERSION_KEY)
         .is_none_or(|version| u16::try_from(version).is_err())
      {
         problems.push(format!("game: version {} (0-{})", shown(VERSION_KEY), u16::MAX));
      }

      if game.integer(SIZE_KEY).is_none_or(|size| size < 1) {
         problems.push(format!("game: size {} (1 or more bytes)", shown(SIZE_KEY)));
      } else if let Err(problem) = self.game_block() {
         problems.push(format!("game: {problem}"));
      }

      problems
   }

   /// The block's bytes, a line each with its first byte's place.
   pub fn game_rows(&self) -> Outcome<Vec<(usize, String)>> {
      let block = self.game_block()?.map_or(Vec::new(), |(_, block)| block);
      let row = |(index, bytes): (usize, &[u8])| {
         let digits: Vec<String> = bytes.iter().map(|byte| hex(&[*byte])).collect();
         (index * ROW_BYTES, digits.join(" "))
      };
      Ok(block.chunks(ROW_BYTES).enumerate().map(row).collect())
   }

   /// The block as text.
   pub fn game_lines(&self) -> Vec<String> {
      let version = self.game_entry().map(|game| super::shown(&game, VERSION_KEY));

      match self.game_block() {
         Err(problem) => vec![format!("game block: {problem}")],
         Ok(None) => Vec::new(),
         Ok(Some((_, block))) => vec![format!(
            "game block: version {}, {} bytes ({} up to the last non-zero byte)",
            version.unwrap_or_default(),
            block.len(),
            without_zeros(&block).len()
         )],
      }
   }
}

/// Reads hexadecimal digits a user wrote; space is allowed between bytes.
pub fn bytes_of_hex(text: &str) -> Outcome<Vec<u8>> {
   let words: Outcome<Vec<Vec<u8>>> = text.split_ascii_whitespace().map(read_hex).collect();

   match words {
      Ok(words) => Ok(words.concat()),
      Err(_) => refuse!("{}: bytes are hex digits, two per byte", repr_text(text)),
   }
}
