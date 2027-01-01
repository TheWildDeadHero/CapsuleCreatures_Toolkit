//! `battle FILE pocket | item-field | item-logic | shop | holder | handler`: the bag, items, shops, and what holders
//! and other entries do at points.

use studio_core::battle::Kind;
use studio_core::battle::holders::{HOLDER_LISTS, NEW_CODE, PointHandler, handler_list};
use studio_core::battle::items::{POCKET_KEY, USE_KEY, hooks_needed};
use studio_core::battle::structure::pockets::{NEW_CAPACITY, POCKET_FIELDS};
use studio_core::json::{Json, plain, repr_text};
use studio_core::{Outcome, refuse};

use super::battle::{MOVES, check_moved, distance, edit_and_save, json_value, open, save_if_valid};
use crate::parser::{Arguments, Parser};

/// The word for no pocket.
const NO_POCKET: &str = "none";

/// The words that turn something on and off.
const SWITCH: [&str; 2] = ["on", "off"];

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   register_pockets(group);
   register_items(group);
   register_shops(group);
   register_holders(group);
   register_handlers(group);
}

fn register_pockets(group: &mut Parser) {
   let actions = group.command(
      "pocket",
      "the bag's pockets: list | add | remove | rename | move | set",
   );
   actions.commands_named("ACTION");
   actions
      .command("list", "every pocket and the budget")
      .run(list_pockets);
   let command = actions.command("add", "add a pocket");
   command.argument("name");
   command.argument("--label");
   command.argument("--capacity").whole().default(NEW_CAPACITY);
   command.argument("--at").whole();
   command.run(add_pocket);
   let command = actions.command("remove", "remove a pocket no item names");
   command.argument("name");
   let one = command.group(false);
   command
      .argument("--move-to")
      .metavar("POCKET")
      .within(one)
      .help("move its items to this pocket first");
   command
      .argument("--unpocket")
      .flag()
      .within(one)
      .help("take its items out of the bag first");
   command.run(remove_pocket);
   let command = actions.command("rename", "rename a pocket; its items follow");
   command.argument("old");
   command.argument("new");
   command.run(rename_pocket);
   let command = actions.command("move", "move a pocket up or down");
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(move_pocket);
   let command = actions.command("set", "a pocket's label, capacity, quantity_max or sort");
   command.argument("name");
   command.argument("field").choices(POCKET_FIELDS);
   command.argument("value");
   command.run(set_pocket);
}

fn register_items(group: &mut Parser) {
   let command = group.command(
      "item-field",
      "an item's bag and use fields (show, or set FIELD VALUE)",
   );
   command.argument("item");
   command.argument("field").optional();
   command.argument("value").optional();
   command.run(item_field);
   let command = group.command("item-logic", "an item's use handlers (use_field / use_battle)");
   command.argument("item");
   command
      .argument("--add")
      .metavar("HOOK")
      .help("add a stub handler for this use hook");
   command.run(item_logic);
}

fn register_shops(group: &mut Parser) {
   let actions = group.command("shop", "the shop lists: list | add | remove | rename | item");
   actions.commands_named("ACTION");
   actions
      .command("list", "every shop and what it sells")
      .run(list_shops);
   let command = actions.command("add", "add a shop");
   command.argument("name");
   command.run(add_shop);
   let command = actions.command("remove", "remove a shop");
   command.argument("name");
   command.run(remove_shop);
   let command = actions.command("rename", "rename a shop");
   command.argument("old");
   command.argument("new");
   command.run(rename_shop);
   let command = actions.command("item", "put an item on a shop's list or take it off");
   command.argument("shop");
   command.argument("action").choices(["add", "remove"]);
   command.argument("item");
   command.argument("--at").whole();
   command.run(shop_item);
}

