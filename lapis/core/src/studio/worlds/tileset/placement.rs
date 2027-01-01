//! The Fixed placement tab: where a fixed tileset loads, its palette banks and the chosen metatile's raw entries.

use super::super::desk::choice_of;
use super::{TilesetPanel, View};
use crate::compilers::compiled_map::ENTRY_TILE_MASK;
use crate::json::Json;
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::worlds::format::{MAX_PALETTES, MAX_TILES};
use crate::worlds::tileset_place::{self, EntryParts, LAST_ENTRY_BANK};
use crate::worlds::tilesets;

/// The tab's id.
pub const TAB: &str = "placement";

/// Starts the id of a field of the place.
const FIELD_PREFIX: &str = "place:";

/// The slots of a metatile.
const SLOTS: [&str; 4] = ["top-left", "top-right", "bottom-left", "bottom-right"];

/// The columns of the entries' table, by their place.
const TILE: usize = 1;
const MIRRORED: usize = 2;
const UPTURNED: usize = 3;
const BANK: usize = 4;

/// The number a place gives, or another.
fn number(place: &Json, key: &str, missing: i64) -> i64 {
   place.integer(key).unwrap_or(missing)
}

impl TilesetPanel {
   fn raw_entries(&self) -> Option<Vec<i64>> {
      let name = self.metatile.as_ref()?;
      self.read(|tileset| {
         let metatile = tilesets::metatile(tileset, name).ok()?;
         let entries = metatile.get("entries")?.as_array()?;
         Some(
            entries
               .iter()
               .map(|entry| entry.as_integer().unwrap_or_default())
               .collect(),
         )
      })
   }

   pub(super) fn hovered_color(&self) -> Element {
      Element::note("hovered_color", self.bank_view.hovered().unwrap_or_default())
   }

   fn entries_table(&self) -> Element {
      let entries = self.raw_entries().filter(|_| self.is_fixed());
      let is_used = entries.is_some();
      let entries = entries.unwrap_or_else(|| vec![0; SLOTS.len()]);
      let row = |(slot, entry): (usize, &i64)| {
         let parts = EntryParts::of(*entry);
         Row::new(
            slot.to_string(),
            [
               SLOTS.get(slot).copied().unwrap_or_default().to_string(),
               parts.tile.to_string(),
               parts.is_mirrored.to_string(),
               parts.is_upturned.to_string(),
               parts.bank.to_string(),
            ],
         )
      };
      let rows = entries.iter().take(SLOTS.len()).enumerate();
      let columns = [
         ("", CellForm::Text),
         ("Tile", CellForm::Edit),
         ("H", CellForm::Check),
         ("V", CellForm::Check),
         ("Bank", CellForm::Edit),
      ];
      Element::table("entries", "", columns, rows.map(row).collect())
         .with_tip(
            "The chosen metatile's tilemap entries: VRAM tile, mirrors and palette bank (any tile of any fixed \
             tileset the map loads)",
         )
         .when(is_used)
   }

