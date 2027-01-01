//! `battle FILE calls`: the contact lists and the call methods.

use studio_core::battle::structure::calls::{
   ARRIVES_KEY, CAPACITY_KEY, CallKind, LIST_FIELDS, METHOD_FIELDS, NEW_CAPACITY, OUT_OF_FIELDS,
};
use studio_core::compilers::battle::call::{CALL_PARTS, EVENTS};
use studio_core::compilers::battle::call_preview::Call;
use studio_core::compilers::battle::growth::as_whole;
use studio_core::json::{Json, repr_text};
use studio_core::{Outcome, refuse};

use super::battle::{MOVES, distance, edit_and_save, open, save_if_valid};
use crate::parser::{Arguments, Parser};

/// The level of a creature in a preview.
const PREVIEW_LEVEL: &str = "10";

/// What starts the names of the game's own values.
const GAME_PREFIXES: [&str; 2] = ["flag.", "var."];

/// The actions on a method's changes, with what each takes after the method's name.
const CHANGES: [(&str, &[&str]); 3] = [
   ("add", &["MOMENT", "ROLE", "VALUE"]),
   ("set", &["INDEX", "VALUE"]),
   ("remove", &["INDEX"]),
];

/// The kinds of entries by the word their actions end with.
const KINDS: [(&str, CallKind); 2] = [("list", CallKind::Lists), ("method", CallKind::Methods)];

/// Adds the command to the battle's group.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "calls",
      "contact lists and call methods: show | add-list | add-method | remove-... | rename-... | move-... | set-... | \
       change | script | preview",
   );
   actions.commands_named("ACTION");
   actions
      .command("show", "the lists, the methods and the events' scripts")
      .run(|given| {
         let lines = open(given)?.call_lines()?;
         lines.iter().for_each(|line| println!("{line}"));
         Ok(0)
      });

   let command = actions.command("add-list", "one more contact list");
   command.argument("name");
   command
      .argument("--capacity")
      .whole()
      .default(NEW_CAPACITY.to_string())
      .help("the contacts it holds");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Add contact list", || {
         project.add_contact_list(given.text("name"), given.whole("capacity"))
      })
   });

   let command = actions.command("add-method", "one more call method");
   command.argument("name");
   command
      .argument("--list")
      .dest("list_name")
      .metavar("LIST")
      .help("the list it reaches (default: the first)");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Add call method", || {
         project.add_call_method(given.text("name"), given.maybe("list_name"))
      })
   });

   for (word, kind) in KINDS {
      register_kind(actions, word, kind);
   }

   let command = actions.command(
      "change",
      "what a method's calls write: add NAME MOMENT ROLE VALUE | set NAME INDEX VALUE | remove NAME INDEX",
   );
   command.argument("action").choices(CHANGES.map(|(word, _)| word));
   command.argument("name");
   command.argument("values").some();
   command.run(change);

   let command = actions.command("script", "the script an event starts");
   command.argument("event").choices(EVENTS);
   command
      .argument("script")
      .optional()
      .help("the script (left out: none)");
   command.run(|given| {
      let project = open(given)?;
      let event = given.text("event");
      edit_and_save(&project, &format!("Calls {event} script"), || {
         project.set_call_script(event, given.maybe("script"))
      })
   });

   register_preview(actions);
}

fn register_kind(actions: &mut Parser, word: &str, kind: CallKind) {
   let what = kind.word();
   let command = actions.command(&format!("remove-{word}"), format!("remove a {what}"));
   command.argument("name");
   command.run(move |given| {
      let project = open(given)?;
      edit_and_save(&project, &format!("Remove {what}"), || {
         project.remove_call_entry(kind, given.text("name"))
      })
   });

   let command = actions.command(
      &format!("rename-{word}"),
      format!("rename a {what} (the game's scripts follow)"),
   );
   command.argument("old");
   command.argument("new");
   command.run(move |given| rename(given, kind));

   let command = actions.command(&format!("move-{word}"), format!("move a {what} up or down"));
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(move |given| {
      let project = open(given)?;
      edit_and_save(&project, &format!("Move {what}"), || {
         project.move_call_entry(kind, given.text("name"), distance(given))
      })
   });

   let command = actions.command(&format!("set-{word}"), format!("a value of a {what}"));
   command.argument("name");
   let key = command.argument("key");

   match kind {
      CallKind::Lists => key.choices(LIST_FIELDS),
      CallKind::Methods => key.choices(METHOD_FIELDS),
   };

   command.argument("value");
   command.run(move |given| set(given, kind));
}

