//! The engine's text window, run frame by frame for previews: it types a text as the game does, with the waits, the
//! arrow, the scrolling, the fonts and the controls of its printer.

mod counter;
mod run;
mod settings;

use std::collections::BTreeMap;
use std::rc::Rc;

use super::drawing::{self, PIXEL_INK, PIXEL_SHADOW, PlaceholderCodes};
use super::headers;
use crate::compilers::assets::text_box::{ARROW_WIDTH, ArrowImage};
use crate::compilers::controls::{CONTROL_CODES, CONTROL_HEAD};
use crate::compilers::font_compiler::CompiledFont;
use crate::compilers::text_encoder::{
   CODE_CONTROL, CODE_END, CODE_NEWLINE, CODE_PAGE_BREAK, CODE_PLACEHOLDER, CODE_PROMPT, FIRST_FIELD_ARGUMENT,
};

pub use run::{KeyPolicy, Run, run};
pub use settings::{Speedup, Storage, Typing, WindowSettings};

/// Pixels per side of a cell.
pub const TILE_PIXELS: i64 = 8;

/// Most cells a window covers when the engine's header does not say.
const DEFAULT_MAX_TILES: i64 = 256;

/// Bytes of a window's tile.
pub const TILE_BYTES: i64 = 32;

/// Frames the arrow glyph shows, and hides, when the engine's source does not say.
const DEFAULT_BLINK_FRAMES: i64 = 16;

/// The source of the engine's text window.
const WINDOW_SOURCE: &str = "src/text/window.cpp";

/// Shown and hidden.
const BLINK_PHASES: i64 = 2;

/// Values a blink counter goes through.
const BLINK_COUNTS: i64 = 256;

/// Most codes the engine reads in a frame.
const MAX_CODES_PER_FRAME: usize = 4096;

/// Pixels across an arrow image.
pub const ARROW_IMAGE_WIDTH: usize = ARROW_WIDTH;

/// Frames a run goes on when its text does not end.
pub const MAX_FRAMES: usize = 3600;

/// Frames a preview waits before it presses a button.
const PRESS_AFTER: usize = 30;

/// Frames a held button is up before it is pressed again.
const RELEASE_FRAMES: usize = 1;

/// Bits of a byte.
const BYTE_BITS: u32 = 8;

/// Most cells one window covers.
pub fn max_tiles() -> i64 {
   headers::constants(&[headers::WINDOW_HEADER])
      .get("kMaxTiles")
      .copied()
      .unwrap_or(DEFAULT_MAX_TILES)
}

/// The name of the control a byte names.
fn control_name(byte: u8) -> Option<&'static str> {
   CONTROL_CODES
      .iter()
      .find(|control| control.byte == byte)
      .map(|control| control.name)
}

fn code_at(codes: &[u8], at: usize) -> u8 {
   codes.get(at).copied().unwrap_or(CODE_END)
}

/// The codes a control or a placeholder takes, cut where the text ends.
fn escape_length(codes: &[u8], at: usize) -> usize {
   let next = code_at(codes, at + 1);

   if next == CODE_END {
      return 1;
   }

   let control = CONTROL_CODES.iter().find(|control| control.byte == next);
   let arguments = control
      .filter(|_| code_at(codes, at) == CODE_CONTROL)
      .map_or(0, |control| control.argument_bytes());
   let length = CONTROL_HEAD + arguments;
   (CONTROL_HEAD..length)
      .find(|&offset| code_at(codes, at + offset) == CODE_END)
      .unwrap_or(length)
}

/// Whether two codes are a placeholder of the game's own.
fn is_field(code: u8, argument: u8) -> bool {
   code == CODE_PLACEHOLDER && argument != CODE_END && argument >= FIRST_FIELD_ARGUMENT
}

/// The width of a text's first line, pixels, as the engine measures it.
pub fn line_width(font: &CompiledFont, codes: &[u8], placeholders: &PlaceholderCodes) -> i64 {
   measure(font, codes, placeholders, &mut 0)
}

