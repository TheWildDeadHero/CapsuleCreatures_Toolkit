//! A game's field profile (capsule.field/1): the order of the overworld's frame, with the game's own hooks, the style
//! of its fades, the phases of its warps, what a finished step does and what field scripts tell the game.

use std::path::PathBuf;
use std::rc::Rc;

use super::game_folder;
use crate::compilers::manifest_paths::resolved;
use crate::documents::{DocumentRef, Owner, Workspace};
use crate::engine;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, Layout, plain, repr_text};
use crate::refuse;

mod check;
mod sections;
mod steps;
mod tree;

pub use check::problem;
pub use sections::*;
pub use steps::*;
pub use tree::*;

/// The profile's schema.
pub const SCHEMA: &str = "capsule.field/1";

/// The key of the project that names the profile.
pub const PROJECT_KEY: &str = "field";

/// The profile made when the project names none, from the game folder.
pub const DEFAULT_FILE: &str = "reference/field.json";

/// The engine's own profile, from its checkout.
const ENGINE_PROFILE: &str = "src/overworld/field_default.json";

/// The layout of a new profile.
const NEW_LAYOUT: Layout = Layout {
   indent: Some(1),
   ascii: false,
};

/// The engine's stages of a frame, by name.
pub const STAGES: [&str; 18] = [
   "banner",
   "darkness",
   "fade",
   "field",
   "field_effects",
   "field_held",
   "map",
   "parallel",
   "release",
   "screen",
   "script",
   "script_frame",
   "sprites",
   "take_event",
   "text_layer",
   "timer",
   "timer_draw",
   "transition",
];

/// The engine's conditions, by name.
pub const CONDITIONS: [&str; 4] = ["field_locked", "previewing", "script_running", "transitioning"];

/// Before a condition that must not hold.
pub const NOT: &str = "!";

/// Before the name of a function of the game's.
pub const HOOK: &str = "hook:";

/// Before the name of a function of the game's that answers true or false.
pub const HOOK_IF: &str = "hook_if:";

/// Before the name of a part that the frame runs.
pub const PART: &str = "part:";

/// Before the name of the function that gives the walker's input.
const HOOK_INTENT: &str = "hook_intent:";

/// The item that ends the frame.
pub const END: &str = "end";

const FRAME: &str = "frame";

const PARTS: &str = "parts";

const INTENT: &str = "intent";

/// The engine's own profile.
pub fn engine_default() -> Outcome<Json> {
   let path = engine::root()?.join(ENGINE_PROFILE);
   json::load(&path).map_err(|problem| {
      StudioError::new(format!(
         "cannot read the engine's default profile {}: {problem}",
         path.display()
      ))
   })
}

/// The profile the project names.
pub fn profile_path(project: &DocumentRef) -> Outcome<Option<PathBuf>> {
   let data = project.data();
   let Some(path) = data.given(PROJECT_KEY) else {
      return Ok(None);
   };

   match path.as_text().filter(|path| !path.is_empty()) {
      Some(path) => Ok(Some(resolved(&game_folder(project).join(path)))),
      None => refuse!("'{PROJECT_KEY}' must be a path relative to the game folder"),
   }
}

/// Opens the project's profile to edit it; nothing when it names none.
pub fn open(project: &DocumentRef, workspace: &Workspace, owner: &Rc<Owner>) -> Outcome<Option<DocumentRef>> {
   let Some(path) = profile_path(project)? else {
      return Ok(None);
   };

   match workspace.open(&path, SCHEMA, owner) {
      Ok(profile) => Ok(Some(profile)),
      Err(problem) => refuse!("cannot read {}: {problem}", path.display()),
   }
}

/// Gives a game a profile of its own: a copy of the engine's, which the project then names.
pub fn create(project: &DocumentRef) -> Outcome<PathBuf> {
   if let Some(named) = project.data().given(PROJECT_KEY) {
      refuse!("the project names a field profile already: {}", plain(named));
   }

   let profile = engine_default()?;
   let path = resolved(&game_folder(project).join(DEFAULT_FILE));

   if path.exists() {
      refuse!("{} exists: name it in the project, or move it", path.display());
   }

   if let Err(problem) = json::save_as(&path, &profile, Some(NEW_LAYOUT)) {
      refuse!("cannot write {}: {problem}", path.display());
   }

   project.edit("Name the field profile", |data| {
      data.set(PROJECT_KEY, DEFAULT_FILE);
      Ok(())
   })?;
   Ok(path)
}

/// A function's name as the user typed it, without spaces around it.
fn function_name(typed: &str) -> Outcome<&str> {
   let name = typed.trim();

   if name.is_empty() || name.contains(':') || name.contains(char::is_whitespace) {
      refuse!("{}: a hook is named by a plain function name", repr_text(typed));
   }

   Ok(name)
}

/// A function's name with what is before it; nothing for no name or an empty one.
fn optional_hook(prefix: &str, name: Option<&str>) -> Outcome<Option<Json>> {
   let name = name.filter(|name| !name.is_empty());
   let hook = |name| Ok(Json::from(format!("{prefix}{}", function_name(name)?)));
   name.map(hook).transpose()
}

/// The name in a text such as "hook:NAME"; a text without a prefix as it is.
pub fn hook_name(text: Option<&Json>) -> String {
   let text = text.and_then(Json::as_text).unwrap_or_default();
   text.split_once(':').map_or(text, |(_, name)| name).to_string()
}

/// Whether a name is one a function of the game's or a part can have.
fn is_identifier(name: &str) -> bool {
   name.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
      && name
         .chars()
         .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Takes an object out of a manifest when nothing is in it.
fn drop_empty(data: &mut Json, key: &str) {
   if data
      .get(key)
      .and_then(Json::as_object)
      .is_some_and(|entries| entries.is_empty())
   {
      data.remove(key);
   }
}

/// Sets an entry, or takes it out.
fn set_or_remove(data: &mut Json, key: &str, value: Option<Json>) {
   match value {
      Some(value) => data.set(key, value),
      None => {
         data.remove(key);
      }
   }
}

/// The function that gives the walker's input; without one the frame's own input counts.
pub fn intent(data: &Json) -> Option<String> {
   data
      .get(INTENT)
      .filter(|intent| intent.as_text().is_some())
      .map(|intent| hook_name(Some(intent)))
}

/// Sets the function that gives the walker's input, or takes it out.
pub fn set_intent(data: &mut Json, name: Option<&str>) -> Outcome<()> {
   set_or_remove(data, INTENT, optional_hook(HOOK_INTENT, name)?);
   Ok(())
}
