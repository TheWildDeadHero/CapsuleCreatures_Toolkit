//! Effects that change a register on every line of the screen: waves, weight ramps and a growing window, computed as
//! the engine's sandbox does and shown on two sample layers.

use super::affine::{EngineNumbers, s16};
use crate::compilers::PixelImage;
use crate::engine;
use crate::error::Outcome;

const VIDEO_HEADER: &str = "capsule/hal/video.h";
/// Values of a wave before it repeats.
const WAVE_SAMPLES: i64 = 256;
/// The engine's sine as whole numbers up to this.
const SINE_SCALE: i64 = 256;
const WORD_VALUES: i64 = 0x1_0000;
const BYTE_MASK: i64 = 0xFF;

/// The registers an effect can change, and what the user reads.
pub const REGISTERS: [(&str, &str); 4] = [
   ("bg_x", "Layer A x scroll (BGnHOFS)"),
   ("bg_y", "Layer A y scroll (BGnVOFS)"),
   ("win0_h", "Window 0 edges (WIN0H: left << 8 | right)"),
   ("blend", "Blend weights (BLDALPHA: eva | evb << 8)"),
];
/// Where an effect's values come from, and what the user reads.
pub const SOURCES: [(&str, &str); 3] = [
   ("wave", "Wave (the engine's start_wave)"),
   ("ramp", "Weight ramp"),
   ("diamond", "Growing diamond"),
];

/// The source that suits a register.
pub fn default_source(register: &str) -> &'static str {
   match register {
      "win0_h" => "diamond",
      "blend" => "ramp",
      _ => "wave",
   }
}

/// The screen's numbers, from the engine's header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
   /// Its width in pixels.
   pub width: i64,
   /// Its height in pixels.
   pub height: i64,
   /// The largest blend weight.
   pub blend_max: i64,
   /// Bits between a window's edges.
   pub window_shift: i64,
}

impl Screen {
   /// Reads them.
   pub fn read() -> Self {
      const WIDTH: i64 = 240;
      const HEIGHT: i64 = 160;
      const BLEND_MAX: i64 = 16;
      const WINDOW_SHIFT: i64 = 8;
      let read = |name, default| engine::header_constant(VIDEO_HEADER, name, default);
      Self {
         width: read("kScreenWidth", WIDTH),
         height: read("kScreenHeight", HEIGHT),
         blend_max: read("kBlendMax", BLEND_MAX),
         window_shift: read("kWindowLineShift", WINDOW_SHIFT),
      }
   }

   /// Values of a table: one per line and one more.
   pub fn line_entries(&self) -> i64 {
      self.height + 1
   }
}

/// An effect's settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effect {
   /// The register it changes ([`REGISTERS`]).
   pub register: String,
   /// Where its values come from ([`SOURCES`]).
   pub source: String,
   /// The wave's first line.
   pub start_line: i64,
   /// The line after the wave's last one.
   pub end_line: i64,
   /// Waves on 256 lines.
   pub frequency: i64,
   /// The wave's height.
   pub amplitude: i64,
   /// Frames between the wave's moves.
   pub delay: i64,
   /// Added to every value of the wave.
   pub base: i64,
   /// Lines before the ramp repeats.
   pub period: i64,
   /// Lines the ramp moves a frame.
   pub speed: i64,
   /// The diamond's first radius.
   pub radius: i64,
   /// Pixels the diamond grows a frame.
   pub growth: i64,
}

impl Default for Effect {
   fn default() -> Self {
      Self {
         register: "bg_x".to_string(),
         source: "wave".to_string(),
         start_line: 0,
         end_line: Screen::read().height,
         frequency: 4,
         amplitude: 6,
         delay: 1,
         base: 0,
         period: 17,
         speed: 1,
         radius: 20,
         growth: 1,
      }
   }
}

impl Effect {
   /// What is wrong with the settings; nothing for good ones.
   pub fn problems(&self, screen: &Screen) -> Vec<String> {
      let mut found = Vec::new();
      let lines = screen.line_entries();

      if self.source == "wave" {
         if self.frequency < 1 {
            found.push("the wave's frequency is 1 or more".to_string());
         }

         if !(0 <= self.start_line && self.start_line <= self.end_line && self.end_line <= lines) {
            found.push(format!("the wave's lines must keep 0 <= start <= end <= {lines}"));
         }
      }

      if self.source == "ramp" && self.period < 1 {
         found.push("the ramp's period is 1 or more".to_string());
      }

      found
   }

   fn wave_samples(&self, numbers: &EngineNumbers) -> Vec<i64> {
      const ANGLE_SHIFT: i64 = 8;
      const SINE_TO_WHOLE: i64 = 6;
      (0..WAVE_SAMPLES)
         .map(|at| {
            let angle = (at * self.frequency).rem_euclid(WAVE_SAMPLES);
            let sine = numbers.sine(angle << ANGLE_SHIFT) >> SINE_TO_WHOLE;
            (sine * self.amplitude / SINE_SCALE).rem_euclid(WORD_VALUES)
         })
         .collect()
   }