fn measure(font: &CompiledFont, codes: &[u8], placeholders: &PlaceholderCodes, min_spacing: &mut i64) -> i64 {
   let mut width = 0;
   let mut at = 0;

   loop {
      let code = code_at(codes, at);
      let next = code_at(codes, at + 1);

      if matches!(code, CODE_END | CODE_NEWLINE | CODE_PAGE_BREAK) {
         return width;
      }

      if is_field(code, next) {
         let text = placeholders.get(&next).map_or(&[][..], Vec::as_slice);
         width += measure(font, text, placeholders, min_spacing);
      }

      if code == CODE_CONTROL && next != CODE_END {
         let argument = i64::from(code_at(codes, at + CONTROL_HEAD));

         match control_name(next) {
            Some("clear") => width += argument,
            Some("skip_to") => width = argument,
            Some("clear_to") => width = width.max(argument),
            Some("min_spacing") => *min_spacing = argument,
            _ => {}
         }
      }

      if matches!(code, CODE_CONTROL | CODE_PLACEHOLDER) {
         at += escape_length(codes, at);
         continue;
      }

      let is_glyph = code >= font.first && usize::from(code - font.first) < font.widths.len();

      if is_glyph && *min_spacing > 0 {
         width += drawing::glyph_width(font, code).max(*min_spacing);
      } else if is_glyph {
         width += drawing::advance(font, code);
      }

      at += 1;
   }
}

/// A sound a text asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundCall {
   /// The frame.
   pub frame: usize,
   /// The control.
   pub name: &'static str,
   /// The sound's or the music's number.
   pub number: u16,
}

/// What a window's text waits for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pause {
   /// Nothing: it types, or it is done.
   #[default]
   None,
   /// A button, then it goes on.
   Prompt,
   /// A button, then the window is cleared.
   Page,
   /// A button, then it scrolls a line.
   Scroll,
   /// The end of a scroll.
   Scrolling,
   /// A button, without the arrow.
   Button,
   /// Some frames.
   Frames,
   /// The end of a sound effect.
   Sound,
}

impl Pause {
   /// Whether it waits for a button.
   fn takes_button(self) -> bool {
      self.shows_arrow() || self == Self::Button
   }

   /// Whether the arrow shows meanwhile.
   fn shows_arrow(self) -> bool {
      matches!(self, Self::Prompt | Self::Page | Self::Scroll)
   }

   /// Whether the frame that begins it reads nothing more.
   fn ends_frame(self) -> bool {
      matches!(self, Self::Button | Self::Scroll | Self::Sound)
   }
}

/// Where a text is read.
#[derive(Clone, Debug)]
struct Reader {
   codes: Rc<[u8]>,
   at: usize,
}

/// A text window of the game.
pub struct Window {
   settings: WindowSettings,
   font: Rc<CompiledFont>,
   fonts: BTreeMap<i64, Rc<CompiledFont>>,
   placeholders: PlaceholderCodes,
   width: i64,
   height: i64,
   pixels: Rc<[u8]>,
   text: Option<Reader>,
   /// Where the text goes on after a placeholder's.
   resume: Option<Reader>,
   pen_x: i64,
   line_y: i64,
   line: i64,
   ink: u8,
   shadow: u8,
   background: u8,
   pause: Pause,
   pause_frames: i64,
   timer: i64,
   lead: i64,
   is_sped_up: bool,
   /// The font glyphs are drawn in now.
   glyphs: Rc<CompiledFont>,
   scrolled: i64,
   blink: i64,
   blink_frames: i64,
   is_arrow_shown: bool,
   arrow_step: usize,
   arrow_wait: usize,
   is_instant: bool,
   start: (i64, i64),
   min_spacing: i64,
   frame: usize,
   sounds: Vec<SoundCall>,
}

