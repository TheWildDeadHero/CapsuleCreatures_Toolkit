//! Fixed tilesets: imported graphics kept as they are, with a place in video memory, palette banks of their own and
//! metatiles of raw map entries. Functions that change a tileset belong inside its document's edit().

use super::format::{MAX_PALETTES, MAX_TILES, METATILE_TILES};
use super::tilesets::{self, LAST_SLOT};
use crate::compilers::colors::parse_rgb;
use crate::compilers::compiled_map::{ENTRY_BANK_SHIFT, ENTRY_TILE_MASK};
use crate::compilers::tile::{FLIP_H, FLIP_V};
use crate::compilers::tileset_compiler::{BANK_COLORS, MAX_ENTRY, PLACE_KEYS};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// A new bank's colors.
const BLACK: &str = "#000000";

/// The last VRAM tile.
const LAST_TILE: i64 = MAX_TILES as i64 - 1;

/// The last palette bank.
const LAST_BANK: i64 = MAX_PALETTES as i64 - 1;

/// The last color of a bank.
const LAST_COLOR: i64 = BANK_COLORS as i64 - 1;

/// The parts of a place.
pub const KEYS: &[&str] = PLACE_KEYS;

/// The last bank a map entry can name.
pub const LAST_ENTRY_BANK: i64 = MAX_ENTRY >> ENTRY_BANK_SHIFT;

/// A raw map entry taken apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EntryParts {
   /// The VRAM tile.
   pub tile: i64,
   /// Mirrored horizontally.
   pub is_mirrored: bool,
   /// Mirrored vertically.
   pub is_upturned: bool,
   /// The palette bank.
   pub bank: i64,
}

impl EntryParts {
   /// Takes an entry apart.
   pub fn of(entry: i64) -> Self {
      Self {
         tile: entry & i64::from(ENTRY_TILE_MASK),
         is_mirrored: entry & i64::from(FLIP_H) != 0,
         is_upturned: entry & i64::from(FLIP_V) != 0,
         bank: entry >> ENTRY_BANK_SHIFT,
      }
   }

   /// The entry of the parts.
   pub fn entry(self) -> Outcome<i64> {
      check(self.tile, 0, i64::from(ENTRY_TILE_MASK), "tile")?;
      check(self.bank, 0, LAST_ENTRY_BANK, "bank")?;
      let flag = |is_set: bool, bit: u16| if is_set { i64::from(bit) } else { 0 };
      Ok(self.tile
         | flag(self.is_mirrored, FLIP_H)
         | flag(self.is_upturned, FLIP_V)
         | self.bank << ENTRY_BANK_SHIFT)
   }
}

/// Refuses a number outside a range.
pub(super) fn check(value: i64, lowest: i64, highest: i64, what: &str) -> Outcome<i64> {
   if !(lowest..=highest).contains(&value) {
      refuse!("{what} is {lowest}-{highest}");
   }

   Ok(value)
}

/// Refuses a value that is no whole number in a range.
pub(super) fn whole(value: Option<&Json>, lowest: i64, highest: i64, what: &str) -> Outcome<i64> {
   // A number below the lowest is refused with the range.
   let number = value.and_then(Json::as_integer).unwrap_or(lowest - 1);
   check(number, lowest, highest, what)
}

/// A fixed tileset's place; none for a tileset whose tiles are packed per map.
pub fn of(tileset: &Json) -> Option<&Json> {
   tileset.get("place").filter(|place| place.as_object().is_some())
}

/// Whether a tileset is a fixed one.
pub fn is_fixed(tileset: &Json) -> bool {
   of(tileset).is_some()
}

/// Changes parts of a tileset's place (some of its keys). A tileset without one becomes fixed; only an empty one, or
/// one of indexed sheets, may.
pub fn set(tileset: &mut Json, parts: &[(&str, Json)]) -> Outcome<()> {
   if !is_fixed(tileset) {
      let is_plain = |sheet: &Json| !sheet.get("indexed").and_then(Json::as_bool).unwrap_or(false);

      if tileset.entries("sheets").iter().any(is_plain)
         || tileset.entries("metatiles").iter().any(|m| m.has("tiles"))
      {
         refuse!(
            "only an empty tileset (or one of indexed sheets) becomes a fixed one: its sheets are indexed images \
             and its metatiles raw tilemap entries"
         );
      }

      tileset.set(
         "place",
         Json::object([
            ("sheet", Json::Null),
            ("tile", 0.into()),
            ("tiles", 1.into()),
            ("palette", 0.into()),
            ("palettes", 1.into()),
         ]),
      );
   }

   let mut place = tileset.get("place").cloned().unwrap_or_default();

   for (key, value) in parts {
      place.set(key, value.clone());
   }

   if let Some(sheet) = place.given("sheet") {
      let name = sheet.as_text().unwrap_or_default();

      if !tilesets::names(tileset, "sheets").contains(&name) {
         refuse!("the tileset has no sheet {}", repr_text(name));
      }
   }

   let [_, tile_key, tiles_key, bank_key, banks_key] = PLACE_KEYS else {
      unreachable!("a place has five keys")
   };
   let tile = whole(place.get(tile_key), 0, LAST_TILE, "tile (the first VRAM tile)")?;
   whole(
      place.get(tiles_key),
      1,
      LAST_TILE + 1 - tile,
      "tiles (VRAM tiles it owns)",
   )?;
   let bank = whole(
      place.get(bank_key),
      0,
      LAST_BANK,
      "palette (the first palette bank)",
   )?;
   let owned = whole(
      place.get(banks_key),
      0,
      LAST_BANK + 1 - bank,
      "palettes (banks it owns)",
   )?;
   let listed = tileset.entries("palettes").len();

   if listed as i64 > owned {
      refuse!("the tileset lists {listed} banks; remove some before owning fewer");
   }

   tileset.set("place", place);
   Ok(())
}