fn register_holders(group: &mut Parser) {
   let actions = group.command("holder", "passives / items: list | announce");
   actions.argument("list").choices(HOLDER_LISTS.map(Kind::key));
   actions.commands_named("ACTION");
   actions
      .command("list", "names, announce flag, point handlers, uses")
      .run(list_holders);
   let command = actions.command(
      "announce",
      "whether the battle shows it when its logic announces it",
   );
   command.argument("name");
   command.argument("value").choices(SWITCH);
   command.run(announce);
}

fn register_handlers(group: &mut Parser) {
   let actions = group.command(
      "handler",
      "an entry's point handlers: list | add | set | remove | move (moves, volatiles, side conditions: their \
       .ceffect point members)",
   );
   actions
      .argument("list")
      .metavar("LIST")
      .help("a list whose entries hold point handlers (the engine's battle_compiler OWNER_SOURCES keys)");
   actions.argument("name");
   actions.commands_named("ACTION");
   actions
      .command("list", "the handlers, numbered")
      .run(list_handlers);
   let command = actions.command("add", "add a handler (default code: x1)");
   command.argument("point");
   command.argument("code").optional().default(NEW_CODE);
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command.run(add_handler);
   let command = actions.command("set", "change a handler's point and / or code");
   command.argument("index").whole();
   command.argument("--point");
   command.argument("--code");
   command.run(set_handler);
   let command = actions.command("remove", "remove a handler");
   command.argument("index").whole();
   command.run(remove_handler);
   let command = actions.command("move", "move a handler up or down");
   command.argument("index").whole();
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(move_handler);
}

fn list_pockets(given: &Arguments) -> Outcome<u8> {
   let lines = open(given)?.pocket_lines()?;
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn add_pocket(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let index = project.step("Add pocket", || {
      let (label, at) = (given.maybe("label"), given.maybe_whole("at"));
      project.add_pocket(name, label, given.whole("capacity"), at)
   })?;
   println!("added pocket {} at {index}", repr_text(name));
   save_if_valid(&project)
}

fn remove_pocket(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let to = given.maybe("move_to");
   edit_and_save(&project, "Remove pocket", || {
      if to.is_some_and(|to| !to.is_empty()) || given.flag("unpocket") {
         let count = project.move_pocket_items(name, to)?;
         let place = to.map_or("out of the bag".to_string(), |to| format!("to {to}"));
         println!("moved {count} item(s) {place}");
      }

      project.remove_pocket(name)
   })
}

fn rename_pocket(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let count = project.step("Rename pocket", || {
      project.rename_pocket(given.text("old"), given.text("new"))
   })?;
   println!("renamed; {count} item(s) updated");
   save_if_valid(&project)
}

fn move_pocket(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let is_moved = project.step("Move pocket", || project.move_pocket(name, distance(given)))?;
   check_moved(is_moved, name, given)?;
   save_if_valid(&project)
}

fn set_pocket(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let field = given.text("field");
   edit_and_save(&project, &format!("Pocket {field}"), || {
      project.set_pocket_field(given.text("name"), field, given.text("value").into())
   })
}

fn item_field(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let item = given.text("item");
   let Some(field) = given.maybe("field") else {
      let fields = project.item_fields(item)?;

      for (field, value) in &fields {
         let shown = if value.is_null() {
            NO_POCKET.to_string()
         } else {
            plain(value)
         };
         println!("{field}: {shown}");
      }

      let usage = fields.iter().find(|(field, _)| *field == USE_KEY);
      let usage = usage.and_then(|(_, usage)| usage.as_text()).unwrap_or_default();
      let hooks: Vec<String> = hooks_needed(usage)
         .iter()
         .map(|hook| format!("on {hook}"))
         .collect();
      println!(
         "needs: {}",
         if hooks.is_empty() {
            "no use logic".to_string()
         } else {
            hooks.join(", ")
         }
      );
      return Ok(0);
   };
   let Some(text) = given.maybe("value") else {
      refuse!("item-field {item} {field} needs a value");
   };
   let value = match json_value(text) {
      _ if field == POCKET_KEY && text == NO_POCKET => Json::Null,
      value if field == POCKET_KEY && !value.is_null() => plain(&value).into(),
      value => value,
   };
   edit_and_save(&project, &format!("Item {field}"), || {
      project.set_item_field(item, field, value)
   })
}

fn item_logic(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let item = given.text("item");

   if let Some(hook) = given.maybe("add").filter(|hook| !hook.is_empty()) {
      let label = "Add use logic";
      return edit_and_save(&project, label, || project.add_use_handler(item, hook, label));
   }

   for (hook, text) in project.use_logic(item)? {
      match text {
         Some(text) => println!("{hook}: \n{text}"),
         None => println!("{hook}: (none)"),
      }
   }

   Ok(0)
}

fn list_shops(given: &Arguments) -> Outcome<u8> {
   let shops = open(given)?.shops();

   for (index, shop) in shops.iter().enumerate() {
      let items = shop.items.join(", ");
      println!(
         "{index} {}: {}",
         shop.name,
         if items.is_empty() { "nothing" } else { &items }
      );
   }

   if shops.is_empty() {
      println!("(no shops)");
   }

   Ok(0)
}

fn add_shop(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Add shop", || project.add_shop(given.text("name")))
}

fn remove_shop(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Remove shop", || {
      project.remove_shop(given.text("name"))
   })
}