impl Window {
   /// Opens a window. The fonts are those its font control chooses from.
   pub fn new(
      settings: WindowSettings,
      font: Rc<CompiledFont>,
      fonts: BTreeMap<i64, Rc<CompiledFont>>,
      placeholders: PlaceholderCodes,
   ) -> Self {
      let cells_across = settings.width.max(0);
      let most = max_tiles();
      let cells_down = if cells_across.saturating_mul(settings.height.max(0)) > most {
         most / cells_across.max(1)
      } else {
         settings.height.max(0)
      };
      let (width, height) = (cells_across * TILE_PIXELS, cells_down * TILE_PIXELS);
      let blink_frames = headers::constants(&[WINDOW_SOURCE])
         .get("kArrowBlinkFrames")
         .copied()
         .filter(|&frames| frames > 0)
         .unwrap_or(DEFAULT_BLINK_FRAMES);
      let mut window = Self {
         font: font.clone(),
         fonts,
         placeholders,
         width,
         height,
         pixels: vec![0; (width * height) as usize].into(),
         text: None,
         resume: None,
         pen_x: 0,
         line_y: 0,
         line: 0,
         ink: settings.ink,
         shadow: settings.shadow,
         background: settings.background,
         pause: Pause::None,
         pause_frames: 0,
         timer: 0,
         lead: 0,
         is_sped_up: false,
         glyphs: font,
         scrolled: 0,
         blink: 0,
         blink_frames,
         is_arrow_shown: false,
         arrow_step: 0,
         arrow_wait: 0,
         is_instant: false,
         start: (settings.left, settings.top),
         min_spacing: 0,
         frame: 0,
         sounds: Vec::new(),
         settings,
      };
      window.clear_all();
      window
   }

   /// Its size, pixels.
   pub fn size(&self) -> (usize, usize) {
      (self.width as usize, self.height as usize)
   }

   /// Its palette entries now, rows first.
   pub fn pixels(&self) -> Rc<[u8]> {
      self.pixels.clone()
   }

   /// The entry its settings give the background.
   pub fn background(&self) -> u8 {
      self.settings.background
   }

   /// The sounds asked for so far.
   pub fn sounds(&self) -> &[SoundCall] {
      &self.sounds
   }

   /// Whether it has any pixels.
   pub fn is_open(&self) -> bool {
      self.width > 0 && self.height > 0
   }

   fn pixels_mut(&mut self) -> &mut [u8] {
      Rc::make_mut(&mut self.pixels)
   }

   fn put(&mut self, x: i64, y: i64, entry: u8) {
      if (0..self.width).contains(&x) && (0..self.height).contains(&y) {
         let at = (y * self.width + x) as usize;
         self.pixels_mut()[at] = entry;
      }
   }

   /// Fills a rectangle with an entry.
   pub fn fill(&mut self, x: i64, y: i64, w: i64, h: i64, entry: u8) {
      for y in y.max(0)..(y + h).min(self.height) {
         for x in x.max(0)..(x + w).min(self.width) {
            self.put(x, y, entry);
         }
      }
   }

   fn draw_glyph(&mut self, font: &Rc<CompiledFont>, code: u8, x: i64, y: i64) {
      for (column, row, value) in drawing::drawn_pixels(font, code) {
         let entry = match value {
            PIXEL_INK => self.ink,
            PIXEL_SHADOW => self.shadow,
            _ => self.background,
         };

         if entry != 0 {
            self.put(x + column, y + row, entry);
         }
      }
   }

   /// Clears some pixels at the pen, as high as a glyph.
   fn clear_span(&mut self, width: i64) {
      if self.background != 0 {
         let rows = drawing::glyph_rows(&self.glyphs) as i64;
         self.fill(self.pen_x, self.line_y, width, rows, self.background);
      }
   }

   fn print_glyph(&mut self, code: u8) {
      let glyphs = self.glyphs.clone();
      self.draw_glyph(&glyphs, code, self.pen_x, self.line_y);

      if self.min_spacing == 0 {
         self.pen_x += drawing::advance(&glyphs, code);
         return;
      }

      let width = drawing::glyph_width(&glyphs, code);
      let gap = self.min_spacing - width;
      self.pen_x += width;

      if gap > 0 {
         self.clear_span(gap);
         self.pen_x += gap;
      }
   }

   fn clear_all(&mut self) {
      let background = self.background;
      self.pixels_mut().fill(background);
      (self.pen_x, self.line_y) = self.start;
      self.line = 0;
      self.is_arrow_shown = false;
   }

