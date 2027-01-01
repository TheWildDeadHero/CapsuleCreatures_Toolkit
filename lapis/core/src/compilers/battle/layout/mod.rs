//! The layout of a creature's record: which roles it stores, how wide they are and where.

mod compiling;
mod keys;
mod roles;

use indexmap::IndexMap;

pub use compiling::{AUTOMATIC, Limits as LayoutLimits, compile_layout, require_counts, status_id_bits};
pub use keys::{Hash, check_key_collisions, name_hash, role_key, stat_key};
pub use roles::{
   CUSTOM_ROLE_BASE, CountRule, DEFAULT_MOVE_SLOTS, DEFAULT_PARTY_SIZE, DEFAULT_STAT_COUNT, MAX_CUSTOM_COUNT,
   MAX_CUSTOM_ROLES, MAX_MOVE_SLOTS, MAX_PARTY_SIZE, MAX_RECORD_BYTES, MAX_ROLE_BITS, MAX_STATUS_BITS,
   REQUIRED_ROLES, ROLE_ABSENT, ROLES, Role, chosen_count_limit, chosen_width_limit, engine_role,
   is_per_stat, is_retired, most_elements, per_stat_roles, role_id, widest,
};

use crate::error::Outcome;
use crate::json::{Json, JsonObject, repr_text};
use crate::refuse;

/// A role a game declares itself.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomRole {
   /// Its name.
   pub name: String,
   /// Its id.
   pub id: i64,
   /// Its first bit in the record; nothing when it is computed instead of stored.
   pub offset: Option<i64>,
   /// Bits of an element.
   pub width: i64,
   /// Its elements.
   pub count: i64,
   /// What a record that never had it gets.
   pub default: i64,
   /// The key records travel between games with.
   pub transfer_key: i64,
}

/// Where a role is found and what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoleShape {
   /// Its id.
   pub id: i64,
   /// Bits of an element.
   pub width: i64,
   /// Its elements.
   pub count: i64,
}

/// A compiled layout.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
   /// First bit of each engine role, or [`ROLE_ABSENT`].
   pub offsets: Vec<i64>,
   /// Bits of an element of each engine role.
   pub widths: Vec<i64>,
   /// Elements of each engine role.
   pub counts: Vec<i64>,
   /// The stored custom roles.
   pub custom: Vec<CustomRole>,
   /// The computed custom roles.
   pub unstored: Vec<CustomRole>,
   /// Every role's id, in the order of the layout; the computed ones last.
   pub ids: IndexMap<String, i64>,
   /// Bytes of a record.
   pub bytes: i64,
   /// Bytes of a record outside a party.
   pub box_bytes: i64,
   /// The layout's hash.
   pub hash: i64,
   /// The hash of the record alone, without the party's size.
   pub record_hash: i64,
   /// Used bits of a record.
   pub bits: i64,
   /// The stored roles in order.
   pub roles: Vec<String>,
   /// The roles only party members have.
   pub party_roles: Vec<String>,
   /// Stats of a creature.
   pub stat_count: i64,
   /// Moves of a creature.
   pub move_slots: i64,
   /// Creatures of a party.
   pub party_size: i64,
   /// Bits of a status id.
   pub status_bits: i64,
   /// What a stat another game does not have gets, by stat and role.
   pub transfer_defaults: IndexMap<String, IndexMap<String, i64>>,
}

/// The highest number some bits hold.
pub fn highest(width: i64) -> i64 {
   (1 << width) - 1
}

impl Layout {
   /// Whether a stored role is a custom one.
   pub fn is_custom(&self, name: &str) -> bool {
      self.custom.iter().any(|role| role.name == name)
   }

   /// Whether a role is computed instead of stored.
   pub fn is_unstored(&self, name: &str) -> bool {
      self.unstored.iter().any(|role| role.name == name)
   }

   /// A role the record stores.
   pub fn role(&self, name: &str) -> Option<RoleShape> {
      if let Some(role) = self.custom.iter().find(|role| role.name == name) {
         return Some(role.shape());
      }

      let id = role_id(name).filter(|&id| self.offsets[id] != ROLE_ABSENT)?;
      Some(RoleShape {
         id: id as i64,
         width: self.widths[id],
         count: self.counts[id],
      })
   }

