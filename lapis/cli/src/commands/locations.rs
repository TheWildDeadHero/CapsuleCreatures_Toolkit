//! `capsule-studio locations ...`: what the Locations tab does. A change is compiled before anything is saved.

use studio_core::compilers::event_compiler::TRANSITIONS;
use studio_core::json::{Json, repr_text};
use studio_core::map_contents::locations;
use studio_core::python_text::stripped;
use studio_core::worlds::{Severity, World};
use studio_core::{Outcome, refuse};

use super::common::{map_of, told_by, unless_left_out};
use super::world::{open, save_checked};
use crate::parser::{Arguments, Parser, whole_number};

/// Status of a command that went through.
const DONE: u8 = 0;

/// Status of a check that found errors.
const REFUSED: u8 = 1;

/// The options for a banner style: their fields, whether each is a number, and more help.
const STYLE_OPTIONS: [(&str, bool, &str); 7] = [
   ("frame", false, "; a 24x24 PNG, relative to the world file"),
   ("ink", false, COLOR_HINT),
   ("shadow", false, COLOR_HINT),
   ("fill", false, COLOR_HINT),
   ("border", false, COLOR_HINT),
   ("frames", true, "; how long it stays"),
   ("slide", true, "; frames to slide in"),
];
const COLOR_HINT: &str = "; #rrggbb";

/// Fields with their new values; nothing takes one off.
type Fields = Vec<(&'static str, Option<Json>)>;

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("locations", "Locations editor (extension studio.locations)");
   group.commands_named("ACTION");
   command(
      group,
      "show",
      "list the world's transition, banner styles and locations with their maps and previews",
      show,
   );
   command(
      group,
      "check",
      "report location problems; status 1 on errors",
      check,
   );
   command(
      group,
      "transition",
      "show or set the world's default warp transition ('-': fade)",
      transition,
   )
   .argument("name")
   .optional()
   .help(TRANSITIONS.join(", "));
   register_styles(group);
   register_locations(group);
   register_previews(group);
   let map = command(group, "map", "show or set a map's location ('-': none)", map);
   map.argument("map");
   map.argument("key").optional();
}

/// Adds a command about a world.
fn command<'p>(
   group: &'p mut Parser,
   name: &str,
   help: &str,
   action: impl Fn(&Arguments) -> Outcome<u8> + 'static,
) -> &'p mut Parser {
   let command = group.command(name, help);
   command.argument("world").help("world.json");
   command.run(told_by("locations", action));
   command
}

fn style_options(command: &mut Parser) {
   for (field, _, hint) in STYLE_OPTIONS {
      command
         .argument(&format!("--{field}"))
         .help(format!("{field} ('-' removes it{hint})"));
   }
}

fn register_styles(group: &mut Parser) {
   let add = command(group, "style-add", "add a banner style", |given| {
      let world = open(given)?;
      let name = given.text("name");
      let mut fields = style_fields(given)?;
      fields.retain(|(_, value)| value.is_some());
      locations::add_style(&world, name, &fields)?;
      save_checked(&world)?;
      tell_style(&world, name)
   });
   add.argument("name");
   style_options(add);
   let set = command(group, "style-set", "change a banner style", |given| {
      let world = open(given)?;
      let name = given.text("name");
      let new = given.maybe("rename").filter(|new| !new.is_empty());
      world.file().step("Change banner style", || {
         locations::set_style(&world, name, &style_fields(given)?)?;

         match new {
            Some(new) => world.file().edit("Rename banner style", |world| {
               locations::rename_style(world, name, new)
            }),
            None => Ok(()),
         }
      })?;
      save_checked(&world)?;
      tell_style(&world, new.unwrap_or(name))
   });
   set.argument("name");
   set.argument("--rename").help("new name (locations follow)");
   style_options(set);
   command(
      group,
      "style-remove",
      "remove a banner style no location uses",
      |given| {
         let name = given.text("name");
         let world = open(given)?;
         world.file().edit("Remove banner style", |world| {
            locations::remove_style(world, name)
         })?;
         save_checked(&world)?;
         println!("removed banner style {name}");
         Ok(DONE)
      },
   )
   .argument("name");
}

