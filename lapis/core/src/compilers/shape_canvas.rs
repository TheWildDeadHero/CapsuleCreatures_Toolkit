//! Draws a manifest's shapes into an indexed image, each over the ones before. A pixel is inside a curved shape when
//! its centre is.

use super::manifests::{check_keys, shown};
use super::pixel_image::IndexedImage;
use crate::error::{Outcome, StudioError};
use crate::json::Json;
use crate::refuse;

/// Stripe width of a shape that names none.
const DEFAULT_STRIPE_PERIOD: i64 = 8;

/// Square size of a checker that names none.
const DEFAULT_CHECKER_CELL: i64 = 8;

/// Dots of a shape that names no count.
const DEFAULT_DOT_COUNT: i64 = 32;

/// Fewest points of a polygon.
const MIN_POLYGON_POINTS: usize = 3;

/// Fewest colors of a pattern.
const MIN_PATTERN_COLORS: usize = 2;

/// Pixels looked at beyond a curved shape's radius. A radius of 0 fills exactly this box: 3 x 3 pixels.
const BOUNDS_MARGIN: i64 = 1;

/// Coordinates are doubled, so pixel centres (x + 0.5) are whole numbers.
const SCALE: i64 = 2;

/// The scale of squared, doubled distances.
const SCALE_SQUARED: i128 = (SCALE * SCALE) as i128;

/// The random numbers of "dots": the engine's generator, so every build draws the same ones.
const RANDOM_MULTIPLIER: u32 = 747_796_405;

/// Added after each multiplication of the generator.
const RANDOM_INCREMENT: u32 = 2_891_336_453;

/// The generator's low bits are too regular to use.
const RANDOM_SHIFT: u32 = 16;

/// The keys of each shape besides "shape", in the order messages list the shapes.
const SHAPES: [(&str, &[&str]); 11] = [
   ("rect", &["x", "y", "w", "h", "color"]),
   ("frame", &["x", "y", "w", "h", "color", "width"]),
   ("circle", &["cx", "cy", "r", "color"]),
   ("ring", &["cx", "cy", "r", "width", "color"]),
   ("ellipse", &["cx", "cy", "rx", "ry", "color"]),
   ("polygon", &["points", "color"]),
   ("vgradient", &["x", "y", "w", "h", "colors"]),
   ("hgradient", &["x", "y", "w", "h", "colors"]),
   ("stripes", &["x", "y", "w", "h", "colors", "period", "dir"]),
   ("checker", &["x", "y", "w", "h", "colors", "cell"]),
   ("dots", &["x", "y", "w", "h", "color", "count", "seed", "size"]),
];

/// The key naming a shape's kind.
const KIND_KEY: &str = "shape";

/// Draws one shape.
pub fn draw(image: &mut IndexedImage, value: &Json, color_count: usize, at: &str) -> Outcome<()> {
   if value.as_object().is_none() {
      refuse!("{at}: expected an object");
   }

   let kind = value.text(KIND_KEY);
   let Some((kind, keys)) = SHAPES.into_iter().find(|(name, _)| Some(*name) == kind) else {
      let known: Vec<&str> = SHAPES.iter().map(|(name, _)| *name).collect();
      refuse!(
         "{at}: unknown shape {} (known: {})",
         shown(value.get(KIND_KEY)),
         known.join(", ")
      );
   };

   let allowed: Vec<&str> = keys.iter().copied().chain([KIND_KEY]).collect();
   check_keys(Some(value), &allowed, at)?;
   let shape = Shape {
      given: value,
      kind,
      color_count,
      at,
   };

   match kind {
      "circle" | "ring" | "ellipse" => draw_ellipse(image, &shape),
      "polygon" => draw_polygon(image, &shape),
      "dots" => draw_dots(image, &shape),
      _ => draw_area(image, &shape),
   }
}

/// A shape object's fields, checked.
struct Shape<'a> {
   given: &'a Json,
   kind: &'static str,
   color_count: usize,
   at: &'a str,
}

