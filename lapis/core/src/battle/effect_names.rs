//! The names effect logic takes from the battle's lists, and renames that follow them.

use super::effect_owners::{handler_code, point_handler};
use super::effect_sources::{owner_name, write_source};
use super::project::BattleProject;
use super::renames::{records_of, shown_name};
use crate::compilers::battle::context::{CONTEXT_KEY, LISTS as CONTEXT_LISTS, TIMES_OF_DAY};
use crate::compilers::battle::pipelines::OwnerList;
use crate::compilers::effects::hooks::owner_list;
use crate::compilers::effects::primitives::{Argument, primitive};
use crate::compilers::effects::references::{
   BATTLER_REFS, FIELD_REFS, GLOBAL_REFS, HAS_LOOKUP, MOVE_REFS, Reference, SIDE_REFS, VALUE_KINDS, reference,
};
use crate::compilers::effects::{COMPARISONS, POSITION};
use crate::error::Outcome;
use crate::json::{self, Json};

/// Between an owner and a line in a place.
const LINE_LABEL: &str = " line ";

/// Ends the label of an edit that follows another.
const FOLLOW_LABEL: &str = " (logic)";

/// The arguments whose bare names are of one kind, by statement and argument.
const EXPECTED_ARGUMENTS: [(&str, &str, &str); 4] = [
   ("set_item", "item", "item"),
   ("set_passive", "passive", "passive"),
   ("use_move", "move", "move"),
   ("set_types", "types", "type"),
];

/// The functions whose value is one of their arguments.
const PASS_THROUGH_CALLS: [&str; 4] = ["min", "max", "clamp", "pick"];

/// The lists that are the numbers of volatile statuses.
const VOLATILE_NUMBERS: [&str; 2] = ["counters", "words"];

/// The list of the volatile statuses.
const VOLATILES: &str = "volatiles";

/// The argument that is a number, not a name.
const INDEX_ARGUMENT: &str = "index";

/// The test that looks a name up in several lists.
const ANY_TEST: &str = "?";

/// The keys of the statements inside a statement.
const BODIES: [&str; 3] = ["body", "then", "else"];

/// A name met in effect logic.
pub struct NameUse<'a> {
   /// The list it is from; nothing when that cannot be told.
   pub list: Option<&'static str>,
   /// The name.
   pub name: &'a str,
   /// Where it is.
   pub place: &'a str,
}

/// Goes through the logic of an owner and shows every name; what the visitor gives back takes its place.
struct NameWalker<'a> {
   /// Whether a list has a name.
   has_name: &'a dyn Fn(&str, &str) -> bool,
   /// Where the owner is: a line of it comes behind, when there is one.
   owner: String,
   has_lines: bool,
   visit: &'a mut dyn FnMut(NameUse<'_>) -> Option<String>,
   /// The variables of the handler.
   locals: Vec<String>,
}

/// The reference of a node, when it is one.
fn reference_of(node: &Json) -> Option<&'static Reference> {
   let name = json::plain(node.get("ref")?);
   let Some((subject, rest)) = name.split_once('.') else {
      return reference(&GLOBAL_REFS, &name);
   };
   let table: &'static [Reference] = match subject {
      "move" => &MOVE_REFS,
      "field" => &FIELD_REFS,
      "side" => &SIDE_REFS,
      _ => &BATTLER_REFS,
   };
   reference(table, rest)
}

/// The kind of an expression's value, when that shows without compiling it.
fn static_kind(node: &Json) -> Option<&'static str> {
   if node.has("ref") {
      return reference_of(node).map(|reference| reference.kind);
   }

   let passes = node
      .text("call")
      .is_some_and(|name| PASS_THROUGH_CALLS.contains(&name));
   node
      .entries("args")
      .first()
      .filter(|_| passes)
      .and_then(static_kind)
}

