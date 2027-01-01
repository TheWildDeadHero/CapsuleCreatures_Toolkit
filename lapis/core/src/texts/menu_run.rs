//! The engine's menus, run frame by frame for previews: columns, grids and lists of options with their cursor, over
//! keys written as a script.

use std::path::Path;

use super::box_fields::{limits, pens, window_number, window_settings};
use super::box_preview::{BoxFonts, window_picture};
use super::drawing::{Canvas, PlaceholderCodes};
use super::headers::{self, MENU_HEADER, TRIG_HEADER};
use super::menus::{KINDS, MenuNumbers, WRAP_ABOVE, WRAP_ALWAYS, key_bits, numbers, preview_data};
use super::window::{MAX_FRAMES, Window, line_width};
use crate::compilers::colors::Rgb;
use crate::compilers::font_compiler::CompiledFont;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::python_text::words;
use crate::refuse;

use std::collections::BTreeMap;
use std::rc::Rc;

/// The words of a script for the pad's keys, with the keys' names.
const SCRIPT_KEYS: [(&str, &str); 12] = [
   ("a", "A"),
   ("b", "B"),
   ("select", "SELECT"),
   ("start", "START"),
   ("right", "RIGHT"),
   ("left", "LEFT"),
   ("up", "UP"),
   ("down", "DOWN"),
   ("r", "R"),
   ("l", "L"),
   ("x", "X"),
   ("y", "Y"),
];

/// The word for frames without a key.
const WAIT_WORD: &str = "wait";

/// Parts a key from the frames it is held.
const HOLD_MARK: char = '*';

/// Frames a run goes on after an answer.
const FRAMES_AFTER_ANSWER: usize = 1;

/// Most options of a menu when the engine's header does not say.
const DEFAULT_MAX_ITEMS: i64 = 64;

/// Steps of a turn.
const TURN_STEPS: i64 = 256;

/// Steps of a quarter turn.
const QUARTER_STEPS: i64 = 64;

/// Size of 1 in the engine's sine table.
const SINE_ONE: i64 = 16384;

/// Pixels across and down an arrow a preview draws.
const ARROW_BASE: i64 = 7;
/// See [`ARROW_BASE`].
const ARROW_HEIGHT: i64 = 4;

/// Pixels between an arrow and the window.
const ARROW_GAP: i64 = 1;