   /// What the tab shows.
   pub(super) fn placement(&self) -> Vec<Element> {
      let sheets = self.names("sheets");
      let place = self.read(|tileset| tileset_place::of(tileset).cloned());
      let is_fixed = place.is_some();
      let place = place.unwrap_or_default();
      let has_tileset = self.tileset.is_some();
      let tiles = MAX_TILES as i64;
      let banks = MAX_PALETTES as i64;
      let field = |key: &str, label: &str, lowest: i64, highest: i64, tip: &str| {
         let value = number(&place, key, lowest);
         Element::number(format!("{FIELD_PREFIX}{key}"), label, value, lowest, highest)
            .with_tip(tip)
            .when(is_fixed)
      };
      let mut top = Vec::new();

      if has_tileset && !is_fixed {
         top.push(Element::button(
            "make_fixed",
            "Make fixed placement",
            "Turn this (empty) tileset into a fixed-placement one: indexed sheets used as they are, raw tilemap \
             entries, its own palette banks",
         ));
      }

      top.push(
         Element::button(
            "import_indexed",
            "Import indexed sheet...",
            "A palette PNG whose pixels are palette indices 0-15 (copied next to the tileset)",
         )
         .when(has_tileset && (is_fixed || sheets.is_empty())),
      );
      top.push(Element::button("remove_bank", "Remove last bank", ""));
      let fields = vec![
         choice_of(
            &format!("{FIELD_PREFIX}sheet"),
            "Sheet",
            place.text("sheet").unwrap_or_default(),
            sheets,
         )
         .with_tip("The indexed sheet loaded at the first tile (the tileset's VRAM tiles)")
         .when(is_fixed),
         field(
            "tile",
            "First tile",
            0,
            tiles - 1,
            "First VRAM tile the tileset's sheet is loaded at",
         ),
         field(
            "tiles",
            "Tiles owned",
            1,
            tiles,
            "VRAM tiles the tileset owns (no other tileset of a map may place them)",
         ),
         field(
            "palette",
            "First bank",
            0,
            banks - 1,
            "First palette bank the tileset's banks load to",
         ),
         field(
            "palettes",
            "Banks owned",
            0,
            banks,
            "Palette banks the tileset owns",
         ),
      ];

      let mut settings = vec![Element::group(Kind::Column, "place_fields", fields)];

      if is_fixed {
         let banks = vec![
            Element::new(Kind::Canvas, View::Banks.id(), "").with_tip(
               "Palette banks (16 colors each, entry 0 included): click a color to change it; the row after the last \
                adds a bank",
            ),
            self.hovered_color(),
         ];
         settings.push(Element::group(Kind::Column, "place_banks", banks));
      }

      vec![
         Element::group(Kind::Row, "placement_buttons", top),
         Element::group(Kind::Row, "place_settings", settings),
         Element::text("entries_label", "Raw entries of the chosen metatile"),
         self.entries_table(),
      ]
   }

   /// Takes an input of the tab. Tells whether it was for it.
   pub(super) fn placement_input(&mut self, id: &str, input: &Input) -> bool {
      if let Some(key) = id.strip_prefix(FIELD_PREFIX) {
         self.change_place(key, input);
         return true;
      }

      match (id, input) {
         ("make_fixed", _) => {
            let first = self.names("sheets").first().cloned();
            self.change("Make fixed", |tileset| {
               tileset_place::set(tileset, &[("sheet", first.into())])
            });
         }
         ("remove_bank", _) => {
            if self.has_tileset("Remove last bank") {
               self.change("Remove bank", tileset_place::remove_last_bank);
            }
         }
         ("entries", Input::EditCell(slot, column, text)) => self.change_entry(slot, *column, text),
         ("entries", _) => {}
         _ => return false,
      }

      true
   }

   fn change_place(&mut self, key: &str, input: &Input) {
      let value: Json = match key {
         "sheet" => input.text().filter(|name| !name.is_empty()).into(),
         _ => match input.number() {
            Some(value) => value.into(),
            None => return,
         },
      };
      let old = self.read(|tileset| tileset_place::of(tileset)?.get(key).cloned());

      if self.is_fixed() && old.as_ref() != Some(&value) {
         self.change("Placement", |tileset| {
            tileset_place::set(tileset, &[(key, value)])
         });
      }
   }

   fn change_entry(&mut self, slot: &str, column: usize, text: &str) {
      let (Some(name), Ok(slot)) = (self.metatile.clone(), slot.parse::<usize>()) else {
         return;
      };
      let Some(old) = self.raw_entries().and_then(|entries| entries.get(slot).copied()) else {
         return;
      };
      let mut parts = EntryParts::of(old);
      let within = |highest: i64| text.trim().parse::<i64>().map(|value| value.clamp(0, highest));

      match (
         column,
         within(i64::from(ENTRY_TILE_MASK)),
         within(LAST_ENTRY_BANK),
      ) {
         (TILE, Ok(tile), _) => parts.tile = tile,
         (BANK, _, Ok(bank)) => parts.bank = bank,
         (MIRRORED, ..) => parts.is_mirrored = text == "true",
         (UPTURNED, ..) => parts.is_upturned = text == "true",
         _ => return,
      }

      if parts != EntryParts::of(old) {
         self.change("Set entry", |tileset| {
            tileset_place::set_entry(tileset, &name, slot as i64, parts.entry()?)
         });
      }
   }
}
