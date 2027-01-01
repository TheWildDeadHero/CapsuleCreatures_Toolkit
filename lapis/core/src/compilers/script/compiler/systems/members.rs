//! The statements whose operands a nursery, a contact list or a combination of the battle says.

use super::*;

impl Compiler<'_> {
   pub(super) fn nursery(
      &mut self,
      out: &mut Emitter,
      place: &Place,
      kind: &Word,
      operand: Option<&Operand>,
      nursery: Option<&str>,
   ) {
      let nurseries = self
         .battle()
         .map_or(Vec::new(), |battle| battle.eggs.nurseries.clone());
      let word = kind.text.as_str();

      if word != NICKNAME_KIND && nurseries.is_empty() {
         self.error(
            place,
            format!("nursery {word}: the battle manifest's structure has no nursery"),
         );
      }

      let index = nursery.map(|name| {
         self.index_of(
            &nurseries,
            name,
            place,
            |known| {
               format!(
                  "nursery {word} {NURSERY_IN_WORD} {name}: not a nursery of the battle manifest's structure ({known})"
               )
            },
            "none",
         )
      });

      out.op("Nursery");
      out.u8(i64::from(kind.index) | if index.is_some() { NAMES_NURSERY } else { 0 });

      if let Some(index) = index {
         out.u8(index);
      }

      self.emit_maybe(out, operand);
   }

   /// The number of the contact list or the call method a statement names.
   pub(super) fn contact(&mut self, kind: &str, name: &str, place: &Place) -> i64 {
      let calls = self
         .battle()
         .map(|battle| battle.calls.clone())
         .unwrap_or_default();
      let is_method = CONTACT_METHOD_KINDS.contains(&kind);
      let names: Vec<String> = if is_method {
         calls.methods.iter().map(|method| method.name.clone()).collect()
      } else {
         calls.lists
      };
      let what = if is_method { "call method" } else { "contact list" };
      let index = self.index_of(
         &names,
         name,
         place,
         |known| {
            let name = repr_text(name);
            format!("contact {kind}: {name} is not a {what} of the battle manifest's structure ({known})")
         },
         "none: the manifest needs its battle with calls",
      );

      if let Some(method) = calls
         .methods
         .iter()
         .find(|method| is_method && method.name == name)
      {
         if method.is_incoming && kind == "call" {
            self.error(
               place,
               format!("contact {kind} {name}: its contacts call the player (direction incoming)"),
            );
         }

         if !method.is_incoming && INCOMING_KINDS.contains(&kind) {
            self.error(
               place,
               format!("contact {kind} {name}: the player calls with it (direction outgoing)"),
            );
         }
      }

      index
   }

   pub(super) fn combine(
      &mut self,
      out: &mut Emitter,
      place: &Place,
      (kind, name): (&Word, &str),
      members: &[Operand],
      chosen: Option<&Operand>,
   ) {
      let methods = self
         .battle()
         .map_or(Vec::new(), |battle| battle.combine_methods.clone());
      let names: Vec<&String> = methods.iter().map(|method| &method.name).collect();
      let index = self.index_of(
         &names,
         name,
         place,
         |known| {
            let name = repr_text(name);
            format!(
               "combine: {name} is not a combination method of the battle manifest's structure ({known})"
            )
         },
         "none: the manifest needs its battle with combine_methods",
      );
      let method = methods.iter().find(|method| method.name == name);
      let word = kind.text.as_str();
      let takes_members = word != "open";

      if let Some(method) = method {
         if takes_members && !(method.fewest..=method.most).contains(&members.len()) {
            self.error(
               place,
               format!(
                  "combine {word} {name}: {} members (the method takes {} to {})",
                  members.len(),
                  method.fewest,
                  method.most
               ),
            );
         }

         if word == "run" && chosen.is_some() && !method.offers {
            self.error(
               place,
               format!(
                  "combine run {name} at: the method does not let the player pick its result (result_chooser)"
               ),
            );
         }
      }

      if members.len() > MAX_MEMBERS {
         self.error(place, format!("combine: at most {MAX_MEMBERS} members"));
      }

      out.op("Combine");
      out.u8(i64::from(kind.index));
      out.u8(index);

      if takes_members {
         self.combine_members(out, place, (word, name), method, members, chosen.is_some());
         self.emit_maybe(out, chosen);
      }
   }

   fn combine_members(
      &mut self,
      out: &mut Emitter,
      place: &Place,
      (word, name): (&str, &str),
      method: Option<&CombineMethod>,
      members: &[Operand],
      has_choice: bool,
   ) {
      let items: &[bool] = method.map_or(&[], |method| &method.items);
      let is_item = |i: usize| items.get(i).copied().unwrap_or(false);
      let boxes = members
         .iter()
         .enumerate()
         .filter(|(_, member)| matches!(member.value, Value::BoxSlot(_)))
         .fold(0, |mask, (i, _)| mask | 1i64.checked_shl(i as u32).unwrap_or(0));
      out.u8(
         members.len() as i64
            | if items.contains(&true) { HAS_ITEMS } else { 0 }
            | if has_choice { HAS_CHOICE } else { 0 }
            | if boxes != 0 { HAS_BOXES } else { 0 },
      );

      if boxes != 0 {
         out.u8(boxes);

         if method.is_some_and(|method| !method.from_boxes) {
            self.error(
               place,
               format!(
                  "combine {word} {name}: box: the method takes nothing out of the storage boxes (from_boxes)"
               ),
            );
         }
      }

      for (i, member) in members.iter().enumerate() {
         if let Value::BoxSlot(slot) = &member.value {
            if is_item(i) {
               self.error(
                  place,
                  format!("combine {word} {name}: input {i} is an item, not a storage slot"),
               );
            }

            self.emit_operand(out, slot);
            continue;
         }

         if matches!(member.value, Value::Item(_)) && !items.is_empty() && !is_item(i) {
            self.error(
               place,
               format!("combine {word} {name}: input {i} is a party member, not an item"),
            );
         }

         self.emit_item(out, member, word, place);
      }
   }
}
