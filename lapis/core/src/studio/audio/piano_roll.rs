//! The notes of a song on a time line: a row per key, a color per track, where it loops, and where the playing is.

use std::rc::Rc;

use super::drawing::{
   BACKGROUND, Damage, GRID, INK, LOOP, OPAQUE, SILENT, TEXT_INSET, Zoom, dashed, playhead, playhead_place,
   track_paint, upright,
};
use crate::audio::song_view::{Ending, SongView, TICKS_PER_BEAT};
use crate::compilers::PixelImage;
use crate::compilers::audio::commands::{MAX_KEY, key_name};
use crate::compilers::audio::wav_sample::BASE_KEY;
use crate::studio::canvas::{Canvas, Draw, Pointer, Rect};

/// Pixels of a tick without zoom.
const TICK_WIDTH: f64 = 2.0;

/// Height of a key's row, pixels.
const KEY_HEIGHT: f64 = 5.0;

/// Width of the names of keys, pixels.
const NAMES_WIDTH: f64 = 34.0;

/// Keys shown at least.
const LEAST_KEYS: i64 = 24;

/// Keys from one name to the next.
const OCTAVE: i64 = 12;

/// Beats of a bar.
const BAR_BEATS: i64 = 4;

/// Height of a key's name, pixels.
const NAME_HEIGHT: f64 = 12.0;

/// The picture.
pub struct PianoRoll {
   song: Option<Rc<SongView>>,
   silent: Vec<usize>,
   playhead: Option<i64>,
   zoom: Zoom,
   /// Whether the next view's width decides the zoom.
   fits_view: bool,
   lowest: i64,
   highest: i64,
   width: f64,
   picked: Option<i64>,
   damage: Damage,
}

impl Default for PianoRoll {
   fn default() -> Self {
      Self {
         song: None,
         silent: Vec::new(),
         playhead: None,
         zoom: Zoom::default(),
         fits_view: false,
         lowest: BASE_KEY - LEAST_KEYS / 2,
         highest: BASE_KEY + LEAST_KEYS / 2,
         width: 0.0,
         picked: None,
         damage: Damage::default(),
      }
   }
}

impl PianoRoll {
   /// Shows a song as wide as the view.
   pub fn show(&mut self, song: Option<Rc<SongView>>) {
      let notes = song
         .iter()
         .flat_map(|song| &song.tracks)
         .flat_map(|track| &track.notes);
      let keys = notes.map(|note| note.played);

      if let (Some(lowest), Some(highest)) = (keys.clone().min(), keys.max()) {
         let space = (LEAST_KEYS - (highest - lowest)).max(0) / 2 + 1;
         self.lowest = (lowest - space).max(0);
         self.highest = (highest + space).min(MAX_KEY);
      }

      self.song = song;
      self.playhead = None;
      self.fits_view = true;
      self.redraw();
   }

   /// Draws the notes of some tracks faintly.
   pub fn silence(&mut self, tracks: Vec<usize>) {
      if tracks != self.silent {
         self.silent = tracks;
         self.redraw();
      }
   }

   /// Shows where the playing is.
   pub fn play_at(&mut self, tick: Option<i64>) {
      if tick == self.playhead {
         return;
      }

      for tick in [self.playhead, tick].into_iter().flatten() {
         self.damage.add(playhead_place(self.x_of(tick), self.height()));
      }

      self.playhead = tick;
   }

   /// The tick that was clicked, once.
   pub fn take_picked(&mut self) -> Option<i64> {
      self.picked.take()
   }

   /// Its zoom.
   pub fn zoom(&self) -> Zoom {
      self.zoom
   }

   /// Its zoom, to change; call [`Self::redraw`] then.
   pub fn zoom_mut(&mut self) -> &mut Zoom {
      &mut self.zoom
   }

   /// Draws everything again.
   pub fn redraw(&mut self) {
      self.damage.add(Rect::new(0.0, 0.0, self.width, self.height()));
   }

   fn length(&self) -> i64 {
      self.song.as_ref().map_or(0, |song| song.length())
   }

   fn x_of(&self, tick: i64) -> f64 {
      NAMES_WIDTH + tick as f64 * TICK_WIDTH * self.zoom.factor()
   }

   fn y_of(&self, key: i64) -> f64 {
      (self.highest - key) as f64 * KEY_HEIGHT
   }

   fn height(&self) -> f64 {
      (self.highest - self.lowest + 1) as f64 * KEY_HEIGHT
   }
}

impl Canvas for PianoRoll {
   fn size(&mut self, view_width: f64) -> (f64, f64) {
      if std::mem::take(&mut self.fits_view) && self.song.is_some() {
         let span = (self.length() + TICKS_PER_BEAT) as f64 * TICK_WIDTH;
         self.zoom.fit((view_width - NAMES_WIDTH) / span.max(1.0));
      }

      self.width = (self.x_of(self.length() + TICKS_PER_BEAT).floor() + 1.0).max(view_width);
      (self.width, self.height())
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&PixelImage::default(), 0);
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let height = self.height();
      let mut out = vec![Draw::fill(region, BACKGROUND)];

      for key in (self.lowest..=self.highest).filter(|key| key % OCTAVE == 0) {
         let bottom = self.y_of(key) + KEY_HEIGHT;
         let line = Rect::new(NAMES_WIDTH, bottom, self.width - NAMES_WIDTH, 0.0);
         out.push(Draw::line(line, GRID));
         let top = (bottom - NAME_HEIGHT).max(0.0);
         out.push(Draw::text(TEXT_INSET, top, key_name(key), INK));
      }

      let Some(song) = &self.song else {
         return out;
      };

      for beat in 0..=self.length() / TICKS_PER_BEAT {
         let x = self.x_of(beat * TICKS_PER_BEAT);

         if (region.x - 1.0..=region.right()).contains(&x) {
            let paint = if beat % BAR_BEATS == 0 { INK } else { GRID };
            out.push(upright(x, height, paint));
         }
      }

      for track in &song.tracks {
         let opacity = if self.silent.contains(&track.index) {
            SILENT
         } else {
            OPAQUE
         };
         let paint = track_paint(track.index, opacity);
         let places = track.notes.iter().map(|note| {
            let (start, end) = (self.x_of(note.tick), self.x_of(note.tick + note.length.max(1)));
            Rect::new(
               start,
               self.y_of(note.played) + 1.0,
               (end - start - 1.0).max(1.0),
               KEY_HEIGHT - 1.0,
            )
         });
         out.extend(
            places
               .filter(|place| place.touches(region))
               .map(|place| Draw::fill(place, paint)),
         );
      }

      for track in &song.tracks {
         if let Ending::Loop(tick, _) = track.ending {
            out.extend(dashed(self.x_of(tick), height, 1.0, LOOP));
         }
      }

      out.extend(self.playhead.map(|tick| playhead(self.x_of(tick), height)));
      out
   }

   fn pointer(&mut self, event: Pointer) {
      if let Pointer::Press(_, x, _) = event
         && x >= NAMES_WIDTH
      {
         self.picked = Some(((x - NAMES_WIDTH) / (TICK_WIDTH * self.zoom.factor())) as i64);
      }
   }

   fn zoom(&mut self, step: i32) {
      self.zoom.go(step.into());
      self.redraw();
   }

   fn take_damage(&mut self) -> Option<Rect> {
      self.damage.take()
   }
}
