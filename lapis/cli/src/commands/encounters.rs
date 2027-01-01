//! `capsule-studio encounters ...`: what the Encounters tab and the Encounters brush do. A table is given with
//! `--map NAME` and its index, or with `--shared` and its name. A change is compiled before anything is saved.

use studio_core::documents::DocumentRef;
use studio_core::json::{Json, plain, repr_text};
use studio_core::map_contents::encounters::{
   self, DEFAULT_RATE, EntryFields, Kind, MAX_SLOTS, TRIGGERS, TableChange, Vehicles, slot_cells, table,
   tables,
};
use studio_core::worlds::map_cells::{is_painted, set_attribute};
use studio_core::worlds::{AttributeField, Cell, CellArea, Severity, World};
use studio_core::{Outcome, refuse};

use super::common::{names, told_by};
use super::world::open;
use crate::parser::{Arguments, Parser, whole_number};

/// Status of a command that went through.
const DONE: u8 = 0;

/// Status of a check that found errors.
const REFUSED: u8 = 1;

/// The word that takes something away.
const REMOVE: &str = "-";

/// The word for every movement mode.
const EVERY: &str = "all";

/// The slot that takes encounters off cells.
const OFF: &str = "off";

/// The directions an entry moves in.
const DIRECTIONS: [&str; 2] = ["up", "down"];

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("encounters", "Encounter editor (extension studio.encounters)");
   group.commands_named("ACTION");
   let show_command = command(
      group,
      "show",
      "list the world's encounter settings and every map's tables with their shares",
      show,
   );
   show_command.argument("--map").help("only this map");
   show_command
      .argument("--when")
      .metavar("CONDITIONS")
      .help("active conditions for the shares (a,b)");
   command(
      group,
      "check",
      "report encounter problems (and the compile error); status 1 on errors",
      check,
   )
   .argument("--map")
   .help("only this map");
   command(
      group,
      "battle",
      "name the battle manifest species come from (- removes it)",
      set_battle,
   )
   .argument("path")
   .help("relative to the world file");
   register_methods(group);
   register_following(group);
   command(
      group,
      "condition-add",
      "add a condition name (one bit)",
      add_condition,
   )
   .argument("name");
   register_tables(group);
   register_entries(group);
   let area = command(
      group,
      "area",
      "make a rectangle of painted cells encounter cells in a slot (off: no encounters)",
      paint,
   );
   area.argument("map");
   area.argument("slot").help("0-15 or off");

   for corner in ["x", "y", "x2", "y2"] {
      area.argument(corner).whole();
   }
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
   command.run(told_by("encounters", action));
   command
}

fn register_methods(group: &mut Parser) {
   let add = command(group, "method-add", "add an encounter method", add_method);
   add.argument("name");
   add.argument("--trigger").choices(TRIGGERS).default(TRIGGERS[0]);
   add.argument("--vehicles")
      .help("step methods: vehicle classes (a,b; default every class)");
   let set = command(
      group,
      "method-set",
      "change a method's trigger or vehicle classes",
      set_method,
   );
   set.argument("name");
   set.argument("--trigger").choices(TRIGGERS);
   set.argument("--vehicles").help("vehicle classes (a,b), or all");
}

/// The commands that rename and remove what files name.
fn register_following(group: &mut Parser) {
   let kinds = [
      (Kind::Method, "method"),
      (Kind::Condition, "condition"),
      (Kind::Shared, "shared table"),
   ];

   for (kind, label) in kinds {
      let rename = command(
         group,
         &format!("{}-rename", kind.text()),
         &format!("rename a {label} everywhere it is used"),
         move |given| {
            let world = open(given)?;
            let count = encounters::rename(&world, kind, given.text("old"), given.text("new"))?;
            save(&world)?;
            println!("{count} file(s) changed");
            Ok(DONE)
         },
      );
      rename.argument("old");
      rename.argument("new");
      let remove = command(
         group,
         &format!("{}-remove", kind.text()),
         &format!("remove a {label} (refused while it is used)"),
         move |given| {
            let world = open(given)?;
            encounters::remove(&world, kind, given.text("name"))?;
            save(&world)
         },
      );
      remove.argument("name");
   }
}

