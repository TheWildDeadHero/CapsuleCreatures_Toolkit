//! The build settings of a scripts manifest, as the page shows and changes them.

use crate::compilers::manifest_paths::relative_to_folder;
use crate::compilers::manifests::is_absolute;
use crate::compilers::script::language::VM_OPTIONS;
use crate::compilers::script::settings::MAX_OBJECT_BASE;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::scripts::ScriptProject;
use crate::scripts::project::{MAX_STACK_DEPTH, NEW_STACK_DEPTH, plain_path};
use crate::studio::form::{Element, Input, Kind};

/// Starts the id of a glitch's check box.
const GLITCH_PREFIX: &str = "glitch:";

/// Starts the id of a switch of the script machine.
const VM_PREFIX: &str = "vm:";

/// The switches of the script machine: each with its label and its help.
const VM_HELP: [(&str, &str, &str); 3] = [
   (
      "resume",
      "After a wait",
      "same_frame: the instruction after a wait runs in the frame the wait ends; next_frame: on the next frame (the \
       reference games' script engines)",
   ),
   (
      "random",
      "random(n)",
      "scaled: (r * n) >> 16; modulo: r % n, drawn even for n = 0 (the reference games)",
   ),
   (
      "vars",
      "Full-range u8 / u16",
      "saturate: variables stop at their range's ends; wrap: a u8 0..255 or u16 0..65535 overflows as the integer \
       type does (a narrower range still saturates)",
   ),
];

fn text_setting(project: &ScriptProject, key: &str) -> String {
   project
      .setting(key)
      .filter(|value| value.is_true())
      .map(plain)
      .unwrap_or_default()
}

/// The settings' controls.
pub fn elements(project: &ScriptProject) -> Vec<Element> {
   let line = |key: &str, label: &str, hint: &str, tip: &str| {
      Element::line(key, label, text_setting(project, key))
         .with_hint(hint)
         .with_tip(tip)
   };
   let number = |key: &str, missing: i64| project.setting(key).and_then(Json::as_integer).unwrap_or(missing);
   let games: Vec<String> = project.manifest.entries("games").iter().map(plain).collect();
   let mut elements = vec![
      Element::heading("build", "Build settings"),
      line(
         "game",
         "Game",
         "base",
         "The build variant: when game(...) blocks for it are compiled in",
      ),
      Element::line("games", "Games", games.join(", "))
         .with_hint("any")
         .with_tip("Comma-separated variants; when game(...) may name only these"),
      Element::number(
         "stack_depth",
         "Stack depth",
         number("stack_depth", NEW_STACK_DEPTH),
         1,
         MAX_STACK_DEPTH,
      )
      .with_tip("Call depth the VM gives scripts; deeper call chains are build errors"),
      line(
         "assets",
         "Assets",
         "not checked",
         "The game's asset manifest, relative to scripts.json: text: references are checked",
      ),
      line(
         "world",
         "World",
         "not checked",
         "The game's world.json, relative to scripts.json: map_scripts names are checked",
      ),
      Element::number(
         "object_base",
         "Object base",
         number("object_base", 0),
         0,
         MAX_OBJECT_BASE,
      )
      .with_tip("Local IDs count from this (an imported game's numbering: object_base)"),
      Element::check(
         "warn_unused",
         "Warn about unused flags and variables",
         project.setting("warn_unused") != Some(&Json::Bool(false)),
      ),
   ];
   let glitches: Vec<Element> = project
      .setting("glitches")
      .and_then(Json::as_object)
      .into_iter()
      .flatten()
      .map(|(id, on)| {
         Element::check(format!("{GLITCH_PREFIX}{id}"), id, on.is_true())
            .with_tip("when glitch(\"id\") blocks: checked compiles the glitch, unchecked the fix")
      })
      .collect();

   if !glitches.is_empty() {
      elements.push(Element::text("glitches", "Glitches"));
      elements.push(Element::group(Kind::Column, "glitch_list", glitches));
   }

   elements.push(Element::heading("machine", "Script VM"));
   elements.push(Element::note(
      "machine_note",
      "How the original game's script engine ran.",
   ));

   for (switch, options) in VM_OPTIONS {
      let chosen = project
         .setting("vm")
         .and_then(|vm| vm.text(switch))
         .unwrap_or(options[0].0);
      let help = VM_HELP.iter().find(|(name, ..)| *name == switch);
      let (label, tip) = help.map_or((switch, ""), |(_, label, tip)| (label, tip));
      elements.push(
         Element::choice(
            format!("{VM_PREFIX}{switch}"),
            label,
            chosen,
            options.map(|(word, _)| (word, word)),
         )
         .with_tip(tip),
      );
   }

   elements
}

