//! Draws text in a proportional font as the engine's text windows do, for previews: glyphs with their ink, shadow and
//! background colors, the controls that move the pen, and the texts that fill several screens.

use std::collections::BTreeMap;

use crate::compilers::PixelImage;
use crate::compilers::colors::{CHANNELS, Rgb, hex_text};
use crate::compilers::controls::{CONTROL_CODES, CONTROL_HEAD, PLACEHOLDER_CODES, control_length};
use crate::compilers::font_compiler::CompiledFont;
use crate::compilers::text_encoder::{
   CODE_CONTROL, CODE_END, CODE_NEWLINE, CODE_PAGE_BREAK, CODE_PLACEHOLDER, CODE_PROMPT, CodePage,
};
use crate::error::{Outcome, StudioError};
use crate::json::repr_text;
use crate::python_text::{stripped, whole_number};
use crate::refuse;

/// Colors of a palette bank.
pub const BANK_COLORS: usize = 16;

/// A glyph's pixel value for ink.
pub const PIXEL_INK: u8 = 1;

/// A glyph's pixel value for shadow.
pub const PIXEL_SHADOW: u8 = 2;

/// Bits of a packed glyph pixel.
const PIXEL_BITS: usize = 2;

/// Packed glyph pixels in a byte.
const PIXELS_PER_BYTE: usize = 4;

/// The value of one packed pixel.
const PIXEL_MASK: u8 = 3;

/// The colors a preview starts with: the backdrop, the box, the ink, the shadow and the frame's two.
const FIRST_COLORS: [Rgb; 6] = [
   [40, 48, 64],
   [248, 248, 248],
   [96, 96, 96],
   [208, 208, 200],
   [48, 64, 96],
   [144, 176, 216],
];

/// Color of an entry no palette has.
const BLACK: Rgb = [0; CHANNELS];

/// Digits of a color.
const COLOR_DIGITS: usize = "rrggbb".len();

/// Base of a color's digits.
const HEX: u32 = 16;

/// The texts placeholders are replaced by in a preview, by their argument, without the end code.
pub type PlaceholderCodes = BTreeMap<u8, Vec<u8>>;

/// The colors of a preview nothing has been chosen for.
pub fn default_colors() -> Vec<Rgb> {
   let mut colors = FIRST_COLORS.to_vec();
   colors.resize(BANK_COLORS, BLACK);
   colors
}

/// A color written as "#rrggbb".
pub fn parse_color(text: &str) -> Outcome<Rgb> {
   let digits = stripped(text).trim_start_matches('#');

   if digits.chars().count() != COLOR_DIGITS {
      refuse!("{} is not a colour (#rrggbb)", repr_text(text));
   }

   let Some(number) = whole_number(digits, HEX) else {
      refuse!("invalid literal for int() with base {HEX}: {}", repr_text(digits));
   };
   let [.., red, green, blue] = number.to_be_bytes();
   Ok([red, green, blue])
}

/// A color as the manifests write it, read from any way to write it.
pub fn checked_color(text: &str) -> Outcome<String> {
   parse_color(text).map(hex_text)
}

/// A picture being drawn. What lies outside it is left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Canvas {
   /// The picture.
   pub image: PixelImage,
}

impl Canvas {
   /// A canvas of one color.
   pub fn new(width: usize, height: usize, color: Rgb) -> Self {
      let mut image = PixelImage::new(width, height);
      image.fill(color);
      Self { image }
   }

   /// Sets a pixel.
   pub fn put(&mut self, x: i64, y: i64, color: Rgb) {
      let place = |at: i64, size: usize| usize::try_from(at).ok().filter(|&at| at < size);

      if let (Some(x), Some(y)) = (place(x, self.image.w), place(y, self.image.h)) {
         self.image.set(x, y, color);
      }
   }

   /// Fills a rectangle.
   pub fn fill(&mut self, x: i64, y: i64, w: i64, h: i64, color: Rgb) {
      for y in y.max(0)..(y + h).min(self.image.h as i64) {
         for x in x.max(0)..(x + w).min(self.image.w as i64) {
            self.put(x, y, color);
         }
      }
   }
}

/// The palette entries text is drawn with, and the palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pens {
   /// Entry of ink pixels.
   pub ink: u8,
   /// Entry of shadow pixels.
   pub shadow: u8,
   /// Entry of a glyph's other pixels; 0 leaves them as they are.
   pub background: u8,
   /// The colors of the bank.
   pub colors: Vec<Rgb>,
}

