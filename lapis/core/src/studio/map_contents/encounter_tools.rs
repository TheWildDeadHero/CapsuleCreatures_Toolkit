//! What encounters add to the map editor: the brush that paints their cells, the overlay that shows the slots, and
//! the tables of the cell under the mouse.

use std::cell::Cell as Shared;

use crate::error::Outcome;
use crate::json::Json;
use crate::map_contents::encounters;
use crate::studio::canvas::Paint;
use crate::studio::form::{Element, Input};
use crate::studio::maps::{CellMark, CellMarks, MapContext, OverlayExtension, StrokeKind, ToolExtension};
use crate::worlds::{AttributeField, Cell, map_cells};

/// The area's name.
const AREA: &str = "encounters";

/// The highest slot.
const LAST_SLOT: i64 = 15;

/// Opacity of the slots' colors.
const OPACITY: u8 = 120;

/// Color of the cells whose slot has no table that steps roll.
const WITHOUT_TABLE: Paint = Paint::of(230, 40, 40, 150);

/// From one slot's hue to the next: the golden ratio's, so that neighbors look far apart.
const HUE_STEP: f64 = 0.381966;

/// Saturation of the slots' colors.
const SATURATION: f64 = 0.75;

/// Brightness of the slots' colors.
const BRIGHTNESS: f64 = 0.95;

/// Keys of the brush's two ways.
const PAINT: &str = "paint";
const TAKE_OFF: &str = "take_off";

/// Paints encounter cells of a slot, or takes encounters off.
pub struct EncounterBrush {
   slot: Shared<i64>,
   paints: Shared<bool>,
}

impl Default for EncounterBrush {
   fn default() -> Self {
      Self {
         slot: Shared::new(0),
         paints: Shared::new(true),
      }
   }
}

impl ToolExtension for EncounterBrush {
   fn area(&self) -> &str {
      AREA
   }

   fn id(&self) -> &str {
      "area"
   }

   fn label(&self) -> &str {
      "Encounters"
   }

   fn tip(&self) -> &str {
      "Paint encounter cells in the chosen slot (each slot rolls its own tables: the Encounters tab or the encounter \
       editor), or take encounters off; drag for a line, shift-drag for a rectangle"
   }

   fn stroke(&self) -> StrokeKind {
      StrokeKind::Line
   }

   fn apply(&self, map: &MapContext, cells: &[Cell]) -> Outcome<()> {
      let Some(document) = map.document() else {
         return Ok(());
      };
      let painted: Vec<Cell> = {
         let data = document.data();
         let is_painted = |cell: &&Cell| map_cells::is_painted(&data, **cell);
         cells.iter().filter(is_painted).copied().collect()
      };

      if painted.is_empty() {
         map.show_status("Encounters go on painted cells: paint a metatile there first");
         return Ok(());
      }

      let (label, encounter, slot) = match self.paints.get() {
         true => (
            format!("Encounters (slot {})", self.slot.get()),
            1,
            self.slot.get(),
         ),
         false => ("No encounters".to_string(), 0, 0),
      };
      map.edit(&label, || {
         document.edit(&label, |data| {
            for cell in painted {
               map_cells::set_attribute(data, cell, AttributeField::Encounter, encounter)?;
               map_cells::set_attribute(data, cell, AttributeField::Slot, slot)?;
            }

            Ok(())
         })
      });
      Ok(())
   }

   fn options(&self, _map: &MapContext) -> Vec<Element> {
      let ways = [
         (PAINT, "Paint encounters in slot"),
         (TAKE_OFF, "Take encounters off"),
      ];
      let way = if self.paints.get() { PAINT } else { TAKE_OFF };
      vec![
         Element::choice("way", "", way, ways),
         Element::number("slot", "Slot", self.slot.get(), 0, LAST_SLOT)
            .with_tip("Which of the map's encounter tables these cells use (0-15)")
            .when(self.paints.get()),
      ]
   }

   fn option_changed(&self, _map: &MapContext, id: &str, input: &Input) {
      match id {
         "way" => self.paints.set(input.text() == Some(PAINT)),
         "slot" => self
            .slot
            .set(input.number().unwrap_or_default().clamp(0, LAST_SLOT)),
         _ => {}
      }
   }
}

/// A slot's color.
fn slot_color(slot: i64) -> Paint {
   const SECTORS: f64 = 6.0;
   const FULL: f64 = 255.0;
   let hue = (slot as f64 * HUE_STEP).fract() * SECTORS;
   let part = hue.fract();
   let low = BRIGHTNESS * (1.0 - SATURATION);
   let falling = BRIGHTNESS * (1.0 - SATURATION * part);
   let rising = BRIGHTNESS * (1.0 - SATURATION * (1.0 - part));
   let (red, green, blue) = match hue as u8 {
      0 => (BRIGHTNESS, rising, low),
      1 => (falling, BRIGHTNESS, low),
      2 => (low, BRIGHTNESS, rising),
      3 => (low, falling, BRIGHTNESS),
      4 => (rising, low, BRIGHTNESS),
      _ => (BRIGHTNESS, low, falling),
   };
   let channel = |part: f64| (part * FULL) as u8;
   Paint::of(channel(red), channel(green), channel(blue), OPACITY)
}

/// The slot of a cell where encounters happen.
fn slot_of(attributes: i64) -> Option<i64> {
   (AttributeField::Encounter.get(attributes) != 0).then(|| AttributeField::Slot.get(attributes))
}

/// Colors encounter cells by their slot, and shows its number.
pub struct EncounterOverlay;

impl OverlayExtension for EncounterOverlay {
   fn title(&self) -> &str {
      "Encounter tables"
   }

   fn prepare<'a>(&'a self, map: &'a MapContext) -> Outcome<CellMarks<'a>> {
      let steps = encounters::step_methods(&map.world().file().data());
      let is_step = |table: &Json| {
         let method = table.text("method");
         method.is_some_and(|method| steps.iter().any(|step| step == method))
      };
      let rolled: Vec<i64> = encounters::slot_tables(map.world(), map.map_name())?
         .into_iter()
         .filter(|(_, tables)| tables.iter().any(is_step))
         .filter_map(|(slot, _)| slot?.as_integer())
         .collect();
      Ok(Box::new(move |_, attributes| match slot_of(attributes) {
         None => CellMark::default(),
         Some(slot) => CellMark {
            color: Some(match rolled.contains(&slot) {
               true => slot_color(slot),
               false => WITHOUT_TABLE,
            }),
            text: Some(format!("{slot:X}")),
         },
      }))
   }
}

/// The slot and tables of the cell under the mouse.
pub fn hover_text(map: &MapContext, _cell: Cell, attributes: i64) -> Outcome<Option<String>> {
   slot_of(attributes)
      .map(|slot| encounters::describe_slot(map.world(), map.map_name(), slot))
      .transpose()
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn slots_have_the_colors_of_the_python_editor() {
      // From colorsys.hsv_to_rgb.
      let colors = [(0, [242, 60, 60]), (1, [60, 242, 113]), (15, [129, 60, 242])];

      for (slot, [red, green, blue]) in colors {
         assert_eq!(
            slot_color(slot),
            Paint::of(red, green, blue, OPACITY),
            "slot {slot}"
         );
      }
   }
}
