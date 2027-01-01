//! The first scene a new game starts with: its source, the name in the ROM's header and the player's sprite.

use std::fs;
use std::path::{Path, PathBuf};

use crate::documents::ASSETS_SCHEMA;
use crate::engine;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json, repr_text};
use crate::refuse;

/// The templates' folder in the editor's files.
const TEMPLATE_FOLDER: &str = "starter_scene";

/// The scene's source, with a mark for the game's title.
const SOURCE_TEMPLATE: &str = "game.cpp.in";

/// The player's sprite, an asset.
const PLAYER_TEMPLATE: &str = "player.json";

/// Where a game's first scene goes.
pub const SOURCE_FILE: &str = "src/game.cpp";

/// What stands for the game's title in the source.
const TITLE_MARK: &str = "@GAME_TITLE@";

/// Where a new asset manifest goes.
const ASSETS_FILE: &str = "data/assets.json";

/// What a new asset manifest says about itself.
const ASSETS_NOTE: &str = "The game's art. sprite:PLAYER is the player's sprite in the first scene \
                           (src/game.cpp): simple shapes, replace them.";

/// Characters of a ROM's title.
const ROM_TITLE_LENGTH: usize = 12;

/// The ROM title of a name without any letter it may have.
const DEFAULT_ROM_TITLE: &str = "NEW GAME";

/// The game code of a new game.
pub const ROM_CODE: &str = "CNEW";

/// The maker code of a new game.
const ROM_MAKER: &str = "00";

/// Characters of the title that fit on the first scene's screen.
const TITLE_CELLS: usize = 28;

/// The title of a name without any character that shows.
const DEFAULT_TITLE: &str = "New game";

/// The build name of a name without any letter.
const DEFAULT_BUILD_NAME: &str = "game";

/// What a build name begins with when the game's name begins with a digit.
const BUILD_NAME_PREFIX: &str = "game_";

/// A name with some characters replaced by spaces, single spaces only and at most some characters.
fn fitted(name: &str, is_kept: impl Fn(char) -> bool, length: usize, default: &str) -> String {
   let kept: String = name.chars().map(|c| if is_kept(c) { c } else { ' ' }).collect();
   let words: Vec<&str> = kept.split(' ').filter(|word| !word.is_empty()).collect();
   let text: String = words.join(" ").chars().take(length).collect();
   let text = text.trim_end();
   (if text.is_empty() { default } else { text }).to_string()
}

/// A game's name as a name in its build.
pub fn build_name(name: &str) -> String {
   let mut out = String::new();

   for c in name.chars() {
      if c.is_ascii_alphanumeric() || c == '_' {
         out.push(c);
      } else if !out.ends_with('\0') {
         out.push('\0');
      }
   }

   let out = out.replace('\0', "_");
   let out = out.trim_matches('_');

   if out.is_empty() {
      return DEFAULT_BUILD_NAME.to_string();
   }

   if out.starts_with(|c: char| c.is_ascii_digit()) {
      return format!("{BUILD_NAME_PREFIX}{out}");
   }

   out.to_string()
}

/// A game's name as the title in its ROM's header.
pub fn rom_title(name: &str) -> String {
   let is_kept = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit();
   fitted(&name.to_uppercase(), is_kept, ROM_TITLE_LENGTH, DEFAULT_ROM_TITLE)
}

/// A game's name as the first scene shows it.
pub fn title_text(name: &str) -> String {
   let is_kept = |c: char| (' '..='~').contains(&c) && !['"', '\\', '@'].contains(&c);
   fitted(name, is_kept, TITLE_CELLS, DEFAULT_TITLE)
}

/// A mark of a template that is left in a text.
fn left_mark(text: &str) -> Option<&str> {
   text.match_indices('@').find_map(|(at, _)| {
      let word = &text[at + 1..];
      let end = word.find(|c: char| !c.is_ascii_uppercase() && c != '_')?;
      (end > 0 && word[end..].starts_with('@')).then(|| &text[at..at + end + 2])
   })
}

fn template(name: &str) -> Outcome<PathBuf> {
   Ok(engine::editor_data(TEMPLATE_FOLDER)?.join(name))
}

/// The first scene's source for a game of some name.
pub fn source_text(name: &str) -> Outcome<String> {
   let path = template(SOURCE_TEMPLATE)?;
   let text = match fs::read_to_string(&path) {
      Ok(text) => text.replace("\r\n", "\n").replace(TITLE_MARK, &title_text(name)),
      Err(problem) => refuse!(
         "cannot read the scene template {}: {}",
         path.display(),
         system_message(&problem, &path)
      ),
   };

   if let Some(mark) = left_mark(&text) {
      refuse!("{}: {mark} is not a mark the Studio fills", path.display());
   }

   Ok(text)
}