// -- banks -----------------------------------------------------------------------------------------------------------

/// The palette banks a fixed tileset lists: 16 colors each, the first of a bank for the map's backdrop.
pub fn bank_colors(tileset: &Json) -> &[Json] {
   tileset.entries("palettes")
}

/// Sets a color of one of a fixed tileset's banks. Missing banks before it are added, black.
pub fn set_bank_color(tileset: &mut Json, bank: i64, entry: i64, color: &str) -> Outcome<()> {
   let Some(place) = of(tileset) else {
      refuse!("only a fixed tileset (one with a placement) lists palette banks");
   };
   let last = (place.integer("palettes").unwrap_or(0) - 1).max(0);
   let bank = check(bank, 0, last, "bank (the placement's banks)")? as usize;
   let entry = check(entry, 0, LAST_COLOR, "entry")? as usize;

   if parse_rgb(color).is_none() {
      refuse!("a color looks like #208020, not {}", repr_text(color));
   }

   let banks = tileset.list_or_new("palettes");

   while banks.len() <= bank {
      banks.push(Json::Array(vec![BLACK.into(); BANK_COLORS]));
   }

   match banks[bank]
      .as_array_mut()
      .and_then(|colors| colors.get_mut(entry))
   {
      Some(place) => *place = color.to_lowercase().into(),
      None => refuse!("bank {bank} has no color {entry}"),
   }

   Ok(())
}

/// Removes the last bank a fixed tileset lists.
pub fn remove_last_bank(tileset: &mut Json) -> Outcome<()> {
   let banks = tileset.list_mut("palettes").filter(|banks| !banks.is_empty());
   let Some(banks) = banks else {
      refuse!("the tileset lists no banks");
   };
   banks.pop();

   if banks.is_empty() {
      tileset.remove("palettes");
   }

   Ok(())
}

// -- metatiles -------------------------------------------------------------------------------------------------------

/// Adds a metatile of raw map entries (none given: the place's first tile, four times) and gives the name it got.
pub fn add_metatile(tileset: &mut Json, name: &str, entries: Option<&[i64]>) -> Outcome<String> {
   let Some(place) = of(tileset) else {
      refuse!("raw entries belong to a fixed tileset (one with a placement)");
   };
   let first = EntryParts {
      tile: place.integer("tile").unwrap_or(0),
      bank: place.integer("palette").unwrap_or(0),
      ..EntryParts::default()
   };
   let entries = match entries {
      Some(given) => given.to_vec(),
      None => vec![first.entry()?; METATILE_TILES],
   };

   for &entry in &entries {
      check(entry, 0, MAX_ENTRY, "a tilemap entry")?;
   }

   if entries.len() != METATILE_TILES {
      refuse!("a metatile has {METATILE_TILES} entries");
   }

   let name = tilesets::unique_name(&tilesets::names(tileset, "metatiles"), name);
   tileset.list_or_new("metatiles").push(Json::object([
      ("name", name.as_str().into()),
      ("entries", Json::array(entries)),
   ]));
   Ok(name)
}

/// Sets one raw entry of a metatile.
pub fn set_entry(tileset: &mut Json, name: &str, slot: i64, entry: i64) -> Outcome<()> {
   let slot = check(slot, 0, LAST_SLOT as i64, "slot")? as usize;
   let metatile = tilesets::metatile_mut(tileset, name)?;
   let Some(entries) = metatile.list_mut("entries") else {
      refuse!(
         "metatile {} has tile references, not raw entries",
         repr_text(name)
      );
   };
   let entry = check(entry, 0, MAX_ENTRY, "a tilemap entry")?;

   match entries.get_mut(slot) {
      Some(place) => *place = entry.into(),
      None => refuse!("a metatile has {METATILE_TILES} entries"),
   }

   Ok(())
}

/// The bank a fixed tileset's metatiles draw one of its tiles in (the first entry that names it), so its frames are
/// shown in the colors the map shows.
pub fn bank_of_tile(tileset: &Json, tile: i64) -> Option<i64> {
   let wanted = of(tileset)?.integer("tile").unwrap_or(0) + tile;
   let entries = tileset
      .entries("metatiles")
      .iter()
      .flat_map(|m| m.entries("entries"));
   entries
      .filter_map(Json::as_integer)
      .map(EntryParts::of)
      .find(|parts| parts.tile == wanted)
      .map(|parts| parts.bank)
}