/// The list of the names of a kind.
fn list_of_kind(kind: Option<&str>) -> Option<&'static str> {
   let (_, list) = VALUE_KINDS.iter().find(|(own, _)| Some(*own) == kind)?;
   Some(list)
}

impl NameWalker<'_> {
   /// A node's line, or that of what it is in.
   fn line_of(&self, node: &Json, around: Option<i64>) -> Option<i64> {
      let own = node.entries(POSITION).first().and_then(Json::as_integer);
      own.or(around)
   }

   fn name(&mut self, list: Option<&'static str>, value: Option<&mut Json>, line: Option<i64>) {
      let place = match line {
         Some(line) if self.has_lines => format!("{}{LINE_LABEL}{line}", self.owner),
         _ if self.has_lines => String::new(),
         _ => self.owner.clone(),
      };
      let new = value.as_ref().and_then(|value| {
         (self.visit)(NameUse {
            list,
            name: value.as_text()?,
            place: &place,
         })
      });

      if let (Some(value), Some(new)) = (value, new) {
         *value = new.into();
      }
   }

   fn owner(&mut self, node: &mut Json) {
      let line = self.line_of(node, None);
      let list = owner_list(owner_name(node).0);
      self.name(
         list,
         node.get_mut("owner").and_then(|owner| owner.get_mut("name")),
         line,
      );

      for tag in node.list_mut("tags").into_iter().flatten() {
         self.name(Some("tags"), Some(tag), line);
      }

      let handlers = node.list_mut("handlers").into_iter().flatten();

      for handler in handlers.filter(|handler| handler.text("stmt") != Some("comment")) {
         self.handler(handler);
      }
   }

   fn handler(&mut self, node: &mut Json) {
      let line = self.line_of(node, None);
      self.locals.clear();
      self.declare(node.get("body"));
      self.name(Some("points"), node.get_mut("point"), line);
      self.expression(node.get_mut("when"), line, None);
      self.block(node.get_mut("body"), line);
   }

   /// Notes the variables some statements make.
   fn declare(&mut self, body: Option<&Json>) {
      for statement in body.and_then(Json::as_array).into_iter().flatten() {
         let key = match statement.text("stmt") {
            Some("let") => Some("name"),
            Some("for") => Some("var"),
            Some("ask") => Some("into"),
            _ => None,
         };
         let name = key.and_then(|key| statement.text(key));
         self.locals.extend(name.map(str::to_string));
         BODIES.iter().for_each(|key| self.declare(statement.get(key)));
      }
   }

   fn expression(&mut self, node: Option<&mut Json>, line: Option<i64>, expected: Option<&'static str>) {
      let Some(node) = node.filter(|node| node.as_object().is_some()) else {
         return;
      };
      let line = self.line_of(node, line);

      if node.has("name") {
         self.bare_name(node, line, expected);
      } else if node.has("ref") {
         self.reference(node, line);
      } else if let Some(operator) = node.text("op") {
         let compares = COMPARISONS.contains(&operator);

         match node.list_mut("args").map(Vec::as_mut_slice) {
            Some([left, right]) if compares => {
               let kinds = (static_kind(right), static_kind(left));
               self.expression(Some(left), line, kinds.0);
               self.expression(Some(right), line, kinds.1);
            }
            arguments => {
               for argument in arguments.into_iter().flatten() {
                  self.expression(Some(argument), line, None);
               }
            }
         }
      } else if let Some(function) = node.text("call") {
         let expected = expected.filter(|_| PASS_THROUGH_CALLS.contains(&function));

         for argument in node.list_mut("args").into_iter().flatten() {
            self.expression(Some(argument), line, expected);
         }
      }
   }

   fn bare_name(&mut self, node: &mut Json, line: Option<i64>, expected: Option<&'static str>) {
      let name = node.text("name").unwrap_or_default().to_string();

      if self.locals.contains(&name) {
         return;
      }

      let list = list_of_kind(expected).or_else(|| {
         let mut having = VALUE_KINDS
            .iter()
            .filter(|(_, list)| (self.has_name)(list, &name));
         let first = having.next().map(|(_, list)| *list);
         first.filter(|_| having.next().is_none())
      });
      self.name(list, node.get_mut("name"), line);
   }

   fn reference(&mut self, node: &mut Json, line: Option<i64>) {
      let (Some(reference), Some(argument)) = (reference_of(node), node.text("arg")) else {
         return;
      };
      let list = if reference.has == Some(ANY_TEST) {
         let having = HAS_LOOKUP
            .iter()
            .find(|(_, list)| (self.has_name)(list, argument));
         having.map(|(_, list)| *list)
      } else {
         match reference.argument {
            Some(list) if VOLATILE_NUMBERS.contains(&list) => Some(VOLATILES),
            Some(INDEX_ARGUMENT) | None => return,
            list => list,
         }
      };
      self.name(list, node.get_mut("arg"), line);
   }

   fn block(&mut self, body: Option<&mut Json>, line: Option<i64>) {
      let statements = body.and_then(Json::as_array_mut).into_iter().flatten();

      for statement in statements.filter(|statement| statement.as_object().is_some()) {
         let line = self.line_of(statement, line);
         self.statement(statement, line);
      }
   }

   fn statement(&mut self, node: &mut Json, line: Option<i64>) {
      let word = node.text("stmt").unwrap_or_default().to_string();
      let (expressions, bodies): (&[&str], &[&str]) = match word.as_str() {
         "let" => (&["value"], &[]),
         "assign" => {
            let kind = node.get("target").and_then(static_kind);
            self.expression(node.get_mut("target"), line, None);
            self.expression(node.get_mut("value"), line, kind);
            return;
         }
         "if" => (&["cond"], &["then", "else"]),
         "chance" => (&["n", "m"], &["body", "else"]),
         "repeat" => (&["count"], &["body"]),
         "for" => (&[], &["body"]),
         _ => return self.primitive(&word, node, line),
      };

      for key in expressions {
         self.expression(node.get_mut(key), line, None);
      }

      for key in bodies {
         self.block(node.get_mut(key), line);
      }
   }

   fn primitive(&mut self, word: &str, node: &mut Json, line: Option<i64>) {
      for (key, argument) in primitive(word).into_iter().flatten() {
         let expected = EXPECTED_ARGUMENTS
            .iter()
            .find(|(statement, own, _)| *statement == word && own == key)
            .map(|(.., kind)| *kind);

         match argument {
            Argument::Id(list) | Argument::OptionalId(list) | Argument::KeywordId(_, list) => {
               self.name(Some(list), node.get_mut(key), line);
            }
            Argument::Expression | Argument::OptionalExpression | Argument::Keyword(_) => {
               self.expression(node.get_mut(key), line, expected);
            }
            Argument::Expressions => {
               for part in node.list_mut(key).into_iter().flatten() {
                  self.expression(Some(part), line, expected);
               }
            }
            _ => {}
         }
      }
   }
}