/// The player's sprite a new game starts with.
pub fn player_asset() -> Outcome<Json> {
   let path = template(PLAYER_TEMPLATE)?;
   let asset = json::load(&path).map_err(|problem| {
      StudioError::new(format!(
         "cannot read the player sprite template {}: {problem}",
         path.display()
      ))
   })?;

   if asset.text("key").is_none() {
      refuse!("{}: not an asset record", path.display());
   }

   Ok(asset)
}

fn failed(problem: &std::io::Error, path: &Path) -> StudioError {
   StudioError::new(system_message(problem, path))
}

/// Puts an entry before the first entry of a name, or at the end.
fn insert(project: &mut Json, at: Option<usize>, key: &str, value: Json) {
   if let Some(entries) = project.as_object_mut() {
      let at = at.unwrap_or(entries.len());
      entries.shift_insert(at, key.to_string(), value);
   }
}

fn place_of(project: &Json, key: &str) -> Option<usize> {
   project.as_object().and_then(|entries| entries.get_index_of(key))
}

/// Adds the player's sprite to a game's asset manifest, which is made when the project names none.
fn add_player(game: &Path, project: &mut Json, name: &str) -> Outcome<PathBuf> {
   let player = player_asset()?;
   let named = project.text("assets").filter(|assets| !assets.is_empty());
   let (path, mut manifest) = match named {
      Some(assets) => {
         let path = game.join(assets);
         let manifest = json::load(&path)?;

         if manifest.text("schema") != Some(ASSETS_SCHEMA) {
            refuse!("{}: not an asset manifest ({ASSETS_SCHEMA})", path.display());
         }

         (path, manifest)
      }
      None => {
         let path = game.join(ASSETS_FILE);

         if path.exists() {
            refuse!(
               "{} exists already: a new game starts in a new folder",
               path.display()
            );
         }

         let manifest = Json::object([
            ("schema", ASSETS_SCHEMA.into()),
            ("id", format!("{name}_assets").into()),
            ("editor", Json::object([("notes", ASSETS_NOTE.into())])),
            ("assets", Json::Array(Vec::new())),
         ]);
         project.remove("assets");
         let before = place_of(project, "battle");
         insert(project, before, "assets", ASSETS_FILE.into());
         (path, manifest)
      }
   };
   let key = player.text("key").unwrap_or_default();
   let assets = manifest.list_or_new("assets");

   if assets.iter().any(|asset| asset.text("key") == Some(key)) {
      refuse!("{} has an asset {} already", path.display(), repr_text(key));
   }

   assets.push(player);

   if let Some(folder) = path.parent() {
      fs::create_dir_all(folder).map_err(|problem| failed(&problem, folder))?;
   }

   json::save(&path, &manifest)?;
   Ok(path)
}

/// Adds the first scene to a new game: writes its source and the player's sprite, and names both in the project.
/// Gives the files it wrote.
pub fn add(game: &Path, project: &mut Json, name: &str) -> Outcome<Vec<PathBuf>> {
   let source = game.join(SOURCE_FILE);

   if source.exists() {
      refuse!(
         "{} exists already: a new game starts in a new folder",
         source.display()
      );
   }

   let text = source_text(name)?;
   let assets = add_player(game, project, &build_name(name))?;

   if let Some(folder) = source.parent() {
      fs::create_dir_all(folder).map_err(|problem| failed(&problem, folder))?;
   }

   fs::write(&source, text).map_err(|problem| failed(&problem, &source))?;
   project.remove("rom");
   project.remove("sources");
   let rom = Json::object([
      ("title", rom_title(name).into()),
      ("code", ROM_CODE.into()),
      ("maker", ROM_MAKER.into()),
   ]);
   let after = place_of(project, "editor").map(|at| at + 1);
   insert(project, after, "rom", rom);
   insert(
      project,
      after.map(|at| at + 1),
      "sources",
      Json::array([SOURCE_FILE]),
   );
   Ok(vec![source, assets])
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn names_fit_their_places() {
      assert_eq!(build_name("  My game: 2 "), "My_game_2");
      assert_eq!(build_name("3 birds"), "game_3_birds");
      assert_eq!(build_name("é"), "game");
      assert_eq!(build_name("a__b"), "a__b");
      assert_eq!(rom_title("My little game world"), "MY LITTLE GA");
      assert_eq!(rom_title("é"), "NEW GAME");
      assert_eq!(title_text("Say \"hi\" @ é you"), "Say hi you");
      assert_eq!(left_mark("a@b @A_B@"), Some("@A_B@"));
   }
}