   fn show_arrow(&mut self, on: bool) {
      let Some(arrow) = self.settings.arrow else {
         return;
      };

      if on == self.is_arrow_shown {
         return;
      }

      let font = self.font.clone();
      let width = drawing::advance(&font, arrow);
      let x = self.width - width - self.settings.left;
      self.fill(x, self.line_y, width, font.cell.1 as i64, self.background);

      if on {
         self.draw_glyph(&font, arrow, x, self.line_y);
      }

      self.is_arrow_shown = on;
   }

   /// Clears the window and begins a text.
   pub fn print(&mut self, codes: &[u8]) {
      if !self.is_open() {
         return;
      }

      self.ink = self.settings.ink;
      self.shadow = self.settings.shadow;
      self.background = self.settings.background;
      self.start = (self.settings.left, self.settings.top);
      self.min_spacing = 0;
      self.clear_all();
      self.text = Some(Reader {
         codes: codes.into(),
         at: 0,
      });
      self.resume = None;
      self.pause = Pause::None;
      self.timer = 0;
      self.lead = self.settings.lead_frames;
      self.is_sped_up = false;
      self.glyphs = self.font.clone();
      self.arrow_step = 0;
      self.arrow_wait = 0;
      self.is_instant = self.settings.typing == Typing::Interval && self.settings.frames_per_char == 0;

      if self.is_instant {
         self.type_codes(true);
      }
   }

   /// The code some places ahead.
   fn code(&self, ahead: usize) -> u8 {
      self
         .text
         .as_ref()
         .map_or(CODE_END, |text| code_at(&text.codes, text.at + ahead))
   }

   fn skip(&mut self, codes: usize) {
      if let Some(text) = &mut self.text {
         text.at += codes;
      }
   }

   fn skip_escape(&mut self) {
      if let Some(text) = &mut self.text {
         text.at += escape_length(&text.codes, text.at);
      }
   }

   fn is_at_field(&self) -> bool {
      self.resume.is_none() && is_field(self.code(0), self.code(1))
   }

   /// Goes on in a placeholder's text.
   fn expand(&mut self) {
      let codes = self.placeholders.get(&self.code(1)).cloned().unwrap_or_default();
      self.skip(CONTROL_HEAD);
      self.resume = self.text.replace(Reader {
         codes: codes.into(),
         at: 0,
      });
   }

   /// Does what the control at the reader says. Tells whether it drew something that takes a glyph's time.
   fn control(&mut self) -> bool {
      let argument = self.code(CONTROL_HEAD);
      let pixel = i64::from(argument);
      let (start_x, start_y) = self.start;
      let Some(name) = control_name(self.code(1)) else {
         return false;
      };

      match name {
         "color" => self.ink = argument,
         "highlight" => self.background = argument,
         "shadow" => self.shadow = argument,
         "colors" => {
            self.ink = argument;
            self.background = self.code(CONTROL_HEAD + 1);
            self.shadow = self.code(CONTROL_HEAD + 2);
         }
         "pause" if !self.is_instant => {
            self.pause_frames = pixel;
            self.pause = Pause::Frames;
            self.timer = 0;
         }
         "wait_button" => self.pause = Pause::Button,
         "scroll" => self.pause = Pause::Scroll,
         "shift_right" | "skip_to" => self.pen_x = start_x + pixel,
         "shift_down" => self.line_y = start_y + pixel,
         "fill" => {
            self.fill(0, 0, self.width, self.height, self.background);
            (self.pen_x, self.line_y) = self.start;
            self.line = 0;
         }
         "clear" => return self.clear_ahead(pixel),
         "clear_to" => return self.clear_ahead(start_x + pixel - self.pen_x),
         "min_spacing" => self.min_spacing = pixel,
         "font" => {
            if let Some(font) = self.fonts.get(&pixel) {
               self.glyphs = font.clone();
            }
         }
         "reset_font" => self.glyphs = self.font.clone(),
         "se" | "bgm" => {
            let high = self.code(CONTROL_HEAD + 1);
            self.call_sound(name, u16::from(argument) | u16::from(high) << BYTE_BITS);
         }
         "pause_music" | "resume_music" => self.call_sound(name, 0),
         "wait_se" => self.pause = Pause::Sound,
         _ => {}
      }

      false
   }