   /// A role that is computed on read.
   pub fn unstored_role(&self, name: &str) -> Option<RoleShape> {
      let role = self.unstored.iter().find(|role| role.name == name)?;
      Some(role.shape())
   }

   /// A role the record stores or computes.
   pub fn any_role(&self, name: &str) -> Option<RoleShape> {
      self.role(name).or_else(|| self.unstored_role(name))
   }

   /// The highest value of a role. An engine role the layout leaves out has its usual width.
   pub fn highest_value(&self, name: &str) -> i64 {
      let width = match self.any_role(name) {
         Some(role) => role.width,
         None => role_id(name).map_or(0, |id| self.widths[id]),
      };
      highest(width)
   }

   /// The names of the engine's roles, then those of the layout's custom ones.
   pub fn role_names(&self) -> impl Iterator<Item = &str> {
      let engine = ROLES
         .iter()
         .map(|role| role.name)
         .filter(|name| !self.is_custom(name));
      engine.chain(self.custom.iter().map(|role| role.name.as_str()))
   }

   /// Checks that some roles are wide enough for the battle's data.
   pub fn check_fits(&self, needs: &[(&str, i64)], at: &str) -> Outcome<()> {
      for (name, need) in needs {
         let Some(id) = role_id(name).filter(|&id| self.offsets[id] != ROLE_ABSENT) else {
            continue;
         };

         if *need > self.highest_value(name) {
            refuse!(
               "{at}: role {} is {} bits wide, the data needs values up to {need}",
               repr_text(name),
               self.widths[id]
            );
         }
      }

      Ok(())
   }

   /// The layout as a value.
   pub fn to_json(&self) -> Json {
      let numbers = |values: &[i64]| Json::array(values.iter().copied());
      let names = |values: &[String]| Json::array(values.iter().map(String::as_str));
      let table = |ids: &mut dyn Iterator<Item = (&String, i64)>| {
         Json::Object(ids.map(|(name, id)| (name.clone(), id.into())).collect())
      };
      let ids = |roles: &[CustomRole]| table(&mut roles.iter().map(|role| (&role.name, role.id)));
      let defaults: JsonObject = self
         .transfer_defaults
         .iter()
         .map(|(stat, own)| {
            (
               stat.clone(),
               table(&mut own.iter().map(|(role, value)| (role, *value))),
            )
         })
         .collect();
      Json::object([
         ("offsets", numbers(&self.offsets)),
         ("widths", numbers(&self.widths)),
         ("counts", numbers(&self.counts)),
         ("custom", Json::array(self.custom.iter().map(CustomRole::to_json))),
         ("custom_ids", ids(&self.custom)),
         (
            "unstored",
            Json::array(self.unstored.iter().map(CustomRole::to_json)),
         ),
         ("unstored_ids", ids(&self.unstored)),
         ("ids", table(&mut self.ids.iter().map(|(name, id)| (name, *id)))),
         ("bytes", self.bytes.into()),
         ("hash", self.hash.into()),
         ("record_hash", self.record_hash.into()),
         ("bits", self.bits.into()),
         ("roles", names(&self.roles)),
         ("stat_count", self.stat_count.into()),
         ("move_slots", self.move_slots.into()),
         ("party_size", self.party_size.into()),
         ("status_bits", self.status_bits.into()),
         ("transfer_defaults", Json::Object(defaults)),
         ("box_bytes", self.box_bytes.into()),
         ("party_roles", names(&self.party_roles)),
      ])
   }
}

impl CustomRole {
   /// Where the role is found and what it holds.
   pub fn shape(&self) -> RoleShape {
      RoleShape {
         id: self.id,
         width: self.width,
         count: self.count,
      }
   }

   fn to_json(&self) -> Json {
      let mut shown = Json::object([
         ("name", self.name.as_str().into()),
         ("id", self.id.into()),
         ("width", self.width.into()),
         ("count", self.count.into()),
         ("default", self.default.into()),
         ("name_hash", name_hash(&self.name).into()),
      ]);

      if let Some(offset) = self.offset {
         shown.set("offset", offset);
         shown.set("transfer_key", self.transfer_key);
      }

      shown
   }
}
