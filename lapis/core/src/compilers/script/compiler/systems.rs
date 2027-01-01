//! The statements about the game's systems: bag, party, storage, battles, bestiary, plots, contacts and more.

use super::{Compiler, Script, names_or};
use crate::compilers::script::battle_data::{BattleData, CombineMethod, MAX_AMOUNT, place_of};
use crate::compilers::script::diagnostics::Place;
use crate::compilers::script::emitter::Emitter;
use crate::compilers::script::language::{
   CONTACT_METHOD_KINDS, MESSAGE_FLAGS, NURSERY_IN_WORD, NURSERY_WAITING, Word,
};
use crate::compilers::script::parser::ENCOUNTER_TEXTS;
use crate::compilers::script::tree::{Action, EncounterSetup, Operand, RoleName, Statement, Value};
use crate::json::repr_text;

mod bestiary;
mod members;
mod roles;

use bestiary::DEX_SPACES;
use roles::highest_of;

/// Most items one statement moves.
const MAX_ITEMS: i64 = 0xFFFF;

/// The highest value of a variable; a role's higher values are kept there.
const MAX_VARIABLE: i64 = i32::MAX as i64;

/// Elements a role may have.
const MAX_ELEMENTS: i64 = 256;

/// Bits of the widest role.
const MAX_ROLE_WIDTH: i64 = 32;

/// Most bits of a role read at once: a variable's value has a sign.
const MAX_ROLE_BITS: i64 = 31;

/// The numbers of a battle's own record roles.
const OWN_ROLES: std::ops::Range<i64> = 0x80..0xA0;

/// The kinds of combinations that wait.
const COMBINE_WAITING: [&str; 2] = ["open", "run"];

/// Most members a combination names.
const MAX_MEMBERS: usize = 8;

/// On a combination's member count: the method takes items.
const HAS_ITEMS: i64 = 0x80;

/// On a combination's member count: a result is named after the members.
const HAS_CHOICE: i64 = 0x40;

/// On a combination's member count: a mask of the members that are storage slots follows.
const HAS_BOXES: i64 = 0x20;

/// On a nursery statement's kind: the nursery's number follows.
const NAMES_NURSERY: i64 = 0x80;

/// The nursery kind that needs no nursery.
const NICKNAME_KIND: &str = "name";

/// The contact kind that waits.
const CONTACT_WAITING: &str = "pick";

/// The contact kinds about a call the player gets.
const INCOMING_KINDS: [&str; 3] = ["ringing", "answer", "ignore"];

/// The highest mode of an encounter.
const MAX_MODE: i64 = 255;

/// How a bag statement compiles: its word, its opcode, whether it takes a count and its question.
const ITEM_STATEMENTS: [(&str, &str, bool, Option<&str>); 6] = [
   ("give_item", "ItemGive", true, None),
   ("take_item", "ItemTake", true, None),
   ("count_item", "ItemCount", false, None),
   ("item_room", "ItemQuery", true, Some("room")),
   ("item_pocket", "ItemQuery", false, Some("pocket")),
   ("item_pc", "ItemQuery", true, Some("pc")),
];

/// The list of the first of a battle's methods, calls or effects.
fn names_of<T>(entries: Option<&Vec<T>>, name: fn(&T) -> &String) -> Vec<String> {
   entries.into_iter().flatten().map(name).cloned().collect()
}