impl Pens {
   /// The pens of a font shown by itself.
   pub fn for_font() -> Self {
      Self {
         ink: 2,
         shadow: 3,
         background: 1,
         colors: default_colors(),
      }
   }

   /// The color of an entry.
   pub fn color(&self, entry: u8) -> Rgb {
      self.colors.get(usize::from(entry)).copied().unwrap_or(BLACK)
   }

   /// The entry a glyph's pixel is drawn with.
   pub fn entry(&self, pixel: u8) -> u8 {
      match pixel {
         PIXEL_INK => self.ink,
         PIXEL_SHADOW => self.shadow,
         _ => self.background,
      }
   }
}

/// The place of a code in a font's tables.
fn place_of(font: &CompiledFont, code: u8) -> Option<usize> {
   code
      .checked_sub(font.first)
      .map(usize::from)
      .filter(|&place| place < font.widths.len())
}

/// Pixels the pen moves past a glyph; 0 for a code the font lacks.
pub fn advance(font: &CompiledFont, code: u8) -> i64 {
   place_of(font, code).map_or(0, |place| {
      i64::from(font.widths[place]) + font.letter_spacing as i64
   })
}

/// A glyph's width; 0 for a code the font lacks.
pub fn glyph_width(font: &CompiledFont, code: u8) -> i64 {
   place_of(font, code).map_or(0, |place| i64::from(font.widths[place]))
}

/// The rows a window draws of each glyph.
pub fn glyph_rows(font: &CompiledFont) -> usize {
   let (_, height) = font.cell;
   if (1..height).contains(&font.glyph_height) {
      font.glyph_height
   } else {
      height
   }
}

/// Pixels the pen moves past a glyph when glyphs take at least some pixels (0: their own width).
fn pen_after(font: &CompiledFont, code: u8, min_spacing: i64) -> i64 {
   if min_spacing == 0 {
      advance(font, code)
   } else {
      glyph_width(font, code).max(min_spacing)
   }
}

/// The pixels a window draws of a glyph: column, row and value.
pub fn drawn_pixels(font: &CompiledFont, code: u8) -> impl Iterator<Item = (i64, i64, u8)> {
   let place = place_of(font, code);
   let packed = place.map_or(&[][..], |place| &font.glyphs[place]);
   let width = place.map_or(0, |place| usize::from(font.widths[place]).min(font.cell.0));
   let row_bytes = font.cell.0 / PIXELS_PER_BYTE;
   (0..glyph_rows(font))
      .flat_map(move |y| (0..width).map(move |x| (x, y)))
      .map(move |(x, y)| {
         let byte = packed
            .get(y * row_bytes + x / PIXELS_PER_BYTE)
            .copied()
            .unwrap_or(0);
         let value = byte >> (x % PIXELS_PER_BYTE * PIXEL_BITS) & PIXEL_MASK;
         (x as i64, y as i64, value)
      })
}

fn draw_glyph(canvas: &mut Canvas, font: &CompiledFont, code: u8, x: i64, y: i64, pens: &Pens) {
   for (column, row, value) in drawn_pixels(font, code) {
      let entry = pens.entry(value);

      if entry != 0 {
         canvas.put(x + column, y + row, pens.color(entry));
      }
   }
}

/// One step of drawing a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
   /// Draw a glyph.
   Glyph(u8),
   /// Ink with another entry from here on.
   Ink(u8),
   /// Shadow with another entry.
   Shadow(u8),
   /// The background with another entry.
   Background(u8),
   /// Glyphs take at least so many pixels.
   MinSpacing(u8),
   /// The pen goes to a pixel of the line.
   Column(u8),
   /// The line goes to a pixel below the text's start.
   Row(u8),
   /// Pixels from the pen on are cleared, and the pen goes past them.
   Clear(u8),
   /// The same up to a pixel of the line.
   ClearTo(u8),
}

impl Item {
   /// Whether it also counts for the lines after its own.
   fn is_state(self) -> bool {
      matches!(
         self,
         Self::Ink(_) | Self::Shadow(_) | Self::Background(_) | Self::MinSpacing(_)
      )
   }
}

/// The steps of a line.
pub type Line = Vec<Item>;

