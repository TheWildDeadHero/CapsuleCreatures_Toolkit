//! Where the game's bestiary names moves and species of its battle.

use std::path::PathBuf;

use super::game_files::GameProject;
use super::project::BattleProject;
use super::renames::{RenameChange, Renaming, records_of, shown_name};
use crate::compilers::manifest_paths::resolved;
use crate::error::Outcome;
use crate::json::{self, Json};

/// Schema of a bestiary.
const BESTIARY_SCHEMA: &str = "capsule.bestiary/1";

/// The project manifest's key of the bestiary.
const BESTIARY_KEY: &str = "bestiary";

/// The kind of a bestiary's function with research tasks.
const RESEARCH_KIND: &str = "research";

/// The bestiary of the battle's game, when the game's battle is this one.
fn bestiary_of(project: &BattleProject) -> Option<PathBuf> {
   let game = GameProject::around(project.battle().path())?.ok()?;
   let bestiary = game.data_file(BESTIARY_KEY).ok()??;

   if !bestiary.is_file() {
      return None;
   }

   let battle = match (game.file("battle").ok()?, game.file("maps").ok()?) {
      (Some(battle), _) => battle,
      (None, Some(world)) => {
         let relative = json::load(&world).ok()?.text("battle")?.to_string();
         resolved(&world.parent()?.join(relative))
      }
      (None, None) => return None,
   };
   (battle == resolved(project.battle().path())).then_some(bestiary)
}

/// The research tasks that name a move.
fn rename_moves(bestiary: &mut Json, at: &str, renaming: &mut Renaming<'_>) {
   let research = records_of(bestiary, "functions").filter(|own| own.text("kind") == Some(RESEARCH_KIND));

   for function in research {
      for task in records_of(function, "tasks") {
         let place = format!("{at}: research task {}", shown_name(task));
         renaming.key(task, "move", || place);
      }
   }
}

/// A parameter's value: a species, or a list of them. A list is one place.
fn rename_value(value: Option<&mut Json>, place: String, renaming: &mut Renaming<'_>) {
   let Some(Json::Array(species)) = value else {
      renaming.value(value, || place);
      return;
   };
   let mut named = species
      .iter_mut()
      .filter(|own| own.as_text() == Some(renaming.old))
      .peekable();

   if named.peek().is_none() {
      return;
   }

   renaming.found.push(place);

   if let Some(new) = renaming.new {
      named.for_each(|own| *own = new.into());
   }
}

/// The entries and parameters that name a species.
fn rename_species(bestiary: &mut Json, at: &str, renaming: &mut Renaming<'_>) {
   for entry in records_of(bestiary, "entries") {
      let place = format!(
         "{at}: entry {}",
         entry.get("key").map_or("None".to_string(), json::plain)
      );
      renaming.key(entry, "species", || place);
   }

   let is_of_species = |parameter: &&mut Json| match parameter.text("kind") {
      Some("species") => true,
      Some("list") => parameter.text("of") == Some("species"),
      _ => false,
   };
   let mut names = Vec::new();

   for parameter in records_of(bestiary, "parameters").filter(is_of_species) {
      let name = shown_name(parameter);
      let place = format!("{at}: parameter {name} default");
      rename_value(parameter.get_mut("default"), place, renaming);
      names.push(name);
   }

   let values = bestiary.get_mut("values").and_then(Json::as_object_mut);

   for (key, given) in values.into_iter().flatten() {
      for name in &names {
         rename_value(given.get_mut(name), format!("{at}: {key} {name}"), renaming);
      }
   }
}

/// What finds or changes the names in a bestiary.
type Rename = fn(&mut Json, &str, &mut Renaming<'_>);

fn follow(change: &RenameChange<'_>, rename: Rename) -> Outcome<Vec<String>> {
   if change.new == Some(change.old) {
      return Ok(Vec::new());
   }

   let Some(path) = bestiary_of(change.project) else {
      return Ok(Vec::new());
   };
   let document = change.project.follower(&path, BESTIARY_SCHEMA)?;
   let at = path.file_name().unwrap_or_default().to_string_lossy();
   let mut renaming = Renaming {
      old: change.old,
      new: change.new,
      found: Vec::new(),
   };
   let mut data = document.data().clone();
   rename(&mut data, &at, &mut renaming);

   if change.new.is_some() && !renaming.found.is_empty() {
      document.edit(change.label, |own| {
         *own = data;
         Ok(())
      })?;
   }

   Ok(renaming.found)
}

/// Lets the bestiary's research tasks follow a move's rename.
pub(super) fn follow_moves(change: &RenameChange<'_>) -> Outcome<Vec<String>> {
   follow(change, rename_moves)
}

/// Lets the bestiary's entries and parameters follow a species' rename.
pub(super) fn follow_species(change: &RenameChange<'_>) -> Outcome<Vec<String>> {
   follow(change, rename_species)
}
