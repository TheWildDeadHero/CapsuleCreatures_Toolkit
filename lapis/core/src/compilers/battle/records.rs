//! Records of creatures as bytes, by a battle's layout.

use super::CompiledBattle;
use super::common::name_of;
use super::layout::{RoleShape, highest, per_stat_roles};
use super::nursery::EGGS_KEY;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// Bits of a byte.
const BYTE_BITS: usize = 8;

/// The role with a creature's species.
const SPECIES_ROLE: &str = "species_key";

/// The role with a creature's level.
const LEVEL_ROLE: &str = "level";

/// Writes a value's bits from a bit of a record on.
fn write_bits(record: &mut [u8], first: usize, width: usize, value: i64) {
   for bit in 0..width {
      let at = first + bit;
      let mask = 1 << (at % BYTE_BITS);

      if value >> bit & 1 == 1 {
         record[at / BYTE_BITS] |= mask;
      } else {
         record[at / BYTE_BITS] &= !mask;
      }
   }
}

impl CompiledBattle {
   /// The first bit of a role the record stores.
   fn role_offset(&self, role: RoleShape) -> i64 {
      let custom = self.layout.custom.iter().find(|own| own.id == role.id);
      custom
         .and_then(|own| own.offset)
         .unwrap_or_else(|| self.layout.offsets[role.id as usize])
   }

   fn write_element(&self, record: &mut [u8], role: RoleShape, element: i64, value: i64) {
      if element < role.count {
         let first = self.role_offset(role) + element * role.width;
         write_bits(record, first as usize, role.width as usize, value);
      }
   }

   /// A record's bytes from the values of its roles: a number, one per stat by the stats' names, or a list. Roles
   /// without a value have their default.
   pub fn pack_record(&self, values: &Json) -> Outcome<Vec<u8>> {
      let mut record = vec![0; self.layout.bytes as usize];

      for custom in self.layout.custom.iter().filter(|custom| custom.offset.is_some()) {
         (0..custom.count)
            .for_each(|element| self.write_element(&mut record, custom.shape(), element, custom.default));
      }

      for (name, value) in values.as_object().into_iter().flatten() {
         let Some(role) = self.layout.role(name) else {
            refuse!("the layout holds no role {}", repr_text(name));
         };
         let most = highest(role.width);

         for (element, value) in self.elements(name, value, role.count)? {
            match value.as_integer().filter(|value| (0..=most).contains(value)) {
               Some(value) => self.write_element(&mut record, role, element, value),
               None => refuse!(
                  "{name}[{element}]: {} does not fit {} bits",
                  repr(value),
                  role.width
               ),
            }
         }
      }

      Ok(record)
   }

   /// The elements of a role some values are for.
   fn elements<'a>(&self, name: &str, value: &'a Json, count: i64) -> Outcome<Vec<(i64, &'a Json)>> {
      if per_stat_roles().any(|role| role == name) {
         let Some(given) = value.as_object() else {
            refuse!("{name}: a per-stat role takes {{stat name: value}}");
         };
         let place = |stat: &str| self.stats.iter().position(|own| name_of(own) == stat);
         let mut unknown: Vec<&str> = given
            .keys()
            .map(String::as_str)
            .filter(|stat| place(stat).is_none())
            .collect();
         unknown.sort_unstable();

         if !unknown.is_empty() {
            refuse!("{name}: no stat {}", unknown.join(", "));
         }

         return Ok(given
            .iter()
            .filter_map(|(stat, value)| Some((place(stat)? as i64, value)))
            .collect());
      }

      let Some(list) = value.as_array() else {
         return Ok(vec![(0, value)]);
      };

      if list.len() as i64 > count {
         refuse!("{name}: at most {count} elements");
      }

      Ok((0..).zip(list).collect())
   }

   /// A creature's record from its species and level alone; an egg when it has steps left.
   pub fn plain_record(&self, species: &str, level: i64, steps: Option<i64>) -> Outcome<Vec<u8>> {
      let packed = || {
         let Some(own) = self.species.iter().find(|own| name_of(own) == species) else {
            refuse!("{}", repr_text(species));
         };
         let key = own.get("key").cloned().unwrap_or_default();
         let mut values = Json::object([(SPECIES_ROLE, key), (LEVEL_ROLE, level.into())]);

         if let Some(steps) = steps {
            let eggs = &self.combine.eggs;

            if eggs.is_null() {
               refuse!("the structure has no {EGGS_KEY} section");
            }

            let most = eggs.integer("counter_max").unwrap_or_default();
            values.set(eggs.text("role_name").unwrap_or_default(), 1);
            values.set(
               eggs.text("counter_name").unwrap_or_default(),
               steps.min(most).max(0),
            );
         }

         self.pack_record(&values)
      };
      packed().map_err(|problem| StudioError::new(format!("{species}: {problem}")))
   }
}