/// Codes a placeholder without a text is shown with: its name, in capitals.
pub fn stand_in(name: &str, page: &CodePage) -> Vec<u8> {
   let shown = name.split(':').next().unwrap_or_default().to_uppercase();
   let codes = shown
      .chars()
      .filter_map(|c| page.codes_of(c.encode_utf8(&mut [0; char::MAX.len_utf8()])));
   codes.flatten().copied().collect()
}

/// The screens a text goes through: what is shown whenever it waits, scrolls or ends.
#[derive(Default)]
struct Screens {
   done: Vec<Vec<Line>>,
   shown: Vec<Line>,
   lines: usize,
}

impl Screens {
   fn keep(&mut self) {
      self.done.push(self.shown.clone());
   }

   fn next_line(&mut self) {
      if self.shown.len() == self.lines {
         self.keep();
         let first = self.shown.remove(0);
         let kept = first.into_iter().filter(|item| item.is_state());

         if let Some(next) = self.shown.first_mut() {
            next.splice(0..0, kept);
         } else {
            // The only line: what it changed counts for the one that takes its place.
            self.shown.push(kept.collect());
            return;
         }
      }

      self.shown.push(Line::new());
   }

   fn restart(&mut self) {
      let kept = self
         .shown
         .iter()
         .flatten()
         .copied()
         .filter(|item| item.is_state());
      self.shown = vec![kept.collect()];
   }

   fn push(&mut self, items: impl IntoIterator<Item = Item>) {
      if let Some(line) = self.shown.last_mut() {
         line.extend(items);
      }
   }

   fn control(&mut self, name: &str, arguments: &[u8]) {
      match (name, arguments) {
         ("fill", _) => self.restart(),
         ("scroll", _) => {
            self.keep();
            self.next_line();
         }
         ("wait_button", _) => self.keep(),
         ("color", &[entry, ..]) => self.push([Item::Ink(entry)]),
         ("highlight", &[entry, ..]) => self.push([Item::Background(entry)]),
         ("shadow", &[entry, ..]) => self.push([Item::Shadow(entry)]),
         ("colors", &[ink, background, shadow]) => {
            self.push([Item::Ink(ink), Item::Background(background), Item::Shadow(shadow)])
         }
         ("shift_right" | "skip_to", &[pixel, ..]) => self.push([Item::Column(pixel)]),
         ("shift_down", &[pixel, ..]) => self.push([Item::Row(pixel)]),
         ("clear", &[pixels, ..]) => self.push([Item::Clear(pixels)]),
         ("clear_to", &[pixel, ..]) => self.push([Item::ClearTo(pixel)]),
         ("min_spacing", &[pixels, ..]) => self.push([Item::MinSpacing(pixels)]),
         _ => {}
      }
   }
}

/// The screens an encoded text shows in a box of some lines.
pub fn screens(codes: &[u8], lines: usize, placeholders: &PlaceholderCodes) -> Vec<Vec<Line>> {
   let mut screens = Screens {
      done: Vec::new(),
      shown: vec![Line::new()],
      lines: lines.max(1),
   };
   let mut at = 0;

   while let Some(&code) = codes.get(at).filter(|&&code| code != CODE_END) {
      let next = codes.get(at + 1).copied();
      at += match (code, next) {
         (CODE_NEWLINE, _) => {
            screens.next_line();
            1
         }
         (CODE_PAGE_BREAK, _) => {
            screens.keep();
            screens.restart();
            1
         }
         (CODE_PROMPT, _) => {
            screens.keep();
            1
         }
         (CODE_PLACEHOLDER, Some(argument)) => {
            let text = placeholders.get(&argument).into_iter().flatten();
            screens.push(text.map(|&code| Item::Glyph(code)));
            PLACEHOLDER_CODES
         }
         (CODE_CONTROL, _) => {
            let length = control_length(codes, at);
            let end = (at + length).min(codes.len());
            let arguments = codes.get(at + CONTROL_HEAD..end).unwrap_or(&[]);
            let control = CONTROL_CODES.iter().find(|own| Some(own.byte) == next);
            screens.control(control.map_or("", |own| own.name), arguments);
            length
         }
         _ => {
            screens.push([Item::Glyph(code)]);
            1
         }
      };
   }

   screens.keep();
   screens.done
}

/// What a walk along a screen's lines meets, with where it is.
enum Met {
   /// A glyph.
   Glyph(u8),
   /// Pixels to clear.
   Clear(i64),
}

