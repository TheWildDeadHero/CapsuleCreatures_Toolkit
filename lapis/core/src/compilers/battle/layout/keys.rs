//! Hashes of layouts, and the keys by which roles and stats are found in another game's records.

use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;

/// Starting value of the hash.
const HASH_BASIS: u32 = 0x811C_9DC5;

/// Multiplier of the hash.
const HASH_PRIME: u32 = 0x0100_0193;

/// Begins what a custom role's transfer key is made of.
const ROLE_PREFIX: &str = "role:";

/// Begins what a stat's transfer key is made of.
const STAT_PREFIX: &str = "stat:";

/// A hash that takes one number at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hash(u32);

impl Default for Hash {
   fn default() -> Self {
      Self(HASH_BASIS)
   }
}

impl Hash {
   /// Takes a number in; only its lowest 32 bits count.
   pub fn fold(&mut self, value: i64) {
      self.0 = (self.0 ^ value as u32).wrapping_mul(HASH_PRIME);
   }

   /// The hash so far.
   pub fn value(self) -> i64 {
      self.0.into()
   }
}

/// The hash of a name.
pub fn name_hash(name: &str) -> i64 {
   let mut hash = Hash::default();

   for byte in name.bytes() {
      hash.fold(byte.into());
   }

   hash.value()
}

/// The key of a custom role.
pub fn role_key(name: &str) -> i64 {
   name_hash(&format!("{ROLE_PREFIX}{name}"))
}

/// The key of a stat's transfer name.
pub fn stat_key(transfer: &str) -> i64 {
   name_hash(&format!("{STAT_PREFIX}{transfer}"))
}

/// Refuses two names with the same key.
pub fn check_key_collisions(names: &[&str], key: fn(&str) -> i64, what: &str, at: &str) -> Outcome<()> {
   for (index, name) in names.iter().enumerate() {
      let own = key(name);

      if let Some(other) = names[..index].iter().rfind(|other| key(other) == own) {
         refuse!(
            "{at}: the {what} {} and {} have the same transfer key 0x{own:08X}; rename one",
            repr_text(other),
            repr_text(name)
         );
      }
   }

   Ok(())
}