fn register_tables(group: &mut Parser) {
   let add = command(
      group,
      "table-add",
      "add a table to a map (creates its encounter file)",
      add_table,
   );
   add.argument("map");
   add.argument("slot").whole();
   add.argument("method");
   add.argument("--rate")
      .help("trigger odds, e.g. \"1/10\" or \"12.5%\"");
   add.argument("--label");
   add.argument("--shared-table")
      .metavar("NAME")
      .help("use this shared table");
   let set = command(
      group,
      "table-set",
      "change a map table's slot, method, rate (- drops an override) or label",
      set_table,
   );
   map_table_arguments(set);
   set.argument("--slot").whole();
   set.argument("--method");
   set.argument("--rate");
   set.argument("--label");
   map_table_arguments(command(group, "table-remove", "remove a map table", |given| {
      change_table(given, "Remove table", encounters::remove_table)?;
      Ok(DONE)
   }));
   let link = command(group, "link", "make a map table use a shared table", link_shared);
   map_table_arguments(link);
   link.argument("name");
   map_table_arguments(command(
      group,
      "unlink",
      "copy the shared table a map table uses into it",
      |given| {
         let world = open(given)?;
         let (document, index) = target(&world, given)?;
         encounters::unlink_shared(&world, &document, index)?;
         save(&world)
      },
   ));
   let add = command(
      group,
      "shared-add",
      "add a shared table (creates the shared file)",
      add_shared,
   );
   add.argument("name");
   add.argument("--rate");
   let set = command(group, "shared-set", "change a shared table's rate", |given| {
      let world = open(given)?;
      let (document, index) = shared_target(&world, given)?;
      let rate = rate_of(given.text("rate"));
      document.edit("Shared table", |file| {
         encounters::set_shared_rate(file, index, rate)
      })?;
      save(&world)
   });
   set.argument("table");
   set.argument("rate");
}

fn map_table_arguments(command: &mut Parser) {
   command.argument("--map").required();
   command.argument("table");
}

/// The arguments that give any table.
fn table_arguments(command: &mut Parser) {
   command.argument("--map").help("map name");
   command.argument("--shared").flag().help("the shared tables file");
   command
      .argument("table")
      .help("table index (--map) or shared table name (--shared)");
}

fn register_entries(group: &mut Parser) {
   let add = command(group, "entry-add", "add an entry", |given| {
      let entry = change_table(given, "Add entry", |file, index| {
         let modifiers = given.maybe("modifiers").filter(|text| !text.is_empty());
         let mut fields = entry_fields(given, modifiers)?;
         fields.weight = fields.weight.or(Some(1));
         encounters::add_entry(file, index, &fields)
      })?;
      println!("entry {entry}");
      Ok(DONE)
   });
   table_arguments(add);
   add.argument("species");
   add.argument("levels").help("5 or 3-5");
   add.argument("--weight").whole().default(1);
   add.argument("--requires");
   add.argument("--excludes");
   add.argument("--modifiers").help("e.g. \"rain x0, night x2\"");
   let set = command(group, "entry-set", "change an entry (lists: - clears)", |given| {
      change_table(given, "Entry", |file, index| {
         let fields = entry_fields(given, given.maybe("modifiers"))?;
         encounters::set_entry(file, index, given.whole("entry"), &fields)
      })?;
      Ok(DONE)
   });
   table_arguments(set);
   set.argument("entry").whole();
   set.argument("--species");
   set.argument("--levels");
   set.argument("--weight").whole();
   set.argument("--requires");
   set.argument("--excludes");
   set.argument("--modifiers");
   let remove = command(group, "entry-remove", "remove an entry", |given| {
      change_table(given, "Remove entry", |file, index| {
         encounters::remove_entry(file, index, given.whole("entry"))
      })?;
      Ok(DONE)
   });
   table_arguments(remove);
   remove.argument("entry").whole();
   let shift = command(group, "entry-move", "move an entry up or down", |given| {
      let by = if given.text("direction") == DIRECTIONS[0] {
         -1
      } else {
         1
      };
      let world = open(given)?;
      let (document, index) = target(&world, given)?;
      let place = document.edit("Move entry", |file| {
         encounters::move_entry(file, index, given.whole("entry"), by)
      })?;
      println!("entry {place}");
      save(&world)
   });
   table_arguments(shift);
   shift.argument("entry").whole();
   shift.argument("direction").choices(DIRECTIONS);
}

/// Compiles the world, then saves what changed.
fn save(world: &World) -> Outcome<u8> {
   world.validate()?;
   world.save_all()?;
   Ok(DONE)
}

// -- which table ------------------------------------------------------------------------------------------------------

