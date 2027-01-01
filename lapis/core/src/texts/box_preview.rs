//! Pictures of text box styles: the box on the screen with a text typed in it, its frame and its arrow image.

use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

use super::box_fields::{
   Limits, compiled_arrow, frame_image, frame_pens, limits, pens, preview_data, window_number,
   window_settings,
};
use super::boxes::{FRAME_LINES, NEW_FRAME_ENTRIES, frame_cells};
use super::drawing::{Canvas, PlaceholderCodes};
use super::window::{ARROW_IMAGE_WIDTH, KeyPolicy, Run, Window, arrow_pixels, run};
use crate::compilers::font_compiler::CompiledFont;
use crate::compilers::png_file;
use crate::error::Outcome;
use crate::json::{Json, plain};

/// Pixels between the steps of an arrow image shown side by side.
const STRIP_GAP: usize = 2;

/// The fonts a text is typed in: the style's, and the ones its font control chooses.
#[derive(Clone)]
pub struct BoxFonts {
   /// The style's font.
   pub font: Rc<CompiledFont>,
   /// The others, by number.
   pub controls: BTreeMap<i64, Rc<CompiledFont>>,
}

/// Types a text in a style's window from its first frame to its last.
pub fn typing(
   style: &Json,
   fonts: &BoxFonts,
   codes: &[u8],
   keys: KeyPolicy,
   placeholders: &PlaceholderCodes,
   folder: &Path,
) -> Run {
   let window = Window::new(
      window_settings(style, folder),
      fonts.font.clone(),
      fonts.controls.clone(),
      placeholders.clone(),
   );
   run(window, codes, keys)
}

/// The frame of a run a preview shows: a wait, or the end.
pub fn stop_frame(run: &Run, stop: i64) -> usize {
   let stops = run.stops();
   let place = stop.clamp(0, stops.len() as i64 - 1) as usize;
   stops.get(place).copied().unwrap_or(0)
}

/// The screen with a style's box, and a frame of a text typed in it.
pub fn picture(style: &Json, typed: Option<(&Run, usize)>, folder: &Path) -> Outcome<Canvas> {
   let shown = typed.map(|(run, frame)| (run.size, run.frame_at(frame)));
   window_picture(style, shown, folder)
}

/// The screen with a style's box and the pixels of its window.
pub fn window_picture(
   style: &Json,
   window: Option<((usize, usize), &[u8])>,
   folder: &Path,
) -> Outcome<Canvas> {
   let limits = limits()?;
   let tile = limits.tile;
   let pens = pens(style);
   let (across, down) = limits.screen;
   let mut canvas = Canvas::new((across * tile) as usize, (down * tile) as usize, pens.color(0));
   draw_frame(&mut canvas, style, &limits, folder);
   let [x, y, width, height] = ["x", "y", "width", "height"].map(|name| window_number(style, name) * tile);
   canvas.fill(x, y, width, height, pens.color(pens.background));

   if let Some(((run_width, _), pixels)) = window {
      for (row, entries) in (0..height).zip(pixels.chunks(run_width.max(1))) {
         for (column, &entry) in (0..width).zip(entries) {
            canvas.put(x + column, y + row, pens.color(entry));
         }
      }
   }

   Ok(canvas)
}

/// The nine parts of a frame: rows of palette entries.
type FrameArt = Vec<Vec<Vec<u8>>>;

/// The art of a style's frame: its image, else a drawn frame of two lines.
fn frame_art(style: &Json, limits: &Limits, folder: &Path) -> FrameArt {
   let tile = limits.tile as usize;
   let columns = limits.frame_columns as usize;
   let parts = limits.frame_parts as usize;
   let preview = preview_data(style);
   let named = frame_image(style).or_else(|| {
      preview?
         .get("frame_image")
         .filter(|image| image.is_true())
         .map(plain)
   });
   let image = named.and_then(|path| png_file::read_indices(&folder.join(path)).ok());

   if let Some(image) = image.filter(|image| image.w == tile * columns && image.h == tile * (parts / columns))
   {
      let part = |part: usize| {
         let own = image.part(part % columns * tile, part / columns * tile, tile, tile);
         own.indices.chunks(tile).map(<[u8]>::to_vec).collect()
      };
      return (0..parts).map(part).collect();
   }

   let given: Vec<i64> = preview
      .map_or(&[][..], |preview| preview.entries("frame_entries"))
      .iter()
      .filter_map(Json::as_integer)
      .collect();
   let entries = if given.len() < FRAME_LINES {
      NEW_FRAME_ENTRIES.to_vec()
   } else {
      given
   };
   let fill = window_number(style, "background") as u8;
   let far = columns - 1;
   let depth = |part: usize, at: usize| match part {
      0 => at,
      part if part == far => tile - 1 - at,
      _ => tile,
   };
   let pixel = |part: usize, x: usize, y: usize| {
      let from_edge = depth(part % columns, x).min(depth(part / columns, y));
      entries
         .get(from_edge)
         .filter(|_| from_edge < FRAME_LINES)
         .map_or(fill, |&entry| entry as u8)
   };
   (0..parts)
      .map(|part| {
         let row = |y: usize| (0..tile).map(|x| pixel(part, x, y)).collect();
         (0..tile).map(row).collect()
      })
      .collect()
}

/// Draws a style's frame, when it has one.
fn draw_frame(canvas: &mut Canvas, style: &Json, limits: &Limits, folder: &Path) {
   if style.given("frame").is_none() {
      return;
   }

   let pens = frame_pens(style);
   let art = frame_art(style, limits, folder);

   for ((column, row), part) in frame_cells(style, limits) {
      let Some(rows) = art.get(part) else {
         continue;
      };

      for (y, entries) in (0..).zip(rows) {
         for (x, &entry) in (0..).zip(entries) {
            if entry != 0 {
               canvas.put(column * limits.tile + x, row * limits.tile + y, pens.color(entry));
            }
         }
      }
   }
}

/// The steps of a style's arrow image side by side; nothing without an image that compiles.
pub fn arrow_strip(style: &Json, folder: &Path) -> Option<Canvas> {
   let arrow = compiled_arrow(style, folder)?;
   let pens = pens(style);
   let across = arrow.steps.len() * (ARROW_IMAGE_WIDTH + STRIP_GAP) - STRIP_GAP;
   let mut canvas = Canvas::new(across, arrow.height, pens.color(0));

   for (step, &first) in arrow.steps.iter().enumerate() {
      let left = (step * (ARROW_IMAGE_WIDTH + STRIP_GAP)) as i64;
      canvas.fill(
         left,
         0,
         ARROW_IMAGE_WIDTH as i64,
         arrow.height as i64,
         pens.color(pens.background),
      );

      for (x, y, entry) in arrow_pixels(&arrow, first) {
         canvas.put(left + x, y, pens.color(entry));
      }
   }

   Some(canvas)
}