/// The setting an element changes, and its new value (nothing: left out); nothing for any other element.
fn change(project: &ScriptProject, id: &str, input: &Input) -> Option<(&'static str, Option<Json>)> {
   let text = input.text().unwrap_or_default().trim();
   let number = |lowest_kept: i64| {
      input
         .number()
         .filter(|number| *number != lowest_kept)
         .map(Json::from)
   };

   if let Some(glitch) = id.strip_prefix(GLITCH_PREFIX) {
      let mut glitches = project.setting("glitches")?.clone();
      glitches.set(glitch, input.flag());
      return Some(("glitches", Some(glitches)));
   }

   if let Some(switch) = id.strip_prefix(VM_PREFIX) {
      let (_, options) = VM_OPTIONS.iter().find(|(name, _)| *name == switch)?;
      let mut switches = project.setting("vm").cloned().unwrap_or_else(|| Json::object([]));

      // The engine's own behavior is not written.
      if text == options[0].0 {
         switches.remove(switch);
      } else {
         switches.set(switch, text);
      }

      let is_empty = switches.as_object().is_none_or(|switches| switches.is_empty());
      return Some(("vm", (!is_empty).then_some(switches)));
   }

   let given = Some(text).filter(|text| !text.is_empty());
   let file = given.map(|text| {
      if is_absolute(text) {
         relative_to_folder(text.as_ref(), project.folder())
      } else {
         plain_path(text)
      }
   });
   Some(match id {
      "game" => ("game", given.map(Json::from)),
      "games" => {
         let games: Vec<&str> = text
            .split(',')
            .map(str::trim)
            .filter(|game| !game.is_empty())
            .collect();
         ("games", Some(Json::array(games)).filter(Json::is_true))
      }
      "stack_depth" => {
         // The usual depth is not written into a manifest that leaves it out.
         let usual = if project.setting("stack_depth").is_none() {
            NEW_STACK_DEPTH
         } else {
            0
         };
         ("stack_depth", Some(number(usual)?))
      }
      "assets" => ("assets", file.map(Json::from)),
      "world" => ("world", file.map(Json::from)),
      "object_base" => ("object_base", number(0)),
      "warn_unused" => ("warn_unused", (!input.flag()).then_some(Json::Bool(false))),
      _ => return None,
   })
}

/// Whether an element is one of the settings.
pub fn owns(id: &str) -> bool {
   let named = [
      "game",
      "games",
      "stack_depth",
      "assets",
      "world",
      "object_base",
      "warn_unused",
   ];
   named.contains(&id) || id.starts_with(GLITCH_PREFIX) || id.starts_with(VM_PREFIX)
}

/// Applies what the user did with one of the settings.
pub fn apply(project: &mut ScriptProject, id: &str, input: &Input) -> Outcome<()> {
   let Some((key, value)) = change(project, id, input) else {
      return Ok(());
   };
   let now = project.setting(key);
   // A default that is written out stays as it is written.
   let is_same = match key {
      "object_base" => {
         now.and_then(Json::as_integer).unwrap_or(0) == value.as_ref().and_then(Json::as_integer).unwrap_or(0)
      }
      "warn_unused" => (now != Some(&Json::Bool(false))) == value.is_none(),
      _ => now == value.as_ref(),
   };

   if is_same {
      return Ok(());
   }

   project.set_setting(key, value)
}