fn is_count(text: &str) -> bool {
   !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

/// Reads a script of keys: the bits held in each frame. "down*40" holds a key, "a+b" two, "wait 10" none.
pub fn parse_script(text: &str) -> Outcome<Vec<u32>> {
   let text = text.replace(',', " ");
   let mut words = words(&text).into_iter();
   let mut frames = Vec::new();
   // What comes after the longest run is never read.
   let count = |digits: &str| digits.parse().unwrap_or(MAX_FRAMES).min(MAX_FRAMES);

   while let Some(word) = words.next() {
      let word = word.to_lowercase();

      if word == WAIT_WORD {
         let Some(waited) = words.next().filter(|digits| is_count(digits)) else {
            refuse!("wait takes a number of frames");
         };
         frames.extend(vec![0; count(waited)]);
         continue;
      }

      let (held, times) = word.split_once(HOLD_MARK).unwrap_or((&word, ""));

      if !times.is_empty() && !is_count(times) {
         refuse!("{}: KEY*n holds a key n frames", repr_text(&word));
      }

      let key = |name: &str| {
         let found = SCRIPT_KEYS.iter().find(|(own, _)| *own == name);
         found.map(|(_, key)| *key)
      };
      let keys: Option<Vec<&str>> = held.split('+').map(key).collect();
      let Some(keys) = keys else {
         refuse!(
            "{}: the keys are {} (KEY*n holds, wait n waits)",
            repr_text(&word),
            SCRIPT_KEYS.map(|(own, _)| own).join(", ")
         );
      };
      let times = if times.is_empty() { 1 } else { count(times) };
      frames.extend(vec![key_bits(keys); times]);
      frames.push(0);
   }

   Ok(frames)
}

/// The pad's keys in a frame, by their bits.
#[derive(Clone, Copy, Debug, Default)]
struct Keys {
   pressed: u32,
   /// Pressed, or held long enough to count again.
   repeated: u32,
}

/// Tells presses and repeats from held keys.
#[derive(Clone, Copy, Debug)]
struct Pad {
   start: i64,
   every: i64,
   held: u32,
   counter: i64,
}

impl Pad {
   fn read(&mut self, held: u32) -> Keys {
      let pressed = held & !self.held;
      let mut keys = Keys {
         pressed,
         repeated: pressed,
      };

      if held != 0 && held == self.held && self.start != 0 {
         self.counter = (self.counter - 1).max(0);

         if self.counter == 0 {
            keys.repeated = held;
            self.counter = self.every;
         }
      } else {
         self.counter = self.start;
      }

      self.held = held;
      keys
   }
}

/// The first quarter of the engine's sine.
fn sine_table() -> Vec<i64> {
   let text = headers::text(TRIG_HEADER);
   let values = text
      .split_once("kQuarterSineQ14[")
      .and_then(|(_, rest)| rest.split_once('{'))
      .and_then(|(_, rest)| rest.split_once('}'))
      .map_or("", |(values, _)| values);
   values
      .split(',')
      .filter_map(|value| value.trim().parse().ok())
      .collect()
}

/// How far an arrow is from its place at a step of its bounce.
pub fn bounce(amplitude: i64, phase: i64) -> i64 {
   let table = sine_table();
   let step = phase.rem_euclid(TURN_STEPS);
   let (quadrant, at) = (step / QUARTER_STEPS, step % QUARTER_STEPS);
   let place = if quadrant % 2 == 1 { QUARTER_STEPS - at } else { at };
   let Some(&value) = table.get(place as usize) else {
      return 0;
   };
   let value = if quadrant >= 2 { -value } else { value };
   let sine = value / (SINE_ONE / TURN_STEPS);
   sine * amplitude / TURN_STEPS
}

/// What a menu shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
   /// The options' codes.
   pub items: Vec<Vec<u8>>,
   /// The option the cursor starts on.
   pub cursor: i64,
   /// Whether a cancel key answers.
   pub can_cancel: bool,
   /// More than one: a grid.
   pub columns: i64,
   /// Pixels per column of a grid.
   pub option_width: i64,
   /// Rows a list shows; 0 for every option.
   pub shown: i64,
}

/// How a list's step moved it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Moved {
   Not,
   Cursor,
   Scrolled,
}

/// What a menu answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
   /// An option.
   Option(i64),
   /// A cancel key.
   Cancel,
}

/// A menu of the game.
struct Menu {
   window: Window,
   style: MenuNumbers,
   items: Vec<Vec<u8>>,
   count: i64,
   columns: i64,
   rows: i64,
   option_width: i64,
   shown: i64,
   cursor: i64,
   scroll: i64,
   delay: i64,
   can_cancel: bool,
   goes_round: bool,
   /// What it did, by frame.
   events: Vec<(usize, String)>,
   frame: usize,
}

impl Menu {
   fn new(window: Window, style: MenuNumbers, options: &Options) -> Self {
      let most = headers::constants(&[MENU_HEADER])
         .get("kMaxItems")
         .copied()
         .unwrap_or(DEFAULT_MAX_ITEMS);
      let mut items = options.items.clone();
      items.truncate(usize::try_from(most).unwrap_or(0));
      let count = items.len() as i64;
      let columns = options.columns.max(1);
      let is_list = columns == 1 && 0 < options.shown && options.shown < count;
      let shown = if is_list { options.shown } else { count };
      let first = |below: i64| {
         if options.cursor < below { options.cursor } else { 0 }
      };
      let goes_round = columns == 1
         && !is_list
         && match style.wrap {
            WRAP_ALWAYS => true,
            WRAP_ABOVE => count > style.wrap_above,
            _ => false,
         };
      let mut menu = Self {
         window,
         style,
         items,
         count,
         columns,
         rows: count / columns,
         option_width: if columns > 1 { options.option_width } else { 0 },
         shown,
         cursor: first(if is_list { shown } else { count }),
         scroll: 0,
         delay: style.input_delay,
         can_cancel: options.can_cancel,
         goes_round,
         events: Vec::new(),
         frame: 0,
      };
      menu.draw_items(false);
      menu.draw_cursor();

      if menu.is_list() {
         let [.., open] = style.sounds;
         menu.sound("open", open);
      }

      menu
   }