fn register_locations(group: &mut Parser) {
   let add = command(group, "add", "add a location", |given| {
      let world = open(given)?;
      let key = given.text("key");
      world.file().edit("Add location", |world| {
         locations::add(world, key, given.text("name"), given.maybe("banner"))
      })?;
      save_checked(&world)?;
      tell_location(&world, key)
   });
   add.argument("key");
   add.argument("--name").required().help("the banner's text");
   add.argument("--banner").help("banner style");
   let set = command(
      group,
      "set",
      "change a location's banner text or style",
      |given| {
         let world = open(given)?;
         let key = given.text("key");
         let banner = given.maybe("banner").map(unless_left_out);
         world.file().edit("Change location", |world| {
            locations::set(world, key, given.maybe("name"), banner)
         })?;
         save_checked(&world)?;
         tell_location(&world, key)
      },
   );
   set.argument("key");
   set.argument("--name").help("the banner's text");
   set.argument("--banner").help("banner style ('-': no banner)");
   let rename = command(group, "rename", "rename a location (its maps follow)", |given| {
      let world = open(given)?;
      let (key, new) = (given.text("key"), given.text("new"));
      let maps = locations::maps_of(&world, key);
      locations::rename(&world, key, new)?;
      save_checked(&world)?;
      let follow = match maps.is_empty() {
         true => String::new(),
         false => format!(" (maps {} follow)", maps.join(", ")),
      };
      println!("location {key} is now {new}{follow}");
      Ok(DONE)
   });
   rename.argument("key");
   rename.argument("new");
   command(
      group,
      "remove",
      "remove a location (its maps are in none)",
      |given| {
         let world = open(given)?;
         let key = given.text("key");
         let maps = locations::remove(&world, key)?;
         save_checked(&world)?;
         let left = match maps.is_empty() {
            true => String::new(),
            false => format!("; maps {} are in none now", maps.join(", ")),
         };
         println!("removed location {key}{left}");
         Ok(DONE)
      },
   )
   .argument("key");
}

fn register_previews(group: &mut Parser) {
   let preview = command(
      group,
      "preview",
      "show or set when a location's preview shows ('-' removes the preview)",
      preview,
   );
   preview.argument("key");
   preview.argument("show").optional().help("always, first or -");
   let add = command(
      group,
      "preview-add",
      "add a preview sequence (the last whose conditions hold plays)",
      add_preview,
   );
   add.argument("key");
   add.argument("sequence").help("capsule.sequence/1 file");
   add.argument("--when").help("encounter conditions, c1,c2");
   add.argument("--show").choices(locations::PREVIEW_RULES);
   let set = command(group, "preview-set", "change a preview sequence", |given| {
      let world = open(given)?;
      let (key, index) = (given.text("key"), given.whole("index"));
      let when = given.maybe("when").map(conditions_of);
      locations::set_sequence(&world, key, index, given.maybe("sequence"), when.as_deref())?;
      save_checked(&world)?;
      tell_preview(&world, key, index as usize)
   });
   set.argument("key");
   set.argument("index").whole();
   set.argument("--sequence");
   set.argument("--when")
      .help("encounter conditions, c1,c2 ('-': none)");
   let remove = command(group, "preview-remove", "remove a preview sequence", |given| {
      let world = open(given)?;
      let (key, index) = (given.text("key"), given.whole("index"));
      world.file().edit("Remove preview sequence", |world| {
         locations::remove_sequence(world, key, index)
      })?;
      save_checked(&world)?;
      println!("location {key}: removed preview {index}");
      Ok(DONE)
   });
   remove.argument("key");
   remove.argument("index").whole();
}

// -- reading arguments ------------------------------------------------------------------------------------------------

/// The style fields given; "-" takes one off.
fn style_fields(given: &Arguments) -> Outcome<Fields> {
   let mut fields = Fields::new();

   for (field, is_number, _) in STYLE_OPTIONS {
      let Some(text) = given.maybe(field) else {
         continue;
      };
      let value = match unless_left_out(text) {
         None => None,
         Some(text) if is_number => match whole_number(text) {
            Some(number) => Some(number.into()),
            None => refuse!("--{field} needs a number, got {}", repr_text(text)),
         },
         Some(text) => Some(text.into()),
      };
      fields.push((field, value));
   }

   Ok(fields)
}