fn register_preview(actions: &mut Parser) {
   let command = actions.command("preview", "a call before any draw");
   command.argument("name").help("the method");
   command.argument("species").help("the contact's species");
   command.argument("--level").whole().default(PREVIEW_LEVEL);
   command
      .argument("--role")
      .repeats()
      .metavar("ROLE=N")
      .help("a custom role of the contact");
   command
      .argument("--caller")
      .metavar("SPECIES")
      .help("the party member that calls");
   command.argument("--caller-level").whole().default(PREVIEW_LEVEL);
   command
      .argument("--read")
      .repeats()
      .metavar("WORD=N")
      .help("another value the expressions read");
   command.run(preview);
}

fn whole(text: &str, what: &str) -> Outcome<i64> {
   match as_whole(&text.into()) {
      Ok(number) => Ok(number),
      Err(_) => refuse!("{what}: a whole number (got {})", repr_text(text)),
   }
}

/// The values of `NAME=N` arguments.
fn values(given: &[String]) -> Outcome<Vec<(String, i64)>> {
   let value = |text: &String| {
      let (name, value) = text.split_once('=').unwrap_or((text, ""));
      Ok((name.to_string(), whole(value, name)?))
   };
   given.iter().map(value).collect()
}

fn rename(given: &Arguments, kind: CallKind) -> Outcome<u8> {
   let project = open(given)?;
   let (old, new) = (given.text("old"), given.text("new"));
   let status = edit_and_save(&project, &format!("Rename {}", kind.word()), || {
      project.rename_call_entry(kind, old, new)
   })?;

   if status == 0 {
      let places = project.follow_call_entry_in_scripts(kind, old, new)?;
      places.iter().for_each(|place| println!("{place}"));
   }

   Ok(status)
}

fn set(given: &Arguments, kind: CallKind) -> Outcome<u8> {
   let project = open(given)?;
   let (name, key, text) = (given.text("name"), given.text("key"), given.text("value"));
   let is_number = key == CAPACITY_KEY || OUT_OF_FIELDS.iter().any(|(own, _)| *own == key);
   let value: Json = if is_number {
      whole(text, key)?.into()
   } else if key == ARRIVES_KEY {
      match text {
         "on" => true.into(),
         "off" => false.into(),
         _ => refuse!("{key}: on or off (got {})", repr_text(text)),
      }
   } else {
      text.into()
   };
   edit_and_save(&project, &format!("{} {key}", kind.word()), || match kind {
      CallKind::Lists => project.set_contact_list(name, key, &value),
      CallKind::Methods => project.set_call_method(name, key, &value),
   })
}

fn change(given: &Arguments) -> Outcome<u8> {
   let (action, name) = (given.text("action"), given.text("name"));
   let values = given.list("values");
   let words = CHANGES.iter().find(|(word, _)| *word == action);
   let words = words.map(|(_, words)| *words).unwrap_or_default();

   if values.len() != words.len() {
      refuse!("change {action} NAME {}", words.join(" "));
   }

   let project = open(given)?;
   let index = || whole(&values[0], words[0]);
   project.step(&format!("Call change {action}"), || match action {
      "add" => project.add_call_change(name, &values[0], &values[1], &values[2]),
      "set" => project.set_call_change(name, index()?, &values[1]),
      _ => project.remove_call_change(name, index()?),
   })?;
   save_if_valid(&project)
}

fn preview(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   project.call_entry(CallKind::Methods, name)?;
   let mut call = Call::default();
   let mut context = Json::object([]);

   for (name, value) in values(&given.list("read"))? {
      if GAME_PREFIXES.iter().any(|prefix| name.starts_with(prefix)) {
         call.game.insert(name, value);
      } else if CALL_PARTS.contains(&name.as_str()) {
         call.parts.insert(name, value);
      } else {
         context.set(&name, value);
      }
   }

   call.context = context;
   call.caller = given
      .maybe("caller")
      .map(|species| project.test_contact(species, given.whole("caller_level"), &[]));
   let roles = values(&given.list("role"))?;
   call.callee = project.test_contact(given.text("species"), given.whole("level"), &roles);
   println!("{}", project.preview_call(name, &call)?.text());
   Ok(0)
}