   fn is_list(&self) -> bool {
      self.columns == 1 && self.shown < self.count
   }

   fn sound(&mut self, what: &str, number: i64) {
      if number != 0 {
         self.events.push((self.frame, format!("sound {number} ({what})")));
      }
   }

   fn cursor_place(&self, option: i64) -> (i64, i64) {
      let place = option - self.scroll;
      (
         self.style.cursor_x + place.rem_euclid(self.columns) * self.option_width,
         self.style.top + place.div_euclid(self.columns) * self.style.row_height,
      )
   }

   fn draw_cursor(&mut self) {
      if let Some(cursor) = self.style.cursor {
         let (x, y) = self.cursor_place(self.cursor);
         self.window.print_at(x, y, &[cursor]);
      }
   }

   fn move_cursor(&mut self, option: i64) {
      if self.style.cursor.is_some() {
         let (x, y) = self.cursor_place(self.cursor);
         let background = self.window.background();
         self.window.fill(
            x,
            y,
            self.style.cursor_width,
            self.style.cursor_height,
            background,
         );
      }

      self.cursor = option;
      self.draw_cursor();
   }

   fn draw_items(&mut self, clears: bool) {
      let top = self.style.top;

      if clears {
         let (width, height) = self.window.size();
         let background = self.window.background();
         self
            .window
            .fill(0, top, width as i64, height as i64 - top, background);
      }

      for place in 0..self.shown.min(self.count - self.scroll) {
         let x = self.style.option_x + place % self.columns * self.option_width;
         let y = top + place / self.columns * self.style.row_height;
         let item = usize::try_from(self.scroll + place)
            .ok()
            .and_then(|at| self.items.get(at));

         if let Some(item) = item.cloned() {
            self.window.print_at(x, y, &item);
         }
      }
   }

   /// Moves a list: its cursor stays near the middle while there are options to scroll to.
   fn list_step(&mut self, down: bool) -> Moved {
      let row = self.cursor - self.scroll;
      let shown = self.shown;
      let half = shown / 2 + shown % 2;

      if down {
         let stop = if shown == 1 { 0 } else { half };

         if self.scroll == self.count - shown || row < stop {
            if row == shown - 1 {
               return Moved::Not;
            }

            self.move_cursor(self.cursor + 1);
            return Moved::Cursor;
         }

         self.scroll += 1;
         self.cursor = self.scroll + stop;
      } else {
         let stop = if shown == 1 { 0 } else { shown - half - 1 };

         if self.scroll == 0 || row > stop {
            if row == 0 {
               return Moved::Not;
            }

            self.move_cursor(self.cursor - 1);
            return Moved::Cursor;
         }

         self.scroll -= 1;
         self.cursor = self.scroll + stop;
      }

      self.draw_items(true);
      self.draw_cursor();
      Moved::Scrolled
   }

   fn column_step(&mut self, down: bool) -> bool {
      let old = self.cursor;
      let next = match (down, self.goes_round) {
         (true, _) if old + 1 < self.count => old + 1,
         (true, true) => 0,
         (false, _) if old > 0 => old - 1,
         (false, true) => self.count - 1,
         _ => old,
      };
      self.move_cursor(next);
      next != old
   }

   fn grid_step(&mut self, across: i64, down: i64) -> bool {
      let old = self.cursor;
      let (column, row) = (old % self.columns, old / self.columns);
      let mut next = old;

      if (0..self.columns).contains(&(column + across)) {
         next += across;
      }

      if (0..self.rows).contains(&(row + down)) {
         next += self.columns * down;
      }

      if next >= self.count {
         return false;
      }

      self.move_cursor(next);
      next != old
   }