/// Conditions from "c1,c2"; "-": none.
fn conditions_of(text: &str) -> Vec<String> {
   let names = unless_left_out(text).unwrap_or_default().split(',').map(stripped);
   names
      .filter(|name| !name.is_empty())
      .map(str::to_string)
      .collect()
}

// -- commands ---------------------------------------------------------------------------------------------------------

fn tell_style(world: &World, name: &str) -> Outcome<u8> {
   let world = world.file().data();
   let style = locations::style(&world, name).unwrap_or(&Json::Null);
   println!("banner style {name}: {}", locations::describe_style(style));
   Ok(DONE)
}

fn tell_location(world: &World, key: &str) -> Outcome<u8> {
   let world = world.file().data();
   println!(
      "location {key}: {}",
      locations::describe(locations::location(&world, key)?)
   );
   Ok(DONE)
}

fn tell_preview(world: &World, key: &str, index: usize) -> Outcome<u8> {
   let world = world.file().data();
   let entry = locations::sequences(&world, key)
      .get(index)
      .unwrap_or(&Json::Null);
   println!(
      "location {key} preview {index}: {}",
      locations::describe_entry(entry)
   );
   Ok(DONE)
}

fn show(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let data = world.file().data();
   println!("transition: {}", locations::transition(&data));

   for (name, style) in locations::styles(&data) {
      println!("banner style {name}: {}", locations::describe_style(style));
   }

   for (key, location) in locations::locations(&data) {
      let maps = locations::maps_of(&world, key);
      let maps = match maps.is_empty() {
         true => "none".to_string(),
         false => maps.join(", "),
      };
      println!("location {key}: {}; maps: {maps}", locations::describe(location));
      locations::location(&data, key)?;

      for (index, entry) in locations::sequences(&data, key).iter().enumerate() {
         println!("  preview {index}: {}", locations::describe_entry(entry));
      }
   }

   let mut outside = Vec::new();

   for map in world.map_names() {
      if locations::of_map(&world.map(&map)?.data()).is_none() {
         outside.push(map);
      }
   }

   if !outside.is_empty() {
      println!("maps in no location: {}", outside.join(", "));
   }

   Ok(DONE)
}

fn check(given: &Arguments) -> Outcome<u8> {
   let found = locations::diagnostics(&open(given)?, None)?;

   for finding in &found {
      println!("{}: {}", finding.severity.text(), finding.message);
   }

   if found.iter().any(|finding| finding.severity == Severity::Error) {
      return Ok(REFUSED);
   }

   println!("locations compile");
   Ok(DONE)
}

fn transition(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;

   if let Some(name) = given.maybe("name") {
      world.file().edit("Set transition", |world| {
         locations::set_transition(world, unless_left_out(name))
      })?;
      save_checked(&world)?;
   }

   println!("transition: {}", locations::transition(&world.file().data()));
   Ok(DONE)
}

fn preview(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let key = given.text("key");

   if let Some(shows) = given.maybe("show") {
      world.file().edit("Change preview", |world| {
         locations::set_preview(world, key, unless_left_out(shows))
      })?;
      save_checked(&world)?;
   }

   tell_location(&world, key)
}

fn add_preview(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let key = given.text("key");
   let when = given.maybe("when").map(conditions_of).unwrap_or_default();
   let index = world.file().step("Add preview sequence", || {
      let index = locations::add_sequence(&world, key, given.text("sequence"), &when)?;

      if let Some(shows) = given.maybe("show") {
         world.file().edit("Change preview", |world| {
            locations::set_preview(world, key, Some(shows))
         })?;
      }

      Ok(index)
   })?;
   save_checked(&world)?;
   tell_preview(&world, key, index)
}

fn map(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let name = given.text("map");
   let document = map_of(&world, name)?;

   if let Some(key) = given.maybe("key") {
      locations::set_of_map(&world, name, unless_left_out(key))?;
      save_checked(&world)?;
   }

   println!(
      "{name}: location {}",
      locations::of_map(&document.data()).unwrap_or("(none)")
   );
   Ok(DONE)
}