impl Compiler<'_> {
   fn battle(&self) -> Option<&BattleData> {
      self.inputs.battle.as_ref()
   }

   /// Writes a statement of a game system. Gives whether it is one.
   pub(super) fn system_statement(
      &mut self,
      out: &mut Emitter,
      statement: &Statement,
      script: &mut Script,
   ) -> bool {
      let place = &statement.place;

      match &statement.action {
         Action::Party {
            kind,
            only_hatched,
            result,
            species,
            operands,
         } => {
            out.op("Party");
            out.u8(i64::from(kind.index));

            if kind.text == "count" {
               out.u8(i64::from(*only_hatched));
            }

            self.emit_result(out, result.as_ref(), place);

            if kind.text == "find" {
               let number = self.variable_or_none(species.as_ref(), place);
               out.u16(number);
            }

            self.emit_operands(out, operands);
         }
         Action::Member {
            slot,
            field,
            data,
            result,
         } => {
            out.op("Member");
            out.u8(i64::from(field.index));
            self.emit_result(out, Some(result), place);
            self.emit_operand(out, slot);
            self.emit_maybe(out, data.as_ref());
         }
         Action::Item {
            kind,
            item,
            count,
            result,
         } => self.item(out, place, kind, item, count, result.as_ref()),
         Action::BoxMove { kind, at, result } => {
            out.op(if kind == "deposit_box" {
               "BoxDeposit"
            } else {
               "BoxWithdraw"
            });
            let number = self.variable_or_none(result.as_ref(), place);
            out.u16(number);
            self.emit_operand(out, at);
         }
         Action::FieldEffect {
            kind,
            name,
            amount,
            result,
         } => {
            self.field_effect(out, place, (kind, name), amount.as_ref(), result.as_ref());
         }
         Action::Transform { member, result } => {
            out.op("Transform");
            self.emit_result(out, Some(result), place);
            self.emit_operand(out, member);
            script.waits = true;
         }
         Action::Ask { kind, result } => {
            out.op(match kind.as_str() {
               "count_boxed" => "BoxCount",
               "open_boxes" => "BoxesOpen",
               "open_bag" => "BagOpen",
               _ => "TimeOfDay",
            });
            self.emit_result(out, Some(result), place);
            script.waits |= matches!(kind.as_str(), "open_boxes" | "open_bag");
         }
         Action::Shop { shop, money } => {
            let index = self.shop(shop, place);
            out.op("Shop");
            out.u8(index);
            self.emit_result(out, Some(money), place);
            script.waits = true;
         }
         Action::RoleGet {
            slot,
            role,
            element,
            bits,
            result,
         } => {
            let (number, width) = self.role_element("role_get", place, role, slot, element);

            if let Some(bits) = bits {
               self.role_bits(out, place, (slot, number, element), width, *bits, result);
               return true;
            }

            let highest = highest_of(width);
            let what = width.map_or("role_get".to_string(), |width| {
               format!("role_get of a {width}-bit role")
            });
            let answer = self.variable(result, place);
            self.check_span(result, place, (0, highest), &what);
            out.op("RoleGet");
            out.u16(answer);
            self.emit_operand(out, slot);
            out.u8(number);
            self.emit_operand(out, element);
         }
         Action::RoleSet {
            slot,
            role,
            element,
            value,
         } => {
            let (number, width) = self.role_element("role_set", place, role, slot, element);
            let highest = highest_of(width);

            if let Some(value) = self.value(value).filter(|value| !(0..=highest).contains(value)) {
               self.error(
                  place,
                  format!("role_set: {value} does not fit the role (0-{highest})"),
               );
            }

            out.op("RoleSet");
            self.emit_operand(out, slot);
            out.u8(number);
            self.emit_operands(out, [element, value]);
         }
         Action::Save(result) => {
            out.op("Save");
            self.emit_result(out, Some(result), place);
         }
         Action::Dex {
            kind,
            is_regional,
            species,
            result,
            operands,
         } => {
            out.op("Dex");
            out.u8(i64::from(kind.index));
            out.u8(i64::from(*is_regional));
            self.emit_result(out, result.as_ref(), place);
            self.emit_maybe(out, species.as_ref());

            if kind.text == "raise" && result.is_none() {
               out.u16(self.constant("kNoVar"));
            }

            let spaces = DEX_SPACES.iter().find(|(known, _)| *known == kind.text);
            let spaces = spaces.map_or(&[][..], |(_, spaces)| spaces);

            for (i, operand) in operands.iter().enumerate() {
               let operand = self.dex_operand(operand, spaces.get(i).copied(), &kind.text, place);
               self.emit_operand(out, &operand);
            }
         }
         Action::Boxes { kind, sought, result } => {
            out.op("Boxes");
            out.u8(i64::from(kind.index));
            self.emit_result(out, Some(result), place);
            self.emit_maybe(out, sought.as_ref());
         }
         Action::Plot {
            kind,
            plot,
            crop,
            result,
         } => {
            out.op("Plot");
            out.u8(i64::from(kind.index));
            self.emit_result(out, result.as_ref(), place);
            let plot = if kind.text == "at" {
               plot.clone()
            } else {
               self.plot_operand(plot, false)
            };
            self.emit_operand(out, &plot);

            if let Some(crop) = crop {
               let crop = self.plot_operand(crop, true);
               self.emit_operand(out, &crop);
            }
         }
         Action::Flight {
            kind,
            point,
            transition,
            result,
         } => {
            let index = self.flight_point(&kind.text, point.as_deref(), place);
            out.op("Flight");
            out.u8(i64::from(kind.index));

            if kind.text == "menu" {
               self.emit_result(out, result.as_ref(), place);
               script.waits = true;
            } else {
               out.u8(index);
            }

            if kind.text == "visit" {
               self.emit_transition(out, transition);
               script.waits = true;
            }
         }
         Action::Escape { transition, result } => {
            if !self.around.world.as_ref().is_some_and(|world| world.has_escape) {
               self.error(
                  place,
                  "escape: no map of the manifest's world has escape_point (nothing records an escape point)",
               );
            }

            out.op("Escape");
            self.emit_transition(out, transition);
            let number = self.variable_or_none(result.as_ref(), place);
            out.u16(number);
            script.waits = true;
         }
         Action::FieldAction { kind, name, result } => {
            let names = names_of(self.battle().map(|battle| &battle.field_actions), |action| {
               &action.name
            });
            let index = self.index_of(
               &names,
               name,
               place,
               |known| {
                  let name = repr_text(name);
                  format!(
                     "field_action: {name} is not a field action of the battle manifest's structure ({known})"
                  )
               },
               "none: the manifest needs its battle",
            );
            out.op("FieldAction");
            out.u8(i64::from(kind.index));
            out.u8(index);
            self.emit_result(out, Some(result), place);
         }
         Action::BattleSetup {
            kind,
            operands,
            flags,
            result,
         } => {
            out.op("BattleSetup");
            out.u8(i64::from(kind.index));

            if kind.text == "prepare" {
               self.emit_operands(out, operands);
               out.u8(*flags);
            } else {
               self.emit_result(out, result.as_ref(), place);
            }
         }
         Action::Battle {
            kind,
            operands,
            result,
         } => {
            out.op("Battle");
            out.u8(i64::from(kind.index));
            self.emit_operands(out, operands);
            let number = self.variable_or_none(result.as_ref(), place);
            out.u16(number);
            script.waits = true;
         }
         Action::Nursery {
            kind,
            operand,
            nursery,
            money,
            result,
         } => {
            self.nursery(out, place, kind, operand.as_ref(), nursery.as_deref());

            if kind.text == "withdraw" {
               let number = self.variable_or_none(money.as_ref(), place);
               out.u16(number);
            }

            self.emit_result(out, Some(result), place);
            script.waits |= NURSERY_WAITING.contains(&kind.text.as_str());
         }
         Action::Contact {
            kind,
            name,
            operands,
            role,
            money,
            result,
         } => {
            let index = self.contact(&kind.text, name, place);
            out.op("Contact");
            out.u8(i64::from(kind.index));
            out.u8(index);
            self.emit_operands(out, operands);

            if let Some(role) = role {
               let (number, _) = self.role("contact", role, place);
               out.u8(number);
            }

            if kind.text == "call" {
               let number = self.variable_or_none(money.as_ref(), place);
               out.u16(number);
            }

            self.emit_result(out, Some(result), place);
            script.waits |= kind.text == CONTACT_WAITING;
         }
         Action::Combine {
            kind,
            name,
            members,
            chosen,
            result,
         } => {
            self.combine(out, place, (kind, name), members, chosen.as_ref());
            self.emit_result(out, Some(result), place);
            script.waits |= COMBINE_WAITING.contains(&kind.text.as_str());
         }
         Action::EncounterSet(setup) => self.encounter_setup(out, place, setup, script),
         Action::EncounterSelect(side) => {
            self.encounter_kind(out, "select");
            self.emit_operand(out, side);
         }
         Action::EncounterGet { field, result } => {
            self.encounter_kind(out, "get");
            out.u8(i64::from(*field));
            self.emit_result(out, Some(result), place);
         }
         Action::EncounterText { which, flags } => {
            self.encounter_kind(out, "text");
            out.u8(*which);
            out.u8(*flags);
            script.waits |= flags & self.constant(MESSAGE_FLAGS[0].1) == 0;
         }
         Action::EncounterNext(result) => {
            self.encounter_kind(out, "next");
            let number = self.variable_or_none(result.as_ref(), place);
            out.u16(number);
         }
         Action::Encounter(kind) => {
            self.encounter_kind(out, &kind.text);
            script.waits |= kind.text == "approach";
         }
         _ => return false,
      }

      true
   }

   fn encounter_kind(&self, out: &mut Emitter, kind: &str) {
      out.op("Encounter");
      out.word("EncounterOp", kind);
   }

   fn item(
      &mut self,
      out: &mut Emitter,
      place: &Place,
      word: &str,
      item: &Operand,
      count: &Operand,
      result: Option<&String>,
   ) {
      let Some((_, opcode, is_counted, question)) = ITEM_STATEMENTS.iter().find(|(known, ..)| *known == word)
      else {
         return;
      };
      out.op(opcode);

      if let Some(question) = question {
         out.word("ItemQueryOp", question);
      }

      let number = self.variable_or_none(result, place);
      out.u16(number);
      self.emit_item(out, item, word, place);

      if *is_counted {
         let least = i64::from(question.is_none());

         if let Some(count) = self
            .value(count)
            .filter(|count| !(least..=MAX_ITEMS).contains(count))
         {
            self.error(place, format!("{word}: {count} items ({least}-{MAX_ITEMS})"));
         }

         self.emit_operand(out, count);
      }
   }

   /// Writes an item: its name in the battle or an operand. The word is what the statement is called in messages.
   fn emit_item(&mut self, out: &mut Emitter, item: &Operand, word: &str, place: &Place) {
      let Value::Item(name) = &item.value else {
         self.emit_operand(out, item);
         return;
      };
      let number = self.battle().map(|battle| place_of(&battle.items, name));

      match number {
         None => self.error(
            place,
            format!("{word}: item names need the manifest's battle (or give an id)"),
         ),
         Some(None) => self.error(
            place,
            format!(
               "{word}: {} is not an item of the battle manifest",
               repr_text(name)
            ),
         ),
         Some(Some(_)) => {}
      }

      let number = number.flatten().map_or(0, |at| at as i64 + 1);
      self.emit_number(out, number);
   }

   fn field_effect(
      &mut self,
      out: &mut Emitter,
      place: &Place,
      (kind, name): (&Word, &str),
      amount: Option<&Operand>,
      result: Option<&String>,
   ) {
      let names = names_of(self.battle().map(|battle| &battle.field_effects), |effect| {
         &effect.name
      });
      let index = self.index_of(
         &names,
         name,
         place,
         |known| {
            let name = repr_text(name);
            format!("field_effect: {name} is not a field effect of the battle manifest's structure ({known})")
         },
         "none: the manifest needs its battle",
      );
      out.op("FieldEffect");
      out.u8(i64::from(kind.index));
      out.u8(index);

      if let Some(amount) = amount {
         if let Some(amount) = self
            .value(amount)
            .filter(|amount| !(1..=MAX_AMOUNT).contains(amount))
         {
            self.error(
               place,
               format!("field_effect start: the amount is {amount}; it is 1 to {MAX_AMOUNT}"),
            );
         }

         self.emit_operand(out, amount);
      }

      let number = self.variable_or_none(result, place);
      out.u16(number);
   }

   fn shop(&mut self, name: &str, place: &Place) -> i64 {
      let Some(battle) = self.battle() else {
         self.error(place, "shop: shop names need the manifest's battle");
         return 0;
      };
      let shops: Vec<String> = battle
         .shops
         .iter()
         .map(|shop| shop.clone().unwrap_or("None".to_string()))
         .collect();
      self.index_of(
         &shops,
         name,
         place,
         |known| {
            format!(
               "shop: {} is not a shop of the battle manifest ({known})",
               repr_text(name)
            )
         },
         "none",
      )
   }

   /// A plot or a crop by its name in the world, as a number; any other operand as it is.
   fn plot_operand(&self, operand: &Operand, is_crop: bool) -> Operand {
      let Value::Constant(name) = &operand.value else {
         return operand.clone();
      };
      let world = self.around.world.as_ref();
      let names = world.map_or(
         &[][..],
         |world| if is_crop { &world.crops } else { &world.plot_places },
      );
      let is_own = self.declarations.constants.contains_key(name);

      match names.iter().position(|known| known == name).filter(|_| !is_own) {
         // Crops count from 1: 0 is none.
         Some(at) => Operand::number(&operand.place, at as i64 + i64::from(is_crop)),
         None => operand.clone(),
      }
   }

   fn flight_point(&mut self, kind: &str, point: Option<&str>, place: &Place) -> i64 {
      let points = names_of(
         self.around.world.as_ref().map(|world| &world.flight_points),
         |point| &point.name,
      );

      if let Some(point) = point {
         return self.index_of(
            &points,
            point,
            place,
            |known| {
               let point = repr_text(point);
               format!("flight {kind}: {point} is not a flight point of the manifest's world ({known})")
            },
            "none: the world needs flight_points",
         );
      }

      if points.is_empty() {
         self.error(place, "flight menu: the manifest's world has no flight_points");
      }

      0
   }

   fn encounter_setup(
      &mut self,
      out: &mut Emitter,
      place: &Place,
      setup: &EncounterSetup,
      script: &mut Script,
   ) {
      self.encounter_kind(out, "set");
      out.u8(setup.side);
      self.emit_operand(out, &setup.party);
      self.check_object(&setup.object, place, false);
      self.emit_operand(out, &setup.object);
      let beaten = match &setup.beaten {
         Some(flag) => self.flag(flag, place),
         None => self.constant("kEncounterNoFlag"),
      };
      out.u16(beaten);

      let text_of = |word: &str| setup.texts.iter().find(|(known, _)| known == word);
      let mut parts = 0;

      for (word, constant) in ENCOUNTER_TEXTS {
         if text_of(word).is_some() {
            parts |= self.constant(constant);
         }
      }

      if setup.after.is_some() {
         parts |= self.constant("kEncounterHasAfter");
      }

      if setup.then.is_some() {
         parts |= self.constant("kEncounterHasThen");
      }

      out.u8(parts);

      for (_, text) in ENCOUNTER_TEXTS.iter().filter_map(|(word, _)| text_of(word)) {
         self.emit_text(out, text);
      }

      for name in [&setup.after, &setup.then].into_iter().flatten() {
         let (number, is_known) = self.script(name, place);

         if is_known {
            script.follows.insert(name.clone());
         }

         out.u16(number);
      }

      out.u8(setup.bits);

      if !(0..=MAX_MODE).contains(&setup.mode) {
         self.error(
            place,
            format!("encounter set: mode {} is outside 0-{MAX_MODE}", setup.mode),
         );
      }

      out.u8(setup.mode);
   }
}
