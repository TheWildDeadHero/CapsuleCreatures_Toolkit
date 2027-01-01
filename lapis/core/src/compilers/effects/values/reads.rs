//! What a program reads: paths, their arguments and how each is read.

use super::*;

impl Compiler<'_> {
   /// A reference's subject and its field. An input's subject has its parts: `input.0`, `input.METHOD.ROLE`.
   pub(in super::super) fn split_path<'p>(&self, path: &'p str) -> (&'p str, &'p str) {
      let ends: Vec<usize> = path
         .match_indices('.')
         .map(|(at, _)| at)
         .chain([path.len()])
         .collect();
      let mut parts = 1;

      if ends.len() > 1 && &path[..ends[0]] == INPUT_SUBJECT {
         let is_qualified = ends.get(2).is_some_and(|&end| {
            let slot = &path[ends[0] + 1..end];
            self
               .catalog
               .entries("combine_slots")
               .iter()
               .any(|entry| entry.text("name") == Some(slot))
         });
         parts = if is_qualified { 3 } else { 2 };
      }

      let end = ends[parts - 1];
      (&path[..end], path.get(end + 1..).unwrap_or_default())
   }

   /// Notes a wrong argument of a reference.
   pub(in super::super) fn argument_error(&mut self, node: &Json, name: &str, need: &str) {
      self.error("ref-arg", node, format!("{} {need}", repr_text(name)));
   }

   /// Notes a reference nobody knows.
   fn unknown_reference(&mut self, node: &Json, path: &str) {
      self.error(
         "unknown-ref",
         node,
         format!("unknown reference {}", repr_text(path)),
      );
   }

   /// Understands a reference. Nothing after an error that leaves nothing to read.
   pub(in super::super) fn resolve(&mut self, node: &Json) -> Option<Resolved> {
      let path = node.text("ref").unwrap_or_default();
      let (head, field) = self.split_path(path);

      if field.is_empty() {
         let Some(found) = reference(&GLOBAL_REFS, path) else {
            self.unknown_reference(node, path);
            return None;
         };

         if self.context.is_point() && matches!(path, "dealt" | "owner") {
            self.pure_error(node, &format!("reading {path}"));
         }

         return Some(self.with_argument(found, SUBJECT_NONE, node));
      }

      let subject = match head {
         "move" => SUBJECT_MOVE,
         "field" if field == STEP_EFFECT_REF => {
            if self.context.hook != STEPS_HOOK {
               let message = "field.step_effect only in a steps handler (a step effect's run out of battle)";
               self.error("steps-context", node, message);
            }

            SUBJECT_NONE
         }
         "field" if matches!(field, COMBINE_METHOD_REF | COMBINE_INPUTS_REF) => {
            if self.context.hook != COMBINE_HOOK {
               self.combine_error(node, &format!("field.{field}"));
            }

            SUBJECT_NONE
         }
         "field" => SUBJECT_FIELD,
         "side" => {
            let Some(of) = node.text("of") else {
               self.argument_error(node, path, "needs side(subject)");
               return None;
            };
            self.subject(of, node) | SUBJECT_SIDE
         }
         _ => self.subject(head, node),
      };
      let Some(found) = reference(table_of(head), field) else {
         self.unknown_reference(node, path);
         return None;
      };
      let argument = node.text("arg");

      if found.has.is_some() {
         return self.test(found, subject, node);
      }

      if field == "role" {
         let Some(name) = argument else {
            self.argument_error(node, path, "needs a role name");
            return None;
         };
         let Some(&role) = self.catalog.roles.get(name) else {
            self.error("unknown-id", node, format!("unknown role {}", repr_text(name)));
            return None;
         };
         let how = Read::Role {
            role: role & BYTE_MASK,
            element: node.integer("index").unwrap_or_default(),
         };
         return Some(Resolved {
            how,
            reference: found,
            subject,
         });
      }

      if field == TRANSFORMS_WITH_REF {
         let Some(name) = argument.filter(|_| !node.has("index")) else {
            self.argument_error(node, path, "needs an item name");
            return None;
         };
         let item = self.lookup("items", name, node, "item", MAX_ID16);
         return Some(Resolved {
            how: Read::TransformsWith { item },
            reference: found,
            subject,
         });
      }

      Some(self.with_argument(found, subject, node))
   }

   /// A plain reference with the number of its argument.
   fn with_argument(&mut self, found: &'static Reference, subject: i64, node: &Json) -> Resolved {
      let argument = self.argument(found, node).unwrap_or_default();
      Resolved {
         how: Read::Get { argument },
         reference: found,
         subject,
      }
   }

   /// The number of a reference's argument; nothing when it has none or a wrong one.
   pub(super) fn argument(&mut self, found: &'static Reference, node: &Json) -> Option<i64> {
      let path = node.text("ref").unwrap_or_default();
      let given = node.given("arg");

      if node.has("index") {
         self.argument_error(node, path, "takes one argument");
      }

      let Some(list) = found.argument else {
         if given.is_some() {
            self.argument_error(node, path, "takes no argument");
         }

         return None;
      };
      let Some(given) = given else {
         self.argument_error(node, path, &format!("needs an argument ({list})"));
         return None;
      };

      if list == "index" {
         let slot = given
            .as_integer()
            .filter(|slot| (0..MAX_ACTION_ARGS).contains(slot));

         if slot.is_none() {
            let need = format!("takes a slot number 0-{}", MAX_ACTION_ARGS - 1);
            self.argument_error(node, path, &need);
         }

         return slot;
      }

      let Some(name) = given.as_text() else {
         self.argument_error(node, path, &format!("takes a name ({list})"));
         return None;
      };

      if list == COMBINE_ITEMS_LIST {
         return Some(self.item_slot(name, node));
      }

      let slots = match list {
         "counters" => &self.catalog.counters,
         "words" => &self.catalog.words,
         _ => {
            let what = list.trim_end_matches('s').replace('_', " ");
            return Some(self.lookup(list, name, node, &what, MAX_ID8));
         }
      };

      if let Some(&slot) = slots.get(name) {
         return Some(slot);
      }

      self.lookup("volatiles", name, node, "volatile", MAX_ID8);

      if self.catalog.lookup("volatiles", name).is_some() {
         let what = &list[..list.len() - 1];
         let need = format!("needs a volatile with a {what} ({} has none)", repr_text(name));
         self.argument_error(node, path, &need);
      }

      None
   }

   /// A test of a name: `holder.has(NAME)`.
   pub(super) fn test(&mut self, found: &'static Reference, subject: i64, node: &Json) -> Option<Resolved> {
      let Some(name) = node.text("arg") else {
         let path = node.text("ref").unwrap_or_default();
         self.argument_error(node, path, "needs a name");
         return None;
      };
      let (kind, list, what) = match found.has {
         Some(kind) if kind != BY_NAME => (kind, found.argument.unwrap_or_default(), kind.replace('_', " ")),
         _ => {
            let known = HAS_LOOKUP
               .iter()
               .find(|(_, list)| self.catalog.lookup(list, name).is_some());
            let Some((kind, list)) = known else {
               let message = format!("unknown volatile, tag or status {}", repr_text(name));
               self.error("unknown-id", node, message);
               return None;
            };
            (*kind, *list, kind.to_string())
         }
      };
      let how = Read::Has {
         kind: word_index(&HAS_KINDS, kind).unwrap_or_default(),
         id: self.lookup(list, name, node, &what, MAX_ID8),
      };
      Some(Resolved {
         how,
         reference: found,
         subject,
      })
   }

   /// Adds the read of a reference.
   pub(in super::super) fn emit_read(&mut self, read: &Resolved) {
      let subject = read.subject;

      match read.how {
         Read::Has { kind, id } => self.assembler.emit(Op::Has, &[kind, subject, id]),
         Read::Role { role, element } => {
            self.assembler.emit(Op::RoleGet, &[subject, role, element]);
         }
         Read::TransformsWith { item } => {
            self.assembler.push(item);
            self.assembler.emit(Op::TransformsWith, &[subject]);
         }
         Read::Get { argument } => {
            self.assembler.emit(Op::Get, &[read.code(), subject, argument]);
         }
      }
   }

   /// What a reference is, without a check of it.
   pub(in super::super) fn known_reference(&self, path: &str) -> Option<&'static Reference> {
      let (head, field) = self.split_path(path);

      if field.is_empty() {
         reference(&GLOBAL_REFS, path)
      } else {
         reference(table_of(head), field)
      }
   }
}