/// The file and the index of the table a command gives.
fn target(world: &World, given: &Arguments) -> Outcome<(DocumentRef, i64)> {
   let map = given.maybe("map");

   if given.flag("shared") == map.is_some() {
      refuse!("give --map NAME or --shared");
   }

   let Some(map) = map else {
      return shared_target(world, given);
   };
   check_map(world, map)?;
   let Some(document) = encounters::map_document(world, map)? else {
      refuse!("map {map} has no encounter file yet (table-add creates it)");
   };

   match whole_number(given.text("table")) {
      Some(index) => Ok((document, index)),
      None => refuse!(
         "tables of a map are given by index, got {}",
         repr_text(given.text("table"))
      ),
   }
}

/// The file of shared tables and the index of the one a command names.
fn shared_target(world: &World, given: &Arguments) -> Outcome<(DocumentRef, i64)> {
   let Some(document) = encounters::shared_document(world)? else {
      refuse!("the world has no shared tables file (shared-add creates it)");
   };
   let name = given.text("table");
   let names: Vec<String> = tables(&document.data())
      .iter()
      .map(|table| table.get("name").map(plain).unwrap_or_default())
      .collect();

   match names.iter().position(|own| own == name) {
      Some(index) => Ok((document, index as i64)),
      None => {
         let known = if names.is_empty() {
            "none".to_string()
         } else {
            names.join(", ")
         };
         refuse!("no shared table {} (there are: {known})", repr_text(name));
      }
   }
}

fn check_map(world: &World, map: &str) -> Outcome<()> {
   if world.map_names().iter().any(|own| own == map) {
      Ok(())
   } else {
      refuse!("the world has no map {}", repr_text(map));
   }
}

/// Changes the table a command gives, and saves.
fn change_table<T>(
   given: &Arguments,
   label: &str,
   change: impl FnOnce(&mut Json, i64) -> Outcome<T>,
) -> Outcome<T> {
   let world = open(given)?;
   let (document, index) = target(&world, given)?;
   let result = document.edit(label, |file| change(file, index))?;
   save(&world)?;
   Ok(result)
}

/// A rate as it is stored: a whole number, or a text the engine reads.
fn rate_of(text: &str) -> Json {
   whole_number(text).map_or(text.into(), Json::from)
}

// -- reading ----------------------------------------------------------------------------------------------------------

fn show(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let data = world.file().data().clone();
   let (species, level_max) = encounters::species(&world)?;
   let battle = data
      .get("battle")
      .filter(|battle| battle.is_true())
      .map_or("(none)".to_string(), plain);
   println!(
      "battle: {battle} ({} species, levels up to {level_max})",
      species.len()
   );

   for method in encounters::methods(&data) {
      let vehicles: Vec<String> = method.entries("vehicles").iter().map(plain).collect();
      let vehicles = if vehicles.is_empty() {
         String::new()
      } else {
         format!(", vehicles {}", vehicles.join(", "))
      };
      let (name, trigger) = (value(&method, "name"), encounters::trigger_of(&method));
      println!("method {name}: {trigger}{vehicles}");
   }

   let conditions = encounters::conditions(&data);
   println!(
      "conditions: {}",
      if conditions.is_empty() {
         "(none)".to_string()
      } else {
         conditions.join(", ")
      }
   );
   let only = given.maybe("map").filter(|map| !map.is_empty());
   let maps = only.map_or_else(|| world.map_names(), |map| vec![map.to_string()]);
   let active = given.maybe("when").map(names).unwrap_or_default();

   for map in maps {
      show_map(&world, &map, &active)?;
   }

   if let Some(shared) = encounters::shared_document(&world)?.filter(|_| only.is_none()) {
      println!("shared tables ({}):", file_name(&shared));

      for table in tables(&shared.data()) {
         println!(
            "  {}: rate {}, {} entries",
            value(table, "name"),
            encounters::format_rate(table.get("rate")),
            encounters::entry_count(table)
         );
         show_entries(&world, table, &active)?;
      }
   }

   Ok(DONE)
}

/// What a key holds, as Python prints it.
fn value(from: &Json, key: &str) -> String {
   plain(from.get(key).unwrap_or(&Json::Null))
}

fn file_name(document: &DocumentRef) -> String {
   let name = document.path().file_name().unwrap_or_default();
   name.to_string_lossy().into_owned()
}

