//! A new bestiary of a game.

use std::path::Path;
use std::rc::Rc;

use super::entries::{key_for, new_entry};
use super::{ALL_ENTRIES, Bestiary, HABITAT_KIND, Holder, PROJECT_KEY, SCHEMA, name_of};
use crate::compilers::manifest_paths::{relative_to_folder, resolved};
use crate::documents::{Document, When, group, on_group};
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::refuse;
use crate::texts::code_pages::game_folder;
use crate::worlds::World;

/// Where a new bestiary goes in its game's folder.
pub const DEFAULT_FILE: &str = "data/bestiary.json";

/// The name of a new bestiary's dex.
pub const DEFAULT_DEX: &str = "national";

/// The name of a new bestiary's habitat function.
pub const DEFAULT_HABITAT: &str = "habitat";

/// The only entry of a bestiary without species.
const FIRST_ENTRY: &str = "entry_1";

const LABEL: &str = "New bestiary";

/// How to make a bestiary.
#[derive(Clone, Debug)]
pub struct NewBestiary {
   /// Its file in the game's folder.
   pub file: String,
   /// Whether it gets an entry for each species of the battle.
   pub fills: bool,
}

impl Default for NewBestiary {
   fn default() -> Self {
      Self {
         file: DEFAULT_FILE.to_string(),
         fills: true,
      }
   }
}

/// A dex of every entry.
pub(super) fn default_dex() -> Json {
   Json::object([("name", DEFAULT_DEX.into()), ("entries", ALL_ENTRIES.into())])
}

impl Bestiary {
   /// Makes a game's bestiary and names it in the project manifest, as one undo step. Nothing is saved yet.
   pub fn create(path: &Path, world: Option<Rc<World>>, holder: Holder, new: &NewBestiary) -> Outcome<Self> {
      let (project, world) = holder.open_game(path, world)?;

      if let Some(named) = project.data().given(PROJECT_KEY) {
         refuse!(
            "{} names a bestiary already ({})",
            name_of(&project),
            plain(named)
         );
      }

      let game = resolved(&game_folder(project.path()));
      let file = resolved(&game.join(&new.file));

      if !file.starts_with(&game) {
         refuse!("{}: the bestiary goes inside the game folder", new.file);
      }

      if file.exists() || holder.workspace.find(&file).is_some() {
         refuse!("{} exists already", new.file);
      }

      let mut functions = Vec::new();

      if world.is_some() {
         functions.push(Json::object([
            ("name", DEFAULT_HABITAT.into()),
            ("kind", HABITAT_KIND.into()),
         ]));
      }

      let empty = || Json::Array(Vec::new());
      let data = Json::object([
         ("schema", SCHEMA.into()),
         ("entries", empty()),
         ("dexes", Json::array([default_dex()])),
         ("parameters", empty()),
         ("areas", empty()),
         ("functions", functions.into()),
         ("values", Json::object([])),
      ]);
      let document = Document::new(data, &file, SCHEMA)?;
      let bestiary = Self::of(project.clone(), document.clone(), world, holder.clone());
      let species = if new.fills {
         bestiary.species_names()?
      } else {
         Vec::new()
      };
      let mut keys: Vec<String> = Vec::new();
      let mut entries = Vec::new();

      for species in &species {
         let key = key_for(species, &keys)?;
         entries.push(new_entry(&key, Some(species)));
         keys.push(key);
      }

      if entries.is_empty() {
         entries.push(new_entry(FIRST_ENTRY, None));
      }

      document.edit(LABEL, |data| {
         data.set("entries", entries);
         Ok(())
      })?;
      document.forget_steps();
      group(|| {
         project.edit(LABEL, |data| {
            data.set(PROJECT_KEY, relative_to_folder(&file, &game));
            Ok(())
         })?;
         bestiary.compile_with(bestiary.sources())?;
         let owner = match bestiary.world() {
            Some(world) => world.owner().clone(),
            None => holder.owner.clone(),
         };
         let (workspace, path) = (holder.workspace.clone(), file.clone());
         let forget = {
            let (workspace, owner, path) = (workspace.clone(), owner.clone(), path.clone());
            move || workspace.forget(&path, &owner)
         };
         on_group(When::Undone, forget);
         workspace.adopt(document.clone(), &owner);
         let again = document.clone();
         on_group(When::Redone, move || {
            workspace.adopt(again.clone(), &owner);
         });
         Ok(())
      })?;
      document.mark_unsaved();
      Ok(bestiary)
   }
}
