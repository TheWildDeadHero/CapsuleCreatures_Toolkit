//! The statements about a role of a creature's record.

use super::*;

/// The highest value a role's element gives a variable.
pub(super) fn highest_of(width: Option<u32>) -> i64 {
   width.map_or(MAX_VARIABLE, |width| ((1i64 << width) - 1).min(MAX_VARIABLE))
}

impl Compiler<'_> {
   /// A role's number, and its element's bits and its elements where they are known.
   pub(super) fn role(
      &mut self,
      statement: &str,
      role: &RoleName,
      place: &Place,
   ) -> (i64, Option<(u32, usize)>) {
      let roles = &self.inputs.field.records.roles;
      let number = match role {
         RoleName::Named(name) => {
            if let Some(role) = roles.get(name) {
               return (i64::from(role.id), Some((role.width, role.count)));
            }

            match self.declarations.constants.get(name) {
               Some(constant) => constant.value,
               None => {
                  let known: Vec<&String> = roles.keys().collect();
                  let message = format!(
                     "{statement}: {} is not a record role ({})",
                     repr_text(name),
                     names_or(&known, "")
                  );
                  self.error(place, message);
                  return (0, None);
               }
            }
         }
         RoleName::Numbered(number) => *number,
      };

      if let Some(role) = roles.values().rfind(|role| i64::from(role.id) == number) {
         return (number, Some((role.width, role.count)));
      }

      // A role of the game's own, of a layout that is not known here.
      if !self.inputs.has_layout && OWN_ROLES.contains(&number) {
         return (number, None);
      }

      self.error(
         place,
         format!("{statement}: role {number} is not a record role of the layout"),
      );
      (0, None)
   }

   /// Checks the slot and the element of a role statement; gives the role's number and its element's bits.
   pub(super) fn role_element(
      &mut self,
      statement: &str,
      place: &Place,
      role: &RoleName,
      slot: &Operand,
      element: &Operand,
   ) -> (i64, Option<u32>) {
      let (number, shape) = self.role(statement, role, place);
      let members = self.inputs.field.records.party_size;

      if let Some(slot) = self.value(slot).filter(|slot| !(0..members).contains(slot)) {
         self.error(
            place,
            format!(
               "{statement}: party slot {slot} does not exist (0-{})",
               members - 1
            ),
         );
      }

      let count = shape.map_or(MAX_ELEMENTS, |(_, count)| count as i64);

      if let Some(element) = self
         .value(element)
         .filter(|element| !(0..count).contains(element))
      {
         self.error(
            place,
            format!("{statement}: element {element} does not exist (0-{})", count - 1),
         );
      }

      (number, shape.map(|(width, _)| width))
   }

   /// Writes the read of some of a role's bits: of a member, the role's number and its element.
   pub(super) fn role_bits(
      &mut self,
      out: &mut Emitter,
      place: &Place,
      (slot, number, element): (&Operand, i64, &Operand),
      width: Option<u32>,
      (first, count): (i64, i64),
      result: &str,
   ) {
      let width = width.map_or(MAX_ROLE_WIDTH, i64::from);

      if !(1..=MAX_ROLE_BITS).contains(&count) || !(0..=width - count).contains(&first) {
         self.error(
            place,
            format!(
               "role_get: bits {first} {count} do not fit the role ({width} bits, at most {MAX_ROLE_BITS} at once)"
            ),
         );
         return;
      }

      let answer = self.variable(result, place);
      let highest = (1 << count) - 1;
      self.check_span(result, place, (0, highest), &format!("role_get of {count} bits"));
      out.op("RoleBits");
      out.u16(answer);
      self.emit_operand(out, slot);
      out.u8(number);
      self.emit_operand(out, element);
      out.u8(first);
      out.u8(count);
   }
}