fn rename_shop(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Rename shop", || {
      project.rename_shop(given.text("old"), given.text("new"))
   })
}

fn shop_item(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (shop, item) = (given.text("shop"), given.text("item"));
   edit_and_save(&project, "Shop item", || match given.text("action") {
      "add" => project.add_shop_item(shop, item, given.maybe_whole("at")),
      _ => project.remove_shop_item(shop, item),
   })
}

fn list_holders(given: &Arguments) -> Outcome<u8> {
   let rows = open(given)?.holders(Kind::named(given.text("list"))?)?;
   rows.iter().for_each(|row| println!("{}", row.text()));
   Ok(0)
}

fn announce(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let kind = Kind::named(given.text("list"))?;
   edit_and_save(&project, "Announce", || {
      project.set_announced(kind, given.text("name"), given.text("value") == SWITCH[0])
   })
}

fn list_handlers(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let list = handler_list(given.text("list"))?;
   let handlers = project.point_handlers(list, given.text("name"))?;

   for (index, handler) in handlers.iter().enumerate() {
      println!("{index} point {} {}", handler.point, handler.code);
   }

   let points = project.point_choices(list).join(", ");
   println!(
      "points it may handle: {}",
      if points.is_empty() { "none" } else { &points }
   );
   Ok(0)
}

fn add_handler(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let list = handler_list(given.text("list"))?;
   let handler = PointHandler {
      point: given.text("point").to_string(),
      code: given.text("code").to_string(),
   };
   let choices = project.point_choices(list);
   let index = project.step("Add point handler", || {
      let at = given.maybe_whole("at");
      project.add_point_handler(list, given.text("name"), &handler, Some(&choices), at)
   })?;
   println!("added handler {index}");
   save_if_valid(&project)
}

fn set_handler(given: &Arguments) -> Outcome<u8> {
   let new = (given.maybe("point"), given.maybe("code"));

   if new == (None, None) {
      refuse!("give --point and / or --code");
   }

   let project = open(given)?;
   let list = handler_list(given.text("list"))?;
   let choices = project.point_choices(list);
   edit_and_save(&project, "Point handler", || {
      project.set_point_handler(
         list,
         given.text("name"),
         given.whole("index"),
         new,
         Some(&choices),
      )
   })
}

fn remove_handler(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let list = handler_list(given.text("list"))?;
   edit_and_save(&project, "Remove point handler", || {
      project.remove_point_handler(list, given.text("name"), given.whole("index"))
   })
}

fn move_handler(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let list = handler_list(given.text("list"))?;
   let is_moved = project.step("Move point handler", || {
      project.move_point_handler(list, given.text("name"), given.whole("index"), distance(given))
   })?;
   check_moved(is_moved, &format!("handler {}", given.whole("index")), given)?;
   save_if_valid(&project)
}