impl Shape<'_> {
   fn number(&self, key: &str, missing: Option<i64>) -> Outcome<i64> {
      let value = self.given.get(key);
      let found = if value.is_none() {
         missing
      } else {
         value.and_then(Json::as_integer)
      };
      let in_range = found.filter(|number| i32::try_from(*number).is_ok());
      in_range.ok_or_else(|| {
         StudioError::new(format!(
            "{}: {}.{key} must be an integer, got {}",
            self.at,
            self.kind,
            shown(value)
         ))
      })
   }

   fn check_color(&self, value: Option<&Json>) -> Outcome<u8> {
      match value.and_then(Json::as_integer) {
         Some(index) if (0..=self.color_count as i64).contains(&index) => Ok(index as u8),
         _ => refuse!(
            "{}: color must be 0 (transparent) or 1-{}, got {}",
            self.at,
            self.color_count,
            shown(value)
         ),
      }
   }

   fn color(&self) -> Outcome<u8> {
      self.check_color(self.given.get("color"))
   }

   fn colors(&self) -> Outcome<Vec<u8>> {
      let listed = self.given.entries("colors");

      if listed.len() < MIN_PATTERN_COLORS {
         refuse!(
            "{}: {}.colors needs at least {MIN_PATTERN_COLORS} color indices",
            self.at,
            self.kind
         );
      }

      listed.iter().map(|color| self.check_color(Some(color))).collect()
   }

   fn points(&self) -> Outcome<Vec<(i64, i64)>> {
      let listed = self.given.entries("points");

      if listed.len() < MIN_POLYGON_POINTS {
         refuse!("{}: polygon needs at least {MIN_POLYGON_POINTS} points", self.at);
      }

      let point = |value: &Json| {
         let numbers = match value.as_array().map(Vec::as_slice) {
            Some([x, y, ..]) => x.as_integer().zip(y.as_integer()),
            _ => None,
         };
         numbers.ok_or_else(|| StudioError::new(format!("{}: polygon points are [x, y]", self.at)))
      };
      listed.iter().map(point).collect()
   }

   /// The shape's corner and size (the whole image without them).
   fn area(&self, image: &IndexedImage) -> Outcome<(i64, i64, i64, i64)> {
      Ok((
         self.number("x", Some(0))?,
         self.number("y", Some(0))?,
         self.number("w", Some(image.w as i64))?,
         self.number("h", Some(image.h as i64))?,
      ))
   }
}

fn put(image: &mut IndexedImage, x: i64, y: i64, color: u8) {
   if (0..image.w as i64).contains(&x) && (0..image.h as i64).contains(&y) {
      image.indices[y as usize * image.w + x as usize] = color;
   }
}

fn draw_area(image: &mut IndexedImage, shape: &Shape) -> Outcome<()> {
   let (left, top, w, h) = shape.area(image)?;
   let color_at = area_colors(shape, w, h)?;

   // Pixels off the canvas are never drawn, so only the visible part is visited.
   for y in (-top).max(0)..h.min(image.h as i64 - top) {
      for x in (-left).max(0)..w.min(image.w as i64 - left) {
         if let Some(color) = color_at(x, y) {
            put(image, left + x, top + y, color);
         }
      }
   }

   Ok(())
}

/// The color a rectangular shape shows at a position inside it (none: nothing).
type AreaColors = Box<dyn Fn(i64, i64) -> Option<u8>>;

fn area_colors(shape: &Shape, w: i64, h: i64) -> Outcome<AreaColors> {
   /// The color of a gradient at a position along it.
   fn gradient(colors: &[u8], at: i64, length: i64) -> Option<u8> {
      let index = at * colors.len() as i64 / length.max(1);
      colors.get(index.min(colors.len() as i64 - 1) as usize).copied()
   }

   Ok(match shape.kind {
      "rect" => {
         let color = shape.color()?;
         Box::new(move |_, _| Some(color))
      }
      "frame" => {
         let color = shape.color()?;
         let thick = shape.number("width", Some(1))?;
         Box::new(move |x, y| (x < thick || x >= w - thick || y < thick || y >= h - thick).then_some(color))
      }
      "vgradient" => {
         let colors = shape.colors()?;
         Box::new(move |_, y| gradient(&colors, y, h))
      }
      "hgradient" => {
         let colors = shape.colors()?;
         Box::new(move |x, _| gradient(&colors, x, w))
      }
      "stripes" => {
         let colors = shape.colors()?;
         let period = shape.number("period", Some(DEFAULT_STRIPE_PERIOD))?.max(1);
         let is_vertical = shape.given.text("dir") == Some("v");
         Box::new(move |x, y| {
            Some(colors[(if is_vertical { x } else { y } / period) as usize % colors.len()])
         })
      }
      _ => {
         let colors = shape.colors()?;
         let cell = shape.number("cell", Some(DEFAULT_CHECKER_CELL))?;

         if cell < 1 {
            refuse!("{}: checker.cell must be 1 or more", shape.at);
         }

         Box::new(move |x, y| Some(colors[(x / cell + y / cell) as usize % colors.len()]))
      }
   })
}