   fn call_sound(&mut self, name: &'static str, number: u16) {
      self.sounds.push(SoundCall {
         frame: self.frame,
         name,
         number,
      });
   }

   fn clear_ahead(&mut self, width: i64) -> bool {
      if width > 0 {
         self.clear_span(width);
         self.pen_x += width;
      }

      width > 0
   }

   fn new_line(&mut self) {
      self.pen_x = self.start.0;

      if self.line + 1 < self.settings.lines {
         self.line += 1;
         self.line_y += self.font.line_height as i64;
         return;
      }

      self.pause = Pause::Scrolling;
      self.scrolled = 0;
   }

   /// Scrolls a frame's pixels. Tells whether the line was scrolled already.
   fn scroll_pixels(&mut self) -> bool {
      let left = self.font.line_height as i64 - self.scrolled;

      if left <= 0 {
         return true;
      }

      let speed = self.settings.scroll_speed;
      let step = if speed == 0 || speed > left { left } else { speed };
      let moved = (step.clamp(0, self.height) * self.width) as usize;
      let background = self.background;
      let pixels = self.pixels_mut();
      let end = pixels.len();
      pixels.copy_within(moved.., 0);
      pixels[end - moved..].fill(background);
      self.scrolled += step;
      false
   }

   /// Goes on after a placeholder's text, or ends the text. Tells whether it goes on.
   fn end_or_resume(&mut self) -> bool {
      self.text = self.resume.take();
      self.text.is_some()
   }

   fn is_reading(&self) -> bool {
      self.text.is_some() && self.pause == Pause::None
   }

   /// Types one glyph, or everything up to the next pause.
   fn type_codes(&mut self, all: bool) {
      while self.is_reading() {
         let code = self.code(0);

         if code == CODE_END {
            if self.end_or_resume() {
               continue;
            }

            return;
         }

         if self.is_at_field() {
            self.expand();
            continue;
         }

         if matches!(code, CODE_CONTROL | CODE_PLACEHOLDER) {
            let drew = code == CODE_CONTROL && self.code(1) != CODE_END && self.control();
            self.skip_escape();

            if drew && !all {
               return;
            }

            continue;
         }

         self.skip(1);

         match code {
            CODE_NEWLINE => self.new_line(),
            CODE_PROMPT => self.pause = Pause::Prompt,
            CODE_PAGE_BREAK => self.pause = Pause::Page,
            _ => {
               self.print_glyph(code);

               if !all {
                  return;
               }
            }
         }
      }
   }

   fn step_arrow_image(&mut self, arrow: &ArrowImage) {
      if arrow.steps.is_empty() {
         return;
      }

      if self.arrow_wait > 0 {
         self.arrow_wait -= 1;
         return;
      }

      let (x, y) = (self.pen_x, self.line_y);
      self.fill(
         x,
         y,
         ARROW_IMAGE_WIDTH as i64,
         arrow.height as i64,
         self.background,
      );
      let first = arrow.steps[self.arrow_step % arrow.steps.len()];

      for (column, row, entry) in arrow_pixels(arrow, first) {
         self.put(x + column, y + row, entry);
      }

      self.is_arrow_shown = true;
      self.arrow_wait = arrow.delay;
      self.arrow_step = (self.arrow_step + 1) % arrow.steps.len();
   }

   fn wait_with_arrow(&mut self, is_pressed: bool) {
      let image = self.settings.arrow_image.clone();

      match &image {
         Some(arrow) => self.step_arrow_image(arrow),
         None => {
            self.blink = (self.blink + 1) % BLINK_COUNTS;
            self.show_arrow(self.blink / self.blink_frames % BLINK_PHASES == 0);
         }
      }

      if !is_pressed {
         return;
      }

      match &image {
         Some(arrow) => {
            if self.is_arrow_shown {
               let (width, height) = (ARROW_IMAGE_WIDTH as i64, arrow.height as i64);
               self.fill(self.pen_x, self.line_y, width, height, self.background);
            }

            self.is_arrow_shown = false;
            self.arrow_step = 0;
            self.arrow_wait = 0;
         }
         None => self.show_arrow(false),
      }

      match self.pause {
         Pause::Page => {
            self.clear_all();
            self.pause = Pause::None;
         }
         Pause::Scroll => {
            self.pause = Pause::Scrolling;
            self.scrolled = 0;
            self.pen_x = self.start.0;
         }
         _ => self.pause = Pause::None,
      }

      self.blink = 0;
   }