   fn wave_offsets(&self, frames: usize) -> Vec<i64> {
      let length = WAVE_SAMPLES / self.frequency.max(1);
      let (mut offset, mut wait) = (0, self.delay);
      (0..frames)
         .map(|_| {
            let shown = offset;

            if wait != 0 {
               wait -= 1;
            } else {
               wait = self.delay;
               offset += 1;

               if offset == length {
                  offset = 0;
               }
            }

            shown
         })
         .collect()
   }

   /// The register's value for every line, frame by frame.
   pub fn tables(&self, screen: &Screen, frames: usize) -> Outcome<Vec<Vec<i64>>> {
      let lines = screen.line_entries();
      let count = frames as i64;

      Ok(match self.source.as_str() {
         "wave" => {
            let samples = self.wave_samples(&EngineNumbers::read()?);
            let value = |line: i64, offset: i64| {
               if !(self.start_line..self.end_line).contains(&line) {
                  return 0;
               }

               let sample = samples.get((offset + line - self.start_line) as usize);
               (sample.copied().unwrap_or_default() + self.base).rem_euclid(WORD_VALUES)
            };
            let offsets = self.wave_offsets(frames).into_iter();
            offsets
               .map(|offset| (0..lines).map(|line| value(line, offset)).collect())
               .collect()
         }
         "ramp" => {
            let cycle = self.period.max(1);
            let value = |line: i64, frame: i64| {
               let first = (line + frame * self.speed)
                  .rem_euclid(cycle)
                  .min(screen.blend_max);
               first | ((screen.blend_max - first) << screen.window_shift)
            };
            (0..count)
               .map(|frame| (0..lines).map(|line| value(line, frame)).collect())
               .collect()
         }
         _ => {
            let (center_x, center_y) = (screen.width / 2, screen.height / 2);
            let value = |line: i64, frame: i64| {
               let half = (self.radius + frame * self.growth - (line - center_y).abs()).max(0);

               if half == 0 {
                  0
               } else {
                  ((center_x - half) << screen.window_shift) | (center_x + half)
               }
            };
            (0..count)
               .map(|frame| (0..lines).map(|line| value(line, frame)).collect())
               .collect()
         }
      })
   }
}

fn layer_a(screen: &Screen, x: i64, y: i64) -> Option<[u8; 3]> {
   const LAYER_SIZE: i64 = 256;
   const STRIPE_WIDTH: i64 = 8;
   const RING_OUTER: i64 = 40;
   const RING_INNER: i64 = 28;
   const BAR_HALF_HEIGHT: i64 = 6;
   const STRIPES: [[u8; 3]; 4] = [[24, 176, 72], [40, 160, 80], [56, 144, 88], [72, 128, 96]];
   const RING: [u8; 3] = [248, 216, 64];
   const BAR: [u8; 3] = [240, 96, 64];
   let (x, y) = (x.rem_euclid(LAYER_SIZE), y.rem_euclid(LAYER_SIZE));
   let (dx, dy) = (x - screen.width / 2, y - screen.height / 2);
   let square = dx * dx + dy * dy;

   if (RING_INNER * RING_INNER..RING_OUTER * RING_OUTER).contains(&square) {
      return Some(RING);
   }

   if dy.abs() < BAR_HALF_HEIGHT {
      return Some(BAR);
   }

   let band = x / STRIPE_WIDTH;
   (band % 2 == 0).then(|| STRIPES[band as usize % STRIPES.len()])
}

fn layer_b(x: i64, y: i64) -> [u8; 3] {
   const CHECK_SIDE: i64 = 8;
   const DARK: [u8; 3] = [48, 48, 112];
   const LIGHT: [u8; 3] = [80, 80, 160];

   if (x / CHECK_SIDE + y / CHECK_SIDE) % 2 == 0 {
      DARK
   } else {
      LIGHT
   }
}

/// The two sample layers with a register changed on every line.
pub fn render(screen: &Screen, register: &str, table: &[i64]) -> PixelImage {
   let mut picture = PixelImage::new(screen.width as usize, screen.height as usize);
   let max = screen.blend_max;

   for (y, &value) in (0..screen.height).zip(table) {
      let (low, high) = (value & BYTE_MASK, value >> screen.window_shift);

      for x in 0..screen.width {
         let back = layer_b(x, y);
         let color = match register {
            "bg_x" => layer_a(screen, x + s16(value), y).unwrap_or(back),
            "bg_y" => layer_a(screen, x, y + s16(value)).unwrap_or(back),
            "win0_h" if (high..low).contains(&x) => layer_a(screen, x, y).unwrap_or(back),
            "win0_h" => back,
            _ => layer_a(screen, x, y).map_or(back, |front| {
               std::array::from_fn(|channel| {
                  let first = i64::from(front[channel]) * low.min(max);
                  let second = i64::from(back[channel]) * high.min(max);
                  ((first + second) / max).min(BYTE_MASK) as u8
               })
            }),
         };
         picture.set(x as usize, y as usize, color);
      }
   }

   picture
}