fn show_map(world: &World, map: &str, active: &[String]) -> Outcome<()> {
   let document = encounters::map_document(world, map)?;
   let cells = slot_cells(&world.map(map)?.data());
   let counts: Vec<String> = cells
      .iter()
      .map(|(slot, cells)| format!("{slot}: {}", cells.len()))
      .collect();
   let counts = if counts.is_empty() {
      String::new()
   } else {
      format!(", encounter cells per slot: {}", counts.join(", "))
   };
   let file = document
      .as_ref()
      .map_or("no encounter file".to_string(), file_name);
   println!("map {map}: {file}{counts}");
   let Some(document) = document else {
      return Ok(());
   };

   for (index, table) in tables(&document.data()).iter().enumerate() {
      let (rate, entries) = encounters::rolled_with(world, table)?;
      let shared = if table.has("table") {
         format!(" -> shared {}", value(table, "table"))
      } else {
         String::new()
      };
      println!(
         "  [{index}] slot {} {} {} rate {}{shared}, {} entries",
         value(table, "slot"),
         value(table, "method"),
         repr_text(&encounters::label(table)),
         encounters::format_rate(rate.as_ref()),
         entries.len()
      );
      show_entries(world, table, active)?;
   }

   Ok(())
}

fn show_entries(world: &World, table: &Json, active: &[String]) -> Outcome<()> {
   for (index, share) in encounters::shares(world, table, active)?.iter().enumerate() {
      let entry = &share.entry;
      let levels = match entry.list("levels").map(Vec::as_slice) {
         Some([lowest, highest, ..]) => format!("{}-{}", plain(lowest), plain(highest)),
         _ => value(entry, "levels"),
      };
      let list = |key: &str| -> Option<String> {
         let names: Vec<String> = entry.entries(key).iter().map(plain).collect();
         (!names.is_empty()).then(|| names.join(","))
      };
      let modifiers = Some(encounters::format_modifiers(entry.entries("modifiers")));
      let notes = [
         list("requires").map(|names| format!("needs {names}")),
         list("excludes").map(|names| format!("not {names}")),
         modifiers.filter(|text| !text.is_empty()),
      ];
      let notes: Vec<String> = notes.into_iter().flatten().collect();
      let notes = if notes.is_empty() {
         String::new()
      } else {
         format!(" ({})", notes.join("; "))
      };
      println!(
         "      {index}: {} L{levels} weight {} -> {:.1}%{notes}",
         value(entry, "species"),
         value(entry, "weight"),
         share.part * 100.0
      );
   }

   Ok(())
}

fn check(given: &Arguments) -> Outcome<u8> {
   let found = encounters::diagnostics(&open(given)?, given.maybe("map").filter(|map| !map.is_empty()))?;

   for finding in &found {
      let at = finding
         .at
         .map_or(String::new(), |at| format!(" at {},{}", at.x, at.y));
      println!("{}: {}{at}", finding.severity.text(), finding.message);
   }

   if found.is_empty() {
      println!("ok: no encounter problems");
   }

   let has_errors = found.iter().any(|finding| finding.severity == Severity::Error);
   Ok(if has_errors { REFUSED } else { DONE })
}

// -- the world's settings ---------------------------------------------------------------------------------------------

/// Changes the world's settings, and saves.
fn change_world(
   given: &Arguments,
   label: &str,
   change: impl FnOnce(&mut Json) -> Outcome<()>,
) -> Outcome<u8> {
   let world = open(given)?;
   world.file().edit(label, change)?;
   save(&world)
}

fn set_battle(given: &Arguments) -> Outcome<u8> {
   change_world(given, "Battle data", |world| {
      let path = given.maybe("path").filter(|path| *path != REMOVE);
      encounters::set_battle(world, path);
      Ok(())
   })
}

fn add_method(given: &Arguments) -> Outcome<u8> {
   change_world(given, "Add method", |world| {
      let vehicles = given.maybe("vehicles").map(names);
      encounters::add_method(
         world,
         given.text("name"),
         given.text("trigger"),
         vehicles.as_deref(),
      )
   })
}

fn set_method(given: &Arguments) -> Outcome<u8> {
   change_world(given, "Method", |world| {
      let named = given.maybe("vehicles").map(names).unwrap_or_default();
      let vehicles = match given.maybe("vehicles") {
         None => Vehicles::Same,
         Some(EVERY) => Vehicles::All,
         Some(_) => Vehicles::Named(&named),
      };
      encounters::set_method(world, given.text("name"), given.maybe("trigger"), vehicles)
   })
}

fn add_condition(given: &Arguments) -> Outcome<u8> {
   change_world(given, "Add condition", |world| {
      encounters::add_condition(world, given.text("name"))
   })
}

