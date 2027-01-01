//! Values, texts and conditions in bytecode.

use std::collections::BTreeSet;

use super::Compiler;
use crate::compilers::manifests::asset_key;
use crate::compilers::script::declarations::number_of;
use crate::compilers::script::diagnostics::Place;
use crate::compilers::script::emitter::Emitter;
use crate::compilers::script::tree::{Condition, Operand, Test, Text, TextSource, Value};
use crate::compilers::text_encoder::CODE_END;
use crate::error::Outcome;
use crate::json::{Json, repr_text};

/// The lowest value of 32 bits.
const LOWEST: i64 = i32::MIN as i64;

/// The highest value of 32 bits.
const HIGHEST: i64 = i32::MAX as i64;

/// The highest value of a byte.
const MAX_BYTE: i64 = 0xFF;

/// The values that fit a signed 16-bit operand.
const SHORT: std::ops::RangeInclusive<i64> = i16::MIN as i64..=i16::MAX as i64;

/// The highest number of a text buffer.
const MAX_TEXT_BUFFER: i64 = 0xFFFF_FFFF;

/// Local IDs a map may have, from the manifest's object base.
const MAX_OBJECT: i64 = 63;

/// Something a condition reads. They sort as the engine's compiler lists them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Read {
   /// Something that changes without a flag or variable.
   Dynamic(String),
   /// A flag.
   Flag(String),
   /// A variable.
   Variable(String),
}

/// Collects what a condition reads.
pub(super) fn reads_of(condition: &Condition, found: &mut BTreeSet<Read>) {
   match &condition.test {
      Test::And(left, right) | Test::Or(left, right) => {
         reads_of(left, found);
         reads_of(right, found);
      }
      Test::Not(inner) => reads_of(inner, found),
      Test::Flag(name) => {
         found.insert(Read::Flag(name.clone()));
      }
      Test::SelfSwitch(_) => {
         found.insert(Read::Dynamic("self switches".to_string()));
      }
      Test::Compare(_, left, right) => {
         for side in [left, right] {
            match &side.value {
               Value::Variable(name) => {
                  found.insert(Read::Variable(name.clone()));
               }
               Value::Query(name, _) => {
                  found.insert(Read::Dynamic(name.clone()));
               }
               _ => {}
            }
         }
      }
   }
}

/// The comparison that holds where another does not.
fn opposite(operator: &str) -> &'static str {
   match operator {
      "==" => "!=",
      "!=" => "==",
      "<" => ">=",
      "<=" => ">",
      ">" => "<=",
      _ => "<",
   }
}

fn holds(operator: &str, left: i64, right: i64) -> bool {
   match operator {
      "==" => left == right,
      "!=" => left != right,
      "<" => left < right,
      "<=" => left <= right,
      ">" => left > right,
      _ => left >= right,
   }
}