/// Walks along the lines of a screen as the engine's pen does.
fn walk(font: &CompiledFont, screen: &[Line], pens: &mut Pens, mut meet: impl FnMut(Met, i64, i64, &Pens)) {
   let (mut x, mut y, mut min_spacing) = (0, 0, 0);

   for (number, line) in screen.iter().enumerate() {
      if number > 0 {
         x = 0;
         y += font.line_height as i64;
      }

      for &item in line {
         match item {
            Item::Glyph(code) => {
               meet(Met::Glyph(code), x, y, pens);
               x += pen_after(font, code, min_spacing);
               let gap = min_spacing - glyph_width(font, code);

               if min_spacing > 0 && gap > 0 {
                  meet(Met::Clear(gap), x - gap, y, pens);
               }
            }
            Item::Column(pixel) => x = pixel.into(),
            Item::Row(pixel) => y = pixel.into(),
            Item::Clear(pixels) => {
               if pixels > 0 {
                  meet(Met::Clear(pixels.into()), x, y, pens);
                  x += i64::from(pixels);
               }
            }
            Item::ClearTo(pixel) => {
               let end = i64::from(pixel);

               if end > x {
                  meet(Met::Clear(end - x), x, y, pens);
                  x = end;
               }
            }
            Item::MinSpacing(pixels) => min_spacing = pixels.into(),
            Item::Ink(entry) => pens.ink = entry,
            Item::Shadow(entry) => pens.shadow = entry,
            Item::Background(entry) => pens.background = entry,
         }
      }
   }
}

/// Draws a screen's lines from a place on.
pub fn draw_lines(canvas: &mut Canvas, font: &CompiledFont, screen: &[Line], x: i64, y: i64, pens: &Pens) {
   walk(
      font,
      screen,
      &mut pens.clone(),
      |met, at_x, at_y, pens| match met {
         Met::Glyph(code) => draw_glyph(canvas, font, code, x + at_x, y + at_y, pens),
         Met::Clear(width) if pens.background != 0 => {
            let height = glyph_rows(font) as i64;
            canvas.fill(x + at_x, y + at_y, width, height, pens.color(pens.background));
         }
         Met::Clear(_) => {}
      },
   );
}

/// The width of a line, pixels.
fn line_pixels(font: &CompiledFont, line: &Line) -> i64 {
   let mut widest = 0;
   walk(
      font,
      std::slice::from_ref(line),
      &mut Pens::for_font(),
      |met, x, _, _| {
         let end = match met {
            Met::Glyph(code) => x + advance(font, code),
            Met::Clear(width) => x + width,
         };
         widest = widest.max(end);
      },
   );
   widest
}

/// The height of a screen's lines, pixels.
fn screen_height(font: &CompiledFont, screen: &[Line]) -> i64 {
   let line_height = font.line_height as i64;
   let mut lowest = screen.len() as i64 * line_height;
   walk(font, screen, &mut Pens::for_font(), |met, _, y, _| {
      if matches!(met, Met::Glyph(_)) {
         lowest = lowest.max(y + line_height);
      }
   });
   lowest
}

/// Draws a whole text on a picture of its own size, with some pixels around it.
pub fn render_text(font: &CompiledFont, codes: &[u8], pens: &Pens, margin: i64) -> Canvas {
   let on_new_line = |&code: &u8| match code {
      CODE_PAGE_BREAK | CODE_PROMPT => CODE_NEWLINE,
      code => code,
   };
   let codes: Vec<u8> = codes.iter().map(on_new_line).collect();
   let lines = screens(&codes, codes.len() + 1, &PlaceholderCodes::new())
      .pop()
      .unwrap_or_default();
   let widest = lines
      .iter()
      .map(|line| line_pixels(font, line))
      .max()
      .unwrap_or(0)
      .max(1);
   let side = |pixels: i64| usize::try_from(pixels + margin + margin).unwrap_or(0);
   let mut canvas = Canvas::new(
      side(widest),
      side(screen_height(font, &lines)),
      pens.color(pens.background),
   );
   draw_lines(&mut canvas, font, &lines, margin, margin, pens);
   canvas
}

/// A color as text, or a refusal that names it.
pub fn checked_colors(colors: &[String]) -> Outcome<Vec<String>> {
   colors
      .iter()
      .map(|color| checked_color(color))
      .collect::<Result<_, StudioError>>()
}