   /// Runs a frame: whether a button went down in it, and whether one is held.
   pub fn update(&mut self, is_pressed: bool, is_held: bool) {
      if !self.is_open() {
         return;
      }

      self.frame += 1;

      if self.settings.typing == Typing::Counter {
         self.counter_frame(is_pressed, is_held);
         return;
      }

      let mut has_sound_ended = false;

      match self.pause {
         Pause::None => {}
         Pause::Prompt | Pause::Page | Pause::Scroll => self.wait_with_arrow(is_pressed),
         Pause::Button => {
            if is_pressed {
               self.pause = Pause::None;
            }
         }
         Pause::Scrolling => {
            self.scroll_pixels();

            if self.scrolled >= self.font.line_height as i64 {
               self.pause = Pause::None;
               self.pen_x = self.start.0;
            }
         }
         Pause::Frames => {
            self.pause_frames = (self.pause_frames - 1).max(0);

            if self.pause_frames == 0 {
               self.pause = Pause::None;
            }
         }
         Pause::Sound => {
            self.pause = Pause::None;
            has_sound_ended = true;
         }
      }

      if !self.is_reading() || has_sound_ended {
         return;
      }

      if self.is_instant || is_held {
         self.type_codes(true);
      } else if self.timer > 0 {
         self.timer -= 1;
      } else {
         self.type_codes(false);
         self.timer = (self.settings.frames_per_char - 1).max(0);
      }
   }

   /// Whether its text goes on.
   pub fn is_busy(&self) -> bool {
      self.is_open() && (self.text.is_some() || self.pause != Pause::None)
   }

   /// Whether it waits for a button.
   pub fn is_waiting(&self) -> bool {
      self.is_open() && self.pause.takes_button()
   }

   /// Prints a text at once at a place, over what is there.
   pub fn print_at(&mut self, x: i64, y: i64, codes: &[u8]) {
      if !self.is_open() {
         return;
      }

      (self.pen_x, self.line_y) = (x, y);
      self.start = (x, y);
      self.min_spacing = 0;
      self.glyphs = self.font.clone();
      let kept = (self.text.take(), self.resume.take(), self.pause);
      self.text = Some(Reader {
         codes: codes.into(),
         at: 0,
      });
      self.pause = Pause::None;

      while self.text.is_some() {
         let code = self.code(0);

         if code == CODE_END {
            self.end_or_resume();
         } else if self.is_at_field() {
            self.expand();
         } else if matches!(code, CODE_CONTROL | CODE_PLACEHOLDER) {
            if code == CODE_CONTROL && self.code(1) != CODE_END {
               self.control();
               self.pause = Pause::None;
            }

            self.skip_escape();
         } else {
            self.skip(1);

            match code {
               CODE_NEWLINE => {
                  self.pen_x = x;
                  self.line_y += self.font.line_height as i64;
               }
               CODE_PROMPT | CODE_PAGE_BREAK => {}
               _ => self.print_glyph(code),
            }
         }
      }

      self.glyphs = self.font.clone();
      (self.text, self.resume, self.pause) = kept;
   }
}

/// The pixels of a step of an arrow image that are not see-through: column, row and entry.
pub fn arrow_pixels(arrow: &ArrowImage, first_row: usize) -> impl Iterator<Item = (i64, i64, u8)> {
   let rows = arrow.image.indices.chunks(arrow.image.w.max(1)).skip(first_row);
   rows
      .take(arrow.height)
      .enumerate()
      .flat_map(|(row, pixels)| {
         let pixels = pixels.iter().enumerate();
         pixels.map(move |(column, &entry)| (column as i64, row as i64, entry))
      })
      .filter(|&(.., entry)| entry != 0)
}