impl Compiler<'_> {
   /// The value of an operand that is known now; nothing for a variable or a question to the game.
   pub(super) fn value(&mut self, operand: &Operand) -> Option<i64> {
      let place = &operand.place;
      let problem = match &operand.value {
         Value::Number(value) if (LOWEST..=HIGHEST).contains(value) => return Some(*value),
         Value::Number(_) => "values must fit 32 bits".to_string(),
         Value::Constant(name) => {
            let own = self
               .declarations
               .constants
               .get(name)
               .map(|constant| constant.value);
            let bestiary = || self.inputs.bestiary.as_ref()?.constants.get(name).copied();

            match own.or_else(bestiary) {
               Some(value) => return Some(value),
               None => format!("unknown constant {}", repr_text(name)),
            }
         }
         Value::Asset(name) => {
            // A key is the signed value of its 32 bits.
            return Some(i64::from(self.key_of(name, "reference", place) as i32));
         }
         Value::Map(name) => match &self.around.world {
            None => "map(...) needs the world manifest (its map order)".to_string(),
            Some(world) => match world.maps.iter().position(|map| map == name) {
               Some(index) => return Some(index as i64),
               None => format!("unknown map {}", repr_text(name)),
            },
         },
         Value::Level(level, name) => match &self.around.world {
            None => format!("{level}(...) needs the world manifest (its worlds tree)"),
            Some(world) => {
               let levels = world.level(level);

               match levels.get(name) {
                  Some(&index) => return Some(index as i64),
                  None => {
                     let known: Vec<&String> = levels.keys().collect();
                     format!(
                        "unknown {level} {} (the world's worlds tree names {})",
                        repr_text(name),
                        super::names_or(&known, "none")
                     )
                  }
               }
            }
         },
         Value::Script(name) => match number_of(&self.declarations.scripts, name) {
            Some(number) => return Some(number),
            None => format!("unknown script {}", repr_text(name)),
         },
         Value::Variable(_) | Value::Query(..) | Value::Bestiary(_) | Value::Item(_) | Value::BoxSlot(_) => {
            return None;
         }
      };
      self.error(place, problem);
      Some(0)
   }

   /// The key of an asset written "namespace:NAME"; 0 for one that cannot have a key.
   pub(super) fn key_of(&mut self, name: &str, what: &str, place: &Place) -> u32 {
      let (name_space, own) = name.split_once(':').unwrap_or((name, ""));

      asset_key(name_space, own, what).unwrap_or_else(|e| {
         self.error(place, e.message());
         0
      })
   }

   /// The kind of an asset, where the game's assets are known and list it.
   pub(super) fn kind_of(&self, key: u32) -> Option<String> {
      self.around.assets.as_ref()?.get(&key)?.clone()
   }

   /// Checks who a statement is about.
   pub(super) fn check_object(&mut self, object: &Operand, place: &Place, may_be_last: bool) {
      if let Some(value) = self.value(object) {
         self.check_object_value(value, object, place, may_be_last);
      }
   }

   fn check_object_value(&mut self, value: i64, object: &Operand, place: &Place, may_be_last: bool) {
      if object.is_object("last") && !may_be_last {
         self.error(
            place,
            "last names the object last given a route only in wait_moves",
         );
      }

      let first = self.inputs.settings.object_base;
      let last = first + MAX_OBJECT;

      if object.object.is_none() && !(first..=last).contains(&value) {
         self.error(
            place,
            format!("object {value} is not a local ID ({first}-{last}); use self or player for those"),
         );
      }
   }

   /// A variable's number; 0 when it is not known.
   pub(super) fn variable(&mut self, name: &str, place: &Place) -> i64 {
      match number_of(&self.declarations.variables, name) {
         Some(number) => {
            self.uses_variable(name);
            number
         }
         None => {
            self.error(place, format!("unknown variable {}", repr_text(name)));
            0
         }
      }
   }

   /// The number of the variable a statement answers into, or the number for none.
   pub(super) fn variable_or_none(&mut self, name: Option<&String>, place: &Place) -> i64 {
      match name {
         Some(name) => self.variable(name, place),
         None => self.constant("kNoVar"),
      }
   }

   /// A flag's number; 0 when it is not known.
   pub(super) fn flag(&mut self, name: &str, place: &Place) -> i64 {
      match self.flag_ids.get(name).copied() {
         Some(number) => {
            self.uses_flag(name);
            number
         }
         None => {
            self.error(place, format!("unknown flag {}", repr_text(name)));
            0
         }
      }
   }

   /// A script's number; 0 when it is not known. Gives whether it is.
   pub(super) fn script(&mut self, name: &str, place: &Place) -> (i64, bool) {
      match number_of(&self.declarations.scripts, name) {
         Some(number) => (number, true),
         None => {
            self.error(place, format!("unknown script {}", repr_text(name)));
            (0, false)
         }
      }
   }

   /// Writes a number as an operand, in the fewest bytes that hold it.
   pub(super) fn emit_number(&mut self, out: &mut Emitter, value: i64) {
      if (0..=MAX_BYTE).contains(&value) {
         out.u8(self.constant("kOpConst8"));
         out.u8(value);
      } else if SHORT.contains(&value) {
         out.u8(self.constant("kOpConst16"));
         out.u16(value);
      } else {
         out.u8(self.constant("kOpConst32"));
         out.u32(value);
      }
   }

   /// Writes an operand.
   pub(super) fn emit_operand(&mut self, out: &mut Emitter, operand: &Operand) {
      match &operand.value {
         Value::Query(name, object) => {
            out.u8(self.constant("kOpQuery"));
            out.word("Query", name);
            let mut about = 0;

            if let Some(object) = object {
               let value = self.value(object);

               if value.is_none() {
                  self.error(
                     &operand.place,
                     "a query names its object with self, player or a constant local ID",
                  );
               }

               about = value.unwrap_or(0);
               self.check_object_value(about, object, &operand.place, false);
            }

            out.u8(about);
         }
         Value::Variable(name) => {
            out.u8(self.constant("kOpVar"));
            let number = self.variable(name, &operand.place);
            out.u16(number);
         }
         _ => {
            let value = self.value(operand).unwrap_or(0);
            self.emit_number(out, value);
         }
      }
   }

   /// Writes some operands.
   pub(super) fn emit_operands<'o>(
      &mut self,
      out: &mut Emitter,
      operands: impl IntoIterator<Item = &'o Operand>,
   ) {
      for operand in operands {
         self.emit_operand(out, operand);
      }
   }

   /// Encodes a label of the battle or the world as plain text. A bad one is reported and left empty.
   pub(super) fn label(&mut self, text: &str, at: &str) -> usize {
      let codes = self
         .inputs
         .field
         .page
         .encode_text(text, "label", None)
         .unwrap_or_else(|e| {
            self.manifest_error(format!("{at}: {}", e.message()));
            vec![CODE_END]
         });
      self.texts.add(codes)
   }

   fn text_codes(&self, text: &str) -> Outcome<Vec<u8>> {
      let field = &self.inputs.field;

      if field.is_declared {
         field.encode(Some(&Json::from(text)), "text")
      } else {
         field.page.encode_text(text, "text", None)
      }
   }

   /// Writes a text.
   pub(super) fn emit_text(&mut self, out: &mut Emitter, text: &Text) {
      match &text.source {
         TextSource::Buffer(index) => {
            if !(0..=MAX_TEXT_BUFFER).contains(index) {
               self.error(
                  &text.place,
                  format!("buffer({index}) is past a text buffer's index"),
               );
            }

            out.u8(self.constant("kTextBuffer"));
            out.u32(*index);
         }
         TextSource::Inline(words) => {
            let codes = self.text_codes(words).unwrap_or_else(|e| {
               self.error(&text.place, e.message().replace("text: ", ""));
               vec![CODE_END]
            });
            out.u8(self.constant("kTextInline"));
            out.u32(self.texts.add(codes) as i64);
         }
         TextSource::Asset(name) => {
            let key = self.key_of(name, "text", &text.place);

            if self.around.assets.is_some() && self.kind_of(key).as_deref() != Some("text") {
               self.error(&text.place, format!("{name} is not a text asset of the game"));
            }

            out.u8(self.constant("kTextAsset"));
            out.u32(i64::from(key));
         }
      }
   }

   /// Writes a jump to a label that is taken when a condition holds, or when it does not.
   pub(super) fn jump(&mut self, out: &mut Emitter, condition: &Condition, label: &str, when: bool) {
      let place = &condition.place;

      match &condition.test {
         Test::Not(inner) => self.jump(out, inner, label, !when),
         Test::And(left, right) | Test::Or(left, right) => {
            let needs_both = matches!(condition.test, Test::And(..));

            if when == needs_both {
               let skip = out.new_label();
               self.jump(out, left, &skip, !when);
               self.jump(out, right, label, when);
               out.place(&skip);
            } else {
               self.jump(out, left, label, when);
               self.jump(out, right, label, when);
            }
         }
         Test::Flag(name) => {
            out.op(if when { "IfFlagSet" } else { "IfFlagClear" });
            let number = self.flag(name, place);
            out.u16(number);
            out.target(label, place);
         }
         Test::SelfSwitch(letter) => {
            out.op(if when { "IfSelfSet" } else { "IfSelfClear" });
            out.u8(i64::from(*letter));
            out.target(label, place);
            self.uses_self = true;
         }
         Test::Compare(operator, left, right) => {
            let operator = if when {
               operator.as_str()
            } else {
               opposite(operator)
            };
            let values = (self.value(left), self.value(right));

            // Two constants are compared now.
            if let (Some(left), Some(right)) = values {
               if holds(operator, left, right) {
                  out.op("Goto");
                  out.target(label, place);
               }

               return;
            }

            out.op("IfCompare");
            out.word("Compare", operator);
            self.emit_operand(out, left);
            self.emit_operand(out, right);
            out.target(label, place);
         }
      }
   }

   /// Reports values a statement may store that the variable cannot hold: it would mix up different answers.
   pub(super) fn check_span(&mut self, name: &str, place: &Place, span: (i64, i64), what: &str) {
      let Some(variable) = self.declarations.variables.get(name) else {
         return;
      };
      let (lowest, highest) = (variable.value.lowest, variable.value.highest);

      if lowest > span.0 || span.1 > highest {
         let message = format!(
            "{what} stores {}..{}, outside {name}'s range {lowest}..{highest}",
            span.0, span.1
         );
         self.error(place, message);
      }
   }

   /// Reports a constant that is outside a variable's range.
   pub(super) fn check_range(&mut self, name: &str, place: &Place, value: Option<i64>) {
      let Some((variable, value)) = self.declarations.variables.get(name).zip(value) else {
         return;
      };
      let (lowest, highest) = (variable.value.lowest, variable.value.highest);

      if !(lowest..=highest).contains(&value) {
         self.error(
            place,
            format!("{value} is outside {name}'s range {lowest}..{highest}"),
         );
      }
   }
}