impl BattleProject {
   /// The names of a list effect logic's bare names can be from.
   pub fn logic_names(&self, list: &str) -> Vec<String> {
      let texts = |value: Option<&Json>| {
         let entries = value.and_then(Json::as_array).into_iter().flatten();
         entries.map(json::plain).collect::<Vec<_>>()
      };

      if !CONTEXT_LISTS.contains(&list) {
         let entries = self.list(list);
         let name = |entry: &Json| entry.as_text().or(entry.text("name")).map(str::to_string);
         return entries.iter().filter_map(name).collect();
      }

      let context = self.value(CONTEXT_KEY);

      if list != TIMES_OF_DAY || context.as_ref().is_some_and(|context| context.has(list)) {
         return texts(context.as_ref().and_then(|context| context.get(list)));
      }

      let transformation = self.value("transformation");
      let values = transformation
         .as_ref()
         .map_or(&[][..], |own| own.entries("context_values"));
      let periods = values
         .iter()
         .find(|value| value.text("name") == Some("time_of_day") && value.list("values").is_some());
      texts(periods.and_then(|periods| periods.get("values")))
   }

   /// The places in effect logic that take a name from some lists. With a new name they are changed too, and the
   /// game's scenarios follow, inside a step of the battle.
   pub fn logic_references(
      &self,
      lists: &[&str],
      name: &str,
      new: Option<&str>,
      label: &str,
   ) -> Outcome<Vec<String>> {
      let known: Vec<(&str, Vec<String>)> = VALUE_KINDS
         .iter()
         .chain(&HAS_LOOKUP)
         .map(|(_, list)| (*list, self.logic_names(list)))
         .collect();
      let has_name = |list: &str, name: &str| {
         let own = known.iter().find(|(own, _)| *own == list);
         own.is_some_and(|(_, names)| names.iter().any(|own| own == name))
      };
      let mut found = Vec::new();
      let mut parsed = Vec::new();

      for owners in OwnerList::ALL {
         if !self.list(owners.key()).iter().any(|entry| entry.has("handlers")) {
            continue;
         }

         let mut data = self.part_of(owners.key()).data().clone();
         let mut is_changed = false;

         for entry in records_of(&mut data, owners.key()).filter(|entry| entry.text("name").is_some()) {
            let owner = shown_name(entry);

            for handler in records_of(entry, "handlers") {
               let (Some(point), Some(code)) = (handler.text("point"), handler.text("code")) else {
                  continue;
               };
               let place = format!("{} {owner} (point {point} handler)", owners.kind());
               let member = point_handler(owners.kind(), &owner, point, code).ok();
               let Some(mut member) = member else {
                  continue;
               };
               let mut is_renamed = false;
               let mut visit = |own: NameUse<'_>| {
                  let is_meant = own.name == name && own.list.is_some_and(|list| lists.contains(&list));

                  if is_meant {
                     found.push(own.place.to_string());
                  }

                  let new = new.filter(|_| is_meant).map(str::to_string);
                  is_renamed |= new.is_some();
                  new
               };
               NameWalker {
                  has_name: &has_name,
                  owner: place,
                  has_lines: false,
                  visit: &mut visit,
                  locals: Vec::new(),
               }
               .handler(&mut member);

               if is_renamed {
                  if let Some(point) = member
                     .get("point")
                     .filter(|own| Some(*own) != handler.get("point"))
                  {
                     handler.set("point", point.clone());
                  }

                  handler.set("code", handler_code(&member)?);
                  is_changed = true;
               }
            }
         }

         if is_changed {
            self.amend(owners.key(), |own| *own = data);
         }
      }