   fn step(&mut self, across: i64, down: i64) {
      let has_moved = if self.columns > 1 {
         self.grid_step(across, down)
      } else if self.is_list() {
         self.list_step(down > 0) != Moved::Not
      } else {
         self.column_step(down > 0)
      };

      if has_moved || (self.style.always_sounds && !self.is_list()) {
         let [sound, ..] = self.style.sounds;
         self.sound("move", sound);
      }
   }

   fn is_direction(&self, keys: Keys, key: &str) -> bool {
      let bits = if self.style.moves_repeat {
         keys.repeated
      } else {
         keys.pressed
      };
      bits & key_bits([key]) != 0
   }

   /// What the keys answer, and whether one of them was a key that answers.
   fn answer(&mut self, keys: Keys) -> (bool, Option<Answer>) {
      let [_, choose, cancel, _] = self.style.sounds;

      if keys.pressed & key_bits(["A"]) != 0 {
         self.sound("choose", choose);
         return (true, Some(Answer::Option(self.cursor)));
      }

      if keys.pressed & self.style.cancel_keys == 0 {
         return (false, None);
      }

      if self.can_cancel {
         self.sound("cancel", cancel);
      }

      (true, self.can_cancel.then_some(Answer::Cancel))
   }

   fn update(&mut self, keys: Keys) -> Option<Answer> {
      const DIRECTIONS: [(&str, i64, i64); 4] =
         [("UP", 0, -1), ("DOWN", 0, 1), ("LEFT", -1, 0), ("RIGHT", 1, 0)];

      if self.delay > 0 {
         self.delay -= 1;
         return None;
      }

      if self.style.takes_every_key {
         for (key, across, down) in DIRECTIONS.into_iter().take(2) {
            if self.is_direction(keys, key) {
               self.step(across, down);
            }
         }

         return self.answer(keys).1;
      }

      let (is_done, answer) = self.answer(keys);

      if is_done {
         return answer;
      }

      let pressed = DIRECTIONS
         .into_iter()
         .find(|(key, across, _)| (*across == 0 || self.columns > 1) && self.is_direction(keys, key));

      if let Some((_, across, down)) = pressed {
         self.step(across, down);
      }

      None
   }
}

/// A list's arrows in a frame: how far each is from its place, when it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arrows {
   /// The arrow above the window.
   pub up: Option<i64>,
   /// The one below it.
   pub down: Option<i64>,
}

/// A menu shown from its first frame to the last key.
#[derive(Clone, Debug, Default)]
pub struct MenuRun {
   /// The window's size, pixels.
   pub size: (usize, usize),
   /// The window's palette entries after each frame.
   pub frames: Vec<Rc<[u8]>>,
   /// The option under the cursor in each frame.
   pub cursors: Vec<i64>,
   /// The first option shown in each frame.
   pub scrolls: Vec<i64>,
   /// A list's arrows in each frame.
   pub arrows: Vec<Arrows>,
   /// What happened, by frame.
   pub events: Vec<(usize, String)>,
   /// What was answered, and in which frame.
   pub answer: Option<(Answer, usize)>,
   /// The style, its window fitted to the options.
   pub style: Json,
}

impl MenuRun {
   /// A frame the run has, near the one asked for.
   pub fn frame_at(&self, frame: i64) -> usize {
      frame.clamp(0, (self.frames.len() as i64 - 1).max(0)) as usize
   }

   /// What happened, for the user.
   pub fn describe(&self) -> String {
      let said: Vec<String> = self
         .events
         .iter()
         .map(|(frame, text)| format!("{frame}: {text}"))
         .collect();
      let said = if said.is_empty() {
         "nothing happened".to_string()
      } else {
         said.join("; ")
      };
      format!("{} frames; {said}", self.frames.len().saturating_sub(1))
   }

