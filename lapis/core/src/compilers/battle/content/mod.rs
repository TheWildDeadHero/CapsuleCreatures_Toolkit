//! A battle's content: its moves, passives, items, species and parties.

mod hints;
mod moves;
mod parties;
mod species;

pub use hints::{MoveHints, statements};
pub use moves::{MAX_PRIORITY, MoveScope, TARGETS, compile_holders, compile_moves};
pub use parties::{
   DEFAULT_RANK, MAX_PARTY_ITEMS, MAX_PRESENTERS, PARTY_NO_ESCAPE, PartyScope, compile_parties,
   passive_slot_of,
};
pub use species::{
   MAX_LEARN_PER_LEVEL, MAX_LEARNSET, MAX_SPECIES_FIELD_BITS, MAX_SPECIES_FIELDS, SpeciesScope,
   compile_passive_slots, compile_species, compile_species_fields, default_passive_slots, field_value,
   species_numbers,
};
pub(super) use species::{base_stats, passives_and_filler, picture_key, short_list, types_and_filler};