      for mut source in self.parsed_sources()? {
         let mut changed = Vec::new();

         for (index, (owner, _)) in source.owners.iter_mut().enumerate() {
            let (kind, own_name) = owner_name(owner);
            let place = format!("{}: {kind} {own_name}", source.relative);
            let mut visit = |own: NameUse<'_>| {
               let is_meant = own.name == name && own.list.is_some_and(|list| lists.contains(&list));

               if !is_meant {
                  return None;
               }

               found.push(own.place.to_string());

               if new.is_some() && changed.last() != Some(&index) {
                  changed.push(index);
               }

               new.map(str::to_string)
            };
            NameWalker {
               has_name: &has_name,
               owner: place,
               has_lines: true,
               visit: &mut visit,
               locals: Vec::new(),
            }
            .owner(owner);
         }

         parsed.push((source, changed));
      }

      for (source, changed) in parsed.iter().filter(|(_, changed)| !changed.is_empty()) {
         let text = source.with_owners_rewritten(|index| changed.contains(&index))?;
         write_source(&source.document, &text, &format!("{label}{FOLLOW_LABEL}"))?;
      }

      if let Some(new) = new {
         for list in lists {
            self.follow_in_scenarios(list, name, new, label)?;
         }
      }

      Ok(found)
   }
}