   fn keep(&mut self, menu: &Menu, arrows: Option<Arrows>) {
      let shown = menu.window.pixels();
      let same = self.frames.last().filter(|last| **last == shown).cloned();
      self.frames.push(same.unwrap_or(shown));
      self.cursors.push(menu.cursor);
      self.scrolls.push(menu.scroll);
      self.arrows.extend(arrows);
   }
}

fn preview_number(preview: &Json, key: &str) -> i64 {
   preview.integer(key).unwrap_or(0)
}

/// Cells that hold some pixels.
fn cells(pixels: i64, tile: i64) -> i64 {
   -(-pixels).div_euclid(tile)
}

fn widest(font: &CompiledFont, items: &[Vec<u8>]) -> i64 {
   let widths = items
      .iter()
      .map(|codes| line_width(font, codes, &PlaceholderCodes::new()));
   widths.max().unwrap_or(0)
}

/// The options a style's preview shows.
pub fn preview_options(style: &Json, items: Vec<Vec<u8>>, font: &CompiledFont) -> Outcome<Options> {
   let preview = preview_data(style);
   let mut options = Options {
      cursor: preview_number(&preview, "cursor"),
      can_cancel: preview.get("cancel").is_none_or(Json::is_true),
      columns: 1,
      items,
      ..Options::default()
   };

   match preview.text("kind").unwrap_or(KINDS[0]) {
      "grid" => {
         let tile = limits()?.tile;
         let own = preview_number(&preview, "option_width");
         let needed = numbers(style).option_x + widest(font, &options.items);
         options.columns = preview_number(&preview, "columns").max(1);
         options.option_width = if own == 0 { cells(needed, tile) * tile } else { own };
      }
      "list" => options.shown = preview_number(&preview, "shown"),
      _ => {}
   }

   Ok(options)
}

/// A style with its window where the preview puts it, and as large as the options when it fits itself to them.
fn fitted_style(style: &Json, options: &Options, font: &CompiledFont) -> Outcome<Json> {
   let mut fitted = style.clone();
   let preview = preview_data(style);
   let window = fitted.object_or_new("window");

   for key in ["x", "y"] {
      if let Some(value) = preview.integer(key) {
         window.set(key, value);
      }
   }

   let has_no_size = window_number(style, "width") * window_number(style, "height") <= 1;
   let fits = preview.get("fit").map_or(has_no_size, Json::is_true);

   if !fits || options.items.is_empty() {
      return Ok(fitted);
   }

   let menu = numbers(style);
   let tile = limits()?.tile;
   let columns = options.columns.max(1);
   let count = options.items.len() as i64;
   let rows = if columns == 1 && (1..count).contains(&options.shown) {
      options.shown
   } else {
      cells(count, columns)
   };
   let across = if columns > 1 {
      options.option_width * columns
   } else {
      widest(font, &options.items)
   };
   let down = menu.top + rows * menu.row_height.max(font.line_height as i64);
   window.set("width", cells(menu.option_x + across, tile).max(1));
   window.set("height", cells(down, tile).max(1));
   Ok(fitted)
}