fn draw_dots(image: &mut IndexedImage, shape: &Shape) -> Outcome<()> {
   let (left, top, w, h) = shape.area(image)?;
   let color = shape.color()?;
   let count = shape.number("count", Some(DEFAULT_DOT_COUNT))?;
   let size = shape.number("size", Some(1))?;
   let mut state = shape.number("seed", Some(1))? as u32;

   let mut random = |range: i64| {
      state = state
         .wrapping_mul(RANDOM_MULTIPLIER)
         .wrapping_add(RANDOM_INCREMENT);
      i64::from(state >> RANDOM_SHIFT) % range.max(1)
   };

   for _ in 0..count {
      let x = left + random(w);
      let y = top + random(h);

      for dy in 0..size {
         for dx in 0..size {
            put(image, x + dx, y + dy, color);
         }
      }
   }

   Ok(())
}

fn draw_ellipse(image: &mut IndexedImage, shape: &Shape) -> Outcome<()> {
   let is_round = shape.kind != "ellipse";
   let (cx, cy) = (shape.number("cx", None)?, shape.number("cy", None)?);
   let rx = shape.number(if is_round { "r" } else { "rx" }, None)?;
   let ry = shape.number(if is_round { "r" } else { "ry" }, None)?;

   // A ring leaves out the circle inside its width.
   let hole = if shape.kind == "ring" {
      (rx - shape.number("width", None)?).max(0)
   } else {
      0
   };
   let color = shape.color()?;
   let square = |value: i64| i128::from(value) * i128::from(value);
   let (rx2, ry2) = (square(rx), square(ry));

   for y in (cy - ry - BOUNDS_MARGIN).max(0)..=(cy + ry + BOUNDS_MARGIN).min(image.h as i64 - 1) {
      for x in (cx - rx - BOUNDS_MARGIN).max(0)..=(cx + rx + BOUNDS_MARGIN).min(image.w as i64 - 1) {
         let dx2 = square(SCALE * (x - cx) + 1);
         let dy2 = square(SCALE * (y - cy) + 1);

         // (dx / 2rx)^2 + (dy / 2ry)^2 <= 1, multiplied out to stay in whole numbers.
         let is_inside = dx2 * ry2 + dy2 * rx2 <= SCALE_SQUARED * rx2 * ry2;
         let is_in_hole = hole > 0 && dx2 + dy2 < SCALE_SQUARED * square(hole);

         if is_inside && !is_in_hole {
            put(image, x, y, color);
         }
      }
   }

   Ok(())
}

fn draw_polygon(image: &mut IndexedImage, shape: &Shape) -> Outcome<()> {
   let points = shape.points()?;
   let color = shape.color()?;
   let doubled: Vec<(i128, i128)> = points
      .iter()
      .map(|&(x, y)| {
         (
            i128::from(x) * i128::from(SCALE),
            i128::from(y) * i128::from(SCALE),
         )
      })
      .collect();

   for y in 0..image.h as i64 {
      for x in 0..image.w as i64 {
         let (px, py) = (i128::from(SCALE * x + 1), i128::from(SCALE * y + 1));
         let mut is_inside = false;
         let mut previous = doubled[doubled.len() - 1];

         // Even-odd rule: count the edges a ray to the right of the centre crosses.
         for &(ax, ay) in &doubled {
            let (bx, by) = std::mem::replace(&mut previous, (ax, ay));
            let crosses = (ay > py) != (by > py);

            if crosses && ((px - ax) * (by - ay) < (bx - ax) * (py - ay)) == (by > ay) {
               is_inside = !is_inside;
            }
         }

         if is_inside {
            put(image, x, y, color);
         }
      }
   }

   Ok(())
}
