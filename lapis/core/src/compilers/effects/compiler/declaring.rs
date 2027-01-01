//! The owners and the handlers they declare.

use super::*;

impl<'a> Compiler<'a> {
   /// Takes in an owner: its number, its tags and its handlers.
   pub(super) fn declare_owner(&mut self, node: &'a Json, seen: &mut HashSet<(&'a str, &'a str)>) {
      let (kind, name) = owner_key(node);
      let index = self.owners.len();
      let shown = repr_text(name);
      let label = format!("{kind} {}", quoted(name));
      self.context = Context {
         label: label.clone(),
         ..Context::default()
      };

      if !seen.insert((kind, name)) {
         self.error("duplicate-owner", node, format!("{kind} {shown} has logic twice"));
      }

      let mut id = 0;

      if let Some(list) = owner_list(kind) {
         match self.catalog.lookup(list, name) {
            Some(own) => id = own,
            None => {
               let message = format!("unknown {kind} {shown} (not in the structure's {list})");
               self.error("unknown-owner", node, message);
            }
         }
      } else if owner_kind_index(kind).is_none() {
         let message = format!("unknown owner kind {}", repr_text(kind));
         self.error("syntax", node, message);
      } else {
         id = self.owners.iter().filter(|owner| owner.kind == kind).count() as i64;
      }

      let mut tags = 0;

      for tag in node.entries("tags") {
         let tag = self.lookup("tags", tag.as_text().unwrap_or_default(), node, "tag", MAX_ID8);
         tags |= 1_i64.checked_shl(tag as u32).unwrap_or_default();
      }

      if node.entries("tags").len() as i64 > MAX_TAGS {
         let message = format!("an owner gives at most {MAX_TAGS} tags");
         self.error("too-many-tags", node, message);
      }

      let announces = node.get("announce").and_then(Json::as_bool).unwrap_or_default();
      self.owners.push(Owner {
         kind,
         name,
         id,
         tags: tags & U16_MAX,
         flags: if announces { OWNER_ANNOUNCES } else { 0 },
         handlers: Vec::new(),
      });
      let members = || {
         node
            .entries("handlers")
            .iter()
            .filter(|member| !is_comment(member))
      };

      for member in members() {
         let Some(sub) = member.text("sub") else {
            continue;
         };

         if self.subs.contains_key(&(index, sub)) {
            let message = format!("sub {} is defined twice", repr_text(sub));
            self.error("duplicate-sub", member, message);
            continue;
         }

         self.subs.insert((index, sub), self.programs.len());
         self.add_program(index, format!("{label} sub {sub}"), member, "", true);
      }

      for member in members().filter(|member| !member.has("sub")) {
         self.declare_handler(index, kind, &label, member);
      }
   }

   /// Adds a program without code yet.
   fn add_program(&mut self, owner: usize, label: String, node: &'a Json, hook: &'a str, is_sub: bool) {
      let kind = self.owners[owner].kind;
      let yields = (kind == "move" && YIELD_PHASES.contains(&hook))
         || (is_condition_kind(kind) && YIELD_HOOKS.contains(&hook));
      self.programs.push(Program {
         owner,
         label,
         node,
         is_sub,
         hook,
         code: Vec::new(),
         local_places: Vec::new(),
         own_locals: 0,
         first_local: 0,
         locals: 0,
         max_stack: 0,
         flags: 0,
         events: 0,
         yields,
      });
   }

   /// Takes in a handler: of a point, a hook or a move phase.
   fn declare_handler(&mut self, index: usize, kind: &str, label: &str, member: &'a Json) {
      if let Some(point) = member.text("point") {
         let Some(number) = self.catalog.points.get_index_of(point) else {
            let message = format!("unknown point {}", repr_text(point));
            self.error("unknown-point", member, message);
            return;
         };
         self.owners[index].handlers.push(Handler {
            hook: number as i64,
            flags: HANDLER_POINT,
            program: self.points.len() as i64,
         });
         self.points.push(PointProgram {
            label: format!("{label} point {point}"),
            point,
            owner: index,
            node: member,
            handler: PureHandler::default(),
         });
         return;
      }

      let (name, is_hook) = match member.text("on") {
         Some(name) => (name, true),
         None => (member.text("phase").unwrap_or_default(), false),
      };
      let is_per_foe = member
         .get(PER_FOE_WORD)
         .and_then(Json::as_bool)
         .unwrap_or_default();

      if member.has("phase") && kind != "move" {
         let message = format!("only moves have phases (`{name}`); write `on {name}`");
         self.error("phase-owner", member, message);
         return;
      }

      let number = hook_index(name);

      if is_hook {
         let Some(spec) = hook(name) else {
            let message = format!("unknown hook {}", repr_text(name));
            self.error("unknown-hook", member, message);
            return;
         };

         if kind == "move" {
            let phases = MOVE_PHASES.join(", ");
            let message = format!("moves use phases ({phases}), not `on {name}`");
            self.error("move-hook", member, message);
            return;
         }

         if !spec.owners.contains(&kind) {
            let message = format!("a {kind} cannot have `on {name}`");
            self.error("hook-owner", member, message);
            return;
         }

         if is_per_foe && !PER_FOE_HOOKS.contains(&name) {
            let message = format!("per_foe is a switch_in or try_switch handler's mark (not {name}'s)");
            self.error("per-foe", member, message);
            return;
         }
      }

      self.owners[index].handlers.push(Handler {
         hook: number.unwrap_or_default() as i64,
         flags: if is_per_foe { HANDLER_PER_FOE } else { 0 },
         program: self.programs.len() as i64,
      });
      let mark = if is_hook { "on " } else { "" };
      self.add_program(index, format!("{label} {mark}{name}"), member, name, false);
   }
}