/// Runs a style's menu over the keys of its preview.
pub fn run(
   style: &Json,
   font: &Rc<CompiledFont>,
   items: Vec<Vec<u8>>,
   placeholders: &PlaceholderCodes,
   folder: &Path,
) -> Outcome<MenuRun> {
   let preview = preview_data(style);
   let options = preview_options(style, items, font)?;
   let fitted = fitted_style(style, &options, font)?;
   let menu_style = numbers(style);
   let fonts = BoxFonts {
      font: font.clone(),
      controls: BTreeMap::new(),
   };
   let window = Window::new(
      window_settings(&fitted, folder),
      fonts.font,
      fonts.controls,
      placeholders.clone(),
   );
   let mut run = MenuRun {
      size: window.size(),
      style: fitted,
      ..MenuRun::default()
   };
   let mut menu = Menu::new(window, menu_style, &options);
   let has_arrows = menu.is_list() && menu_style.has_arrows;
   let mut arrows = has_arrows.then(Arrows::default);
   let mut phases = (0, 0);
   let repeat: Vec<i64> = preview
      .entries("repeat")
      .iter()
      .filter_map(Json::as_integer)
      .collect();
   let mut pad = Pad {
      start: repeat.first().copied().unwrap_or(0),
      every: repeat.get(1).copied().unwrap_or(0),
      held: 0,
      counter: 0,
   };
   run.keep(&menu, arrows);
   let keys = parse_script(preview.text("script").unwrap_or_default())?;
   let mut after = 0;

   for (frame, held) in (1..=MAX_FRAMES).zip(keys) {
      if after > FRAMES_AFTER_ANSWER {
         break;
      }

      menu.frame = frame;
      let keys = pad.read(held);

      if run.answer.is_some() {
         after += 1;
      } else if let Some(answer) = menu.update(keys) {
         run.answer = Some((answer, frame));
         let said = match answer {
            Answer::Cancel => "cancel".to_string(),
            Answer::Option(option) => format!("chose option {option}"),
         };
         menu.events.push((frame, said));
      }

      // The arrows appear a frame after the menu.
      if let Some(shown) = arrows.as_mut().filter(|_| frame > 1) {
         let (amplitude, speed) = (menu_style.arrow_amplitude, menu_style.arrow_speed);
         shown.up = (menu.scroll != 0).then(|| bounce(amplitude, phases.0));
         shown.down = (menu.scroll != menu.count - menu.shown).then(|| bounce(amplitude, phases.1));
         phases.0 = (phases.0 + speed) % TURN_STEPS;
         phases.1 = (phases.1 - speed) % TURN_STEPS;
      }

      run.keep(&menu, arrows);
   }

   run.events = menu.events;
   Ok(run)
}

/// The screen with a frame of a menu.
pub fn picture(run: &MenuRun, frame: i64, folder: &Path) -> Outcome<Canvas> {
   let frame = run.frame_at(frame);
   let shown = run.frames.get(frame).map(|pixels| (run.size, &pixels[..]));
   let mut canvas = window_picture(&run.style, shown, folder)?;
   let Some(arrows) = run.arrows.get(frame) else {
      return Ok(canvas);
   };
   let tile = limits()?.tile;
   let pens = pens(&run.style);
   let ink = pens.color(pens.ink);
   let (width, height) = (run.size.0 as i64, run.size.1 as i64);
   let (x, y) = (
      window_number(&run.style, "x") * tile,
      window_number(&run.style, "y") * tile,
   );
   let center = x + width / 2;

   if let Some(shift) = arrows.up {
      let top = y - ARROW_GAP - ARROW_HEIGHT + shift;
      draw_arrow(&mut canvas, center, top, true, ink);
   }

   if let Some(shift) = arrows.down {
      draw_arrow(&mut canvas, center, y + height + ARROW_GAP + shift, false, ink);
   }

   Ok(canvas)
}

fn draw_arrow(canvas: &mut Canvas, center: i64, top: i64, points_up: bool, color: Rgb) {
   for row in 0..ARROW_HEIGHT {
      let span = if points_up { row } else { ARROW_HEIGHT - 1 - row };
      let span = span.min(ARROW_BASE / 2);

      for x in center - span..=center + span {
         canvas.put(x, top + row, color);
      }
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_scripts() {
      let down = key_bits(["DOWN"]);
      assert_eq!(
         parse_script("down*2, wait 1 A").expect("valid"),
         [down, down, 0, 0, 1, 0]
      );
      assert!(parse_script("wait").is_err());
      assert!(parse_script("jump").is_err());
   }

   #[test]
   fn held_keys_repeat() {
      let mut pad = Pad {
         start: 2,
         every: 1,
         held: 0,
         counter: 0,
      };
      let repeated: Vec<u32> = [1, 1, 1, 1].map(|held| pad.read(held).repeated).to_vec();
      assert_eq!(repeated, [1, 0, 1, 1]);
   }
}