// -- tables and entries -----------------------------------------------------------------------------------------------

fn add_table(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   check_map(&world, given.text("map"))?;
   let methods = encounters::method_names(&world.file().data());

   if !methods.iter().any(|method| method == given.text("method")) {
      refuse!(
         "no method {} (the world's: {})",
         repr_text(given.text("method")),
         methods.join(", ")
      );
   }

   let document = encounters::map_document_or_new(&world, given.text("map"))?;
   let shared = given.maybe("shared_table");
   let has_own_rate = shared.is_none_or(str::is_empty);
   let rate = given
      .maybe("rate")
      .map(rate_of)
      .or(has_own_rate.then(|| DEFAULT_RATE.into()));
   let index = document.edit("Add table", |file| {
      encounters::add_table(
         file,
         given.whole("slot"),
         given.text("method"),
         rate,
         given.maybe("label"),
         shared,
      )
   })?;
   save(&world)?;
   println!("table {index}");
   Ok(DONE)
}

fn set_table(given: &Arguments) -> Outcome<u8> {
   let rate = given
      .maybe("rate")
      .map(|rate| (rate != REMOVE).then(|| rate_of(rate)));
   let change = TableChange {
      slot: given.maybe_whole("slot"),
      method: given.maybe("method").map(str::to_string),
      rate,
      label: given.maybe("label").map(str::to_string),
   };
   change_table(given, "Table", |file, index| {
      encounters::set_table(file, index, &change)
   })?;
   Ok(DONE)
}

fn link_shared(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let (document, index) = target(&world, given)?;
   let name = given.text("name");

   if encounters::find_shared(&world, Some(&name.into()))?.is_none() {
      refuse!("no shared table {}", repr_text(name));
   }

   document.edit("Use shared table", |file| {
      table(file, index)?;
      encounters::link_shared(file, index, name)
   })?;
   save(&world)
}

fn add_shared(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let document = encounters::shared_document_or_new(&world)?;
   let rate = given.maybe("rate").map(rate_of).filter(Json::is_true);
   document.edit("Add shared table", |file| {
      encounters::add_shared(file, given.text("name"), rate.unwrap_or(DEFAULT_RATE.into()))
   })?;
   save(&world)
}

/// "3" or "3-5" as a level or a pair.
fn levels(text: &str) -> Outcome<Json> {
   let read = || match text.split_once('-') {
      Some((lowest, highest)) => Some(Json::array([whole_number(lowest)?, whole_number(highest)?])),
      None => whole_number(text).map(Json::from),
   };

   match read() {
      Some(levels) => Ok(levels),
      None => refuse!("levels look like 5 or 3-5, got {}", repr_text(text)),
   }
}

/// What a command gives of an entry.
fn entry_fields(given: &Arguments, modifiers: Option<&str>) -> Outcome<EntryFields> {
   let modifiers = modifiers.map(encounters::parse_modifiers).transpose()?;
   Ok(EntryFields {
      species: given.maybe("species").map(str::to_string),
      levels: given.maybe("levels").map(levels).transpose()?,
      weight: given.maybe_whole("weight"),
      requires: given.maybe("requires").map(names),
      excludes: given.maybe("excludes").map(names),
      modifiers,
   })
}

// -- painting ---------------------------------------------------------------------------------------------------------

/// What the Encounters brush does, on a rectangle.
fn paint(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   check_map(&world, given.text("map"))?;
   let document = world.map(given.text("map"))?;
   let is_off = given.text("slot") == OFF;
   let slot = if is_off {
      Some(0)
   } else {
      whole_number(given.text("slot"))
   };
   let Some(slot) = slot.filter(|slot| (0..MAX_SLOTS).contains(slot)) else {
      refuse!("slots are 0-15 (or off)");
   };
   let corner = |x: &str, y: &str| Cell::new(given.whole(x) as i32, given.whole(y) as i32);
   let area = CellArea::between(corner("x", "y"), corner("x2", "y2"));
   let count = document.edit("Encounters", |map| {
      let mut count = 0;

      for cell in area.cells() {
         if is_painted(map, cell) {
            set_attribute(map, cell, AttributeField::Encounter, i64::from(!is_off))?;
            set_attribute(map, cell, AttributeField::Slot, slot)?;
            count += 1;
         }
      }

      Ok(count)
   })?;
   save(&world)?;
   println!("{count} cells");
   Ok(DONE)
}
