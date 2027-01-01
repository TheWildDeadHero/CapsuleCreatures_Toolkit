//! The statements the game's own code answers: doors, weather, props, menus, names, sounds and the like.

use super::{Compiler, Script, names_or};
use crate::compilers::field_placeholders::BindingKind;
use crate::compilers::script::diagnostics::Place;
use crate::compilers::script::emitter::Emitter;
use crate::compilers::script::tree::{Action, Menu, NameSource, Operand, Statement, Text, TextSource, Value};
use crate::json::repr_text;

/// The highest value of a byte.
const MAX_BYTE: i64 = 0xFF;

/// The highest number of a goods list's item.
const MAX_ITEM: i64 = 0xFFFF;

impl Compiler<'_> {
   /// Writes a statement the game's ports answer.
   pub(super) fn port_statement(&mut self, out: &mut Emitter, statement: &Statement, script: &mut Script) {
      let place = &statement.place;

      match &statement.action {
         Action::Lock(all) => {
            out.op("Lock");
            out.u8(self.lock_kind(*all));
         }
         Action::Release(all) => {
            out.op("Release");
            out.u8(self.lock_kind(*all));
         }
         Action::WaitMessage => {
            out.op("WaitMessage");
            script.waits = true;
         }
         Action::WaitState => {
            out.op("WaitState");
            script.waits = true;
         }
         Action::Remove(object) => {
            self.check_map_object("remove", object, place);
            out.op("ObjectRemove");
            self.emit_operand(out, object);
         }
         Action::Visible { object, on } => {
            self.check_object(object, place, false);

            if object.is_object("camera") {
               self.error(place, "visible takes a map object or the player");
            }

            out.op("ObjectVisible");
            self.emit_operand(out, object);
            out.u8(i64::from(*on));
         }
         Action::SetTemplate {
            object,
            kind,
            operands,
         } => {
            self.check_map_object("set_template", object, place);
            out.op("ObjectTemplate");
            self.emit_operand(out, object);
            out.u8(i64::from(*kind));
            self.emit_operands(out, operands);
         }
         Action::Door { kind, operands } => {
            out.op("Door");
            out.u8(i64::from(kind.index));
            self.emit_operands(out, operands);
            script.waits |= kind.text == "wait";
         }
         Action::Weather { kind, value } => {
            out.op("Weather");
            out.u8(i64::from(kind.index));
            self.emit_maybe(out, value.as_ref());
         }
         Action::Fade { kind, speed, swaps } => {
            if !(0..=MAX_BYTE).contains(speed) {
               self.error(place, "fade speed is 0-255 (frames per step; 0: the default)");
            }

            out.op("Fade");
            out.u8(i64::from(kind.index));
            out.u8(*speed);
            out.u8(if *swaps { self.constant("kFadeSwap") } else { 0 });
            script.waits = true;
         }
         Action::Plain { opcode, operands } => {
            out.op(opcode);
            self.emit_operands(out, operands);
         }
         Action::PropPlace {
            id,
            sprite,
            x,
            y,
            level,
            facing,
         } => {
            out.op("Prop");
            out.word("PropOp", "place");
            out.u8(*id);
            let key = self.key_of(sprite, "prop sprite", place);
            self.check_kind("prop place", sprite, key, "sprite", place);
            out.u32(i64::from(key));
            self.emit_operands(out, [x, y]);
            out.u8(*level);
            out.u8(i64::from(*facing));
         }
         Action::PropFace { id, facing } => {
            out.op("Prop");
            out.word("PropOp", "face");
            out.u8(*id);
            out.u8(i64::from(*facing));
         }
         Action::PropRemove(id) => {
            out.op("Prop");
            out.word("PropOp", "remove");
            out.u8(*id);
         }
         Action::Order { object, order } => {
            out.op("ObjectOrder");
            self.emit_operand(out, object);
            out.u8(i64::from(order.is_some()));
            out.u8(order.unwrap_or(0));
         }
         Action::Counter { kind, name, at } => {
            let counters = &self.inputs.settings.counters;
            let Some((index, _, counter)) = counters.get_full(name) else {
               let name = repr_text(name);
               self.error(
                  place,
                  format!("counter: {name} is no counter of the manifest's counters"),
               );
               return;
            };
            out.op("Counter");
            out.u8(i64::from(kind.index));
            out.u8(index as i64);
            let number = self.variable(&counter.variable, place);
            out.u16(number);

            if let Some((x, y)) = at {
               out.u8(*x);
               out.u8(*y);
               let label = Text {
                  place: place.clone(),
                  source: TextSource::Inline(counter.label.clone()),
               };
               self.emit_text(out, &label);
            }
         }
         Action::Stat { name, amount } => self.stat(out, place, name, amount.as_ref()),
         Action::StatGet { name, result } => self.stat_get(out, place, name, result),
         Action::Name { slot, source } => self.name(out, place, slot, source),
         Action::Menu(menu) => {
            self.menu(out, place, menu);
            script.waits = true;
         }
         Action::Override { kind, set } => {
            let sets = self
               .around
               .world
               .as_ref()
               .map_or(&[][..], |world| &world.override_sets);
            let Some(index) = sets.iter().position(|known| known == set) else {
               let message = format!(
                  "override: {} is not an override set of the manifest's world ({})",
                  repr_text(set),
                  names_or(sets, "none")
               );
               self.error(place, message);
               return;
            };
            out.op("Override");
            out.u8(i64::from(kind.index));
            out.u16(index as i64);
         }
         Action::SetWarp { slot, map, x, y } => {
            let key = self.map_key("set_warp", map, place);
            out.op("SetWarp");
            out.u8(i64::from(*slot));
            out.u32(key);
            self.emit_operands(out, [x, y]);
         }
         Action::Sound { kind, operands } => {
            let count = self.language.sound_operands(&kind.text);
            out.op("Sound");
            out.u8(i64::from(kind.index));
            out.u8(count as i64);
            self.emit_operands(out, operands);

            for _ in operands.len()..count {
               self.emit_number(out, 0);
            }
         }
         Action::WaitSound(kind) => {
            out.op("WaitSound");
            out.u8(i64::from(kind.index));
            script.waits = true;
         }
         Action::Mart { name, kind } => {
            self.mart(out, place, name, *kind);
            script.waits = true;
         }
         _ => debug_assert!(false, "a statement nothing writes: {:?}", statement.action),
      }
   }

   fn lock_kind(&self, all: bool) -> i64 {
      self.constant(if all { "kLockAll" } else { "kLockSelf" })
   }

   fn check_map_object(&mut self, statement: &str, object: &Operand, place: &Place) {
      self.check_object(object, place, false);

      if object.is_object("camera") || object.is_object("player") {
         self.error(place, format!("{statement} takes a map object"));
      }
   }

   /// Checks an asset's kind where it is known: it may come from another manifest than the scripts name.
   fn check_kind(&mut self, statement: &str, name: &str, key: u32, kind: &str, place: &Place) {
      if let Some(known) = self.kind_of(key).filter(|known| known != kind) {
         self.error(place, format!("{statement}: {name} is a {known}, not a {kind}"));
      }
   }

   /// A statistic's place in the manifest and the variable that holds it.
   fn statistic(&mut self, name: &str, place: &Place) -> Option<(i64, Option<String>)> {
      let found = self.inputs.settings.statistics.get_full(name);
      let found = found.map(|(index, _, statistic)| (index as i64, statistic.variable.clone()));

      if found.is_none() {
         self.error(
            place,
            format!(
               "stat: {} is no statistic of the manifest's stats",
               repr_text(name)
            ),
         );
      }

      found
   }

   fn stat_get(&mut self, out: &mut Emitter, place: &Place, name: &str, result: &str) {
      let Some((index, variable)) = self.statistic(name, place) else {
         return;
      };

      match variable {
         Some(variable) => {
            out.op("SetVar");
            let number = self.variable(result, place);
            out.u16(number);
            self.emit_operand(out, &Operand::new(place, Value::Variable(variable)));
         }
         None => {
            out.op("StatGet");
            out.u8(index);
            let number = self.variable(result, place);
            out.u16(number);
         }
      }
   }

   fn stat(&mut self, out: &mut Emitter, place: &Place, name: &str, amount: Option<&Operand>) {
      let Some((index, variable)) = self.statistic(name, place) else {
         return;
      };

      match &variable {
         Some(variable) => {
            out.op("AddVar");
            let number = self.variable(variable, place);
            out.u16(number);
         }
         None => {
            out.op("Stat");
            out.u8(index);
         }
      }

      match amount {
         Some(amount) => self.emit_operand(out, amount),
         None => self.emit_number(out, 1),
      }
   }

   fn name(&mut self, out: &mut Emitter, place: &Place, slot: &str, source: &NameSource) {
      let slots = &self.inputs.field.bindings;
      let slot_index = match slots.get_full(slot) {
         Some((index, _, binding)) if binding.kind == BindingKind::Name => index,
         _ => {
            self.error(
               place,
               format!("name: {slot} is no name placeholder of the manifest"),
            );
            return;
         }
      };
      out.op("Name");
      out.u8(slot_index as i64);

      match source {
         NameSource::Text(text) => {
            out.word("NameSource", "text");
            self.emit_text(out, text);
         }
         NameSource::List(list, index) => {
            out.word("NameSource", "list");
            let key = self.key_of(list, "name list", place);
            self.check_kind("name", list, key, "list", place);
            out.u32(i64::from(key));
            self.emit_operand(out, index);
         }
         NameSource::Number(value) => {
            out.word("NameSource", "number");
            self.emit_operand(out, value);
         }
         NameSource::Kind(kind, which, count) => {
            out.word("NameSource", "kind");
            let own = self.language.words("NameKind");
            let kinds = own.iter().chain(&self.inputs.settings.name_kinds);
            let Some(index) = kinds.into_iter().position(|known| known == kind) else {
               let message = format!(
                  "name: unknown name kind {} (the engine's {}, or the manifest's name_kinds)",
                  repr_text(kind),
                  own.join(", ")
               );
               self.error(place, message);
               return;
            };
            out.u8(index as i64);
            self.emit_operand(out, which);
            out.u8(i64::from(count.is_some()));
            self.emit_maybe(out, count.as_ref());
         }
      }
   }

   fn menu(&mut self, out: &mut Emitter, place: &Place, menu: &Menu) {
      let list = self.key_of(&menu.list, "menu list", place);
      self.check_kind("menu", &menu.list, list, "list", place);
      let mut style = 0;

      if let Some(name) = &menu.style {
         style = self.key_of(name, "menu text_box", place);
         self.check_kind("menu", name, style, "text_box", place);
      }

      let mut flags = menu.flags;

      if menu.cancel.is_some() && menu.has_back {
         flags |= self.constant("kMenuBack");
      }

      if menu.at.is_some() {
         flags |= self.constant("kMenuAt");
      }

      if menu.shown.is_some() {
         flags |= self.constant("kMenuShow");
      }

      let (x, y) = menu.at.unwrap_or((0, 0));
      out.op("Menu");
      let number = self.variable(&menu.result, place);
      out.u16(number);

      for byte in [
         flags,
         x,
         y,
         menu.cursor,
         menu.columns,
         menu.rows,
         menu.delay,
         menu.cancel.unwrap_or(self.constant("kNoCancel")),
      ] {
         out.u8(byte);
      }

      out.u32(i64::from(list));
      out.u32(i64::from(style));
      self.emit_maybe(out, menu.shown.as_ref());
   }

   fn mart(&mut self, out: &mut Emitter, place: &Place, name: &str, kind: i64) {
      let mart = self.declarations.marts.get(name).cloned();

      if mart.is_none() {
         self.error(place, format!("unknown mart {}", repr_text(name)));
      }

      let mut items = Vec::new();

      for item in mart.iter().flat_map(|mart| &mart.value) {
         let number = self.value(item).filter(|number| (0..=MAX_ITEM).contains(number));

         if number.is_none() {
            self.error(&item.place, "a mart's items are constants 0-65535");
         }

         items.push(number.unwrap_or(0));
      }

      if !(0..=MAX_BYTE).contains(&kind) {
         self.error(place, "a mart kind is 0-255");
      }

      out.op("Mart");
      out.u8(kind);
      out.u16(items.len() as i64);

      for item in items {
         out.u16(item);
      }
   }
}
