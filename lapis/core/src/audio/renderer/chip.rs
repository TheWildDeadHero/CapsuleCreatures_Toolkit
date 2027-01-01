//! The console's sound chip in whole numbers: four tones, and the mix of them with the samples.

use super::driver::{FRAME_SAMPLES, RING_SAMPLES};
use super::fine_mixer::FineFrame;
use super::notes::{NOISE_NUMBER, WAVE_NUMBER};
use super::table::WAVE_BYTES;

pub mod registers {
   //! Where the chip's registers are.

   /// The registers of a tone.
   #[derive(Clone, Copy, Debug)]
   pub struct ChannelRegisters {
      /// The slide, or the wave's switch.
      pub first: u8,
      /// Duty and length.
      pub length: u8,
      /// The envelope, or the wave's volume.
      pub envelope: u8,
      /// The lower part of the frequency, or the noise's kind.
      pub frequency: u8,
      /// The upper part, and what begins the tone.
      pub control: u8,
   }

   const fn channel(first: u8, length: u8, envelope: u8, frequency: u8, control: u8) -> ChannelRegisters {
      ChannelRegisters {
         first,
         length,
         envelope,
         frequency,
         control,
      }
   }

   /// The registers of the four tones.
   pub const CHANNELS: [ChannelRegisters; 4] = [
      channel(0x00, 0x02, 0x03, 0x04, 0x05),
      channel(0x00, 0x08, 0x09, 0x0C, 0x0D),
      channel(0x10, 0x12, 0x13, 0x14, 0x15),
      channel(0x10, 0x18, 0x19, 0x1C, 0x1D),
   ];

   /// The volumes of the tones on both sides.
   pub const VOLUME: u8 = 0x20;
   /// The sides each tone goes to.
   pub const SIDES: u8 = 0x21;
   /// How the samples and tones are mixed: two bytes.
   pub const MIX: u8 = 0x22;
   /// Turns the chip on.
   pub const MASTER: u8 = 0x24;
   /// The level of silence: two bytes.
   pub const BIAS: u8 = 0x28;
   /// Its upper byte, with the accuracy of the output.
   pub const BIAS_HIGH: u8 = 0x29;
   /// Where records show the wave's bytes.
   pub const WAVE: u8 = 0x30;
   /// How many registers there are.
   pub const COUNT: usize = 0x30;
}

use registers::CHANNELS;

/// Cycles of the clock in a frame.
const FRAME_CYCLES: u32 = 280_896;
/// Cycles between two steps of the chip's own clock.
const STEP_CYCLES: u32 = 32_768;
/// Steps of a round of that clock.
const STEPS: u8 = 8;

/// Mix of a stereo game: all of the tones, one side of the samples to each.
const STEREO: u16 = 0x210E;
/// Mix of a mono game: half of both sides to each.
const MONO: u16 = 0x3302;

/// Bits of the registers.
const TRIGGER: u8 = 0x80;
const HAS_LENGTH: u8 = 0x40;
const LOUDER: u8 = 0x08;
const SPEED: u8 = 0x07;
const SLIDES_DOWN: u8 = 0x08;
const HIGHEST_FREQUENCY: u32 = 2047;
const WAVE_ON: u8 = 0x80;
const BOTH_BANKS: u8 = 0x20;
const SHORT_NOISE: u8 = 0x08;

/// The levels of the four duties, one bit for each step.
const DUTIES: [u8; 4] = [0x01, 0x81, 0x87, 0x7E];

/// Something written to the chip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Write {
   Register(u8, u8),
   Wave([u8; WAVE_BYTES]),
   Mix(u16),
}

/// What tones have in common.
#[derive(Clone, Copy, Debug, Default)]
struct Tone {
   is_on: bool,
   volume: u8,
   envelope_left: u8,
   length: u16,
   frequency: u16,
   /// Cycles to its next step.
   cycles: u32,
   /// Where in its duty or wave it is.
   step: u8,
}

/// The slide of the first tone.
#[derive(Clone, Copy, Debug, Default)]
struct Slide {
   is_on: bool,
   frequency: u16,
   left: u8,
}

/// A frame the chip played.
#[derive(Clone, Debug, Default)]
pub struct PlayedFrame {
   /// The samples, left and right in turn.
   pub samples: Vec<i16>,
   /// Every byte written before it: the register and the value.
   pub writes: Vec<(u8, u8)>,
}

/// The chip.
pub struct Chip {
   registers: [u8; registers::COUNT],
   /// The registers as the driver wrote them: they reach the chip with the next frame.
   written: [u8; registers::COUNT],
   pending: Vec<Write>,
   tones: [Tone; CHANNELS.len()],
   slide: Slide,
   waves: [[u8; WAVE_BYTES]; 2],
   noise: u16,
   cycles: u32,
   step: u8,
   frame_samples: usize,
   /// Where in the ring the samples are read.
   read_at: usize,
   fine: Option<FineFrame>,
}

/// The noise at its start.
const FULL_NOISE: u16 = 0x7FFF;

impl Chip {
   /// A chip that was turned on.
   pub fn new(frame_samples: usize) -> Self {
      const BIAS: u16 = 0x0200;
      const EIGHT_BITS: u8 = 0x40;
      let mut chip = Self {
         registers: [0; registers::COUNT],
         written: [0; registers::COUNT],
         pending: Vec::new(),
         tones: [Tone::default(); CHANNELS.len()],
         slide: Slide::default(),
         waves: [[0; WAVE_BYTES]; 2],
         noise: FULL_NOISE,
         cycles: 0,
         step: 0,
         frame_samples,
         read_at: 0,
         fine: None,
      };
      let [low, high] = BIAS.to_le_bytes();
      chip.registers[usize::from(registers::BIAS)] = low;
      chip.apply(Write::Register(registers::MASTER, 0x8F));
      chip.apply(Write::Mix(STEREO));
      chip.apply(Write::Register(registers::BIAS_HIGH, high | EIGHT_BITS));
      let enveloped = [CHANNELS[0], CHANNELS[1], CHANNELS[NOISE_NUMBER]];

      for of in enveloped {
         chip.apply(Write::Register(of.envelope, LOUDER));
      }

      for of in enveloped {
         chip.apply(Write::Register(of.control, TRIGGER));
      }

      chip.apply(Write::Register(CHANNELS[WAVE_NUMBER].first, 0));
      chip.apply(Write::Register(registers::VOLUME, 0x77));
      chip.written = chip.registers;
      chip
   }

   /// Writes a register.
   pub fn write(&mut self, register: u8, value: u8) {
      self.written[usize::from(register)] = value;
      self.pending.push(Write::Register(register, value));
   }

   /// What was written to a register last.
   pub fn written(&self, register: u8) -> u8 {
      self.written[usize::from(register)]
   }

   /// Writes the wave of the bank that does not play.
   pub fn write_wave(&mut self, wave: &[u8; WAVE_BYTES]) {
      self.pending.push(Write::Wave(*wave));
   }

   /// Chooses stereo or mono.
   pub fn set_output(&mut self, is_stereo: bool) {
      self
         .pending
         .push(Write::Mix(if is_stereo { STEREO } else { MONO }));
   }

   /// Reads the ring from its start again.
   pub fn read_from_start(&mut self) {
      self.read_at = 0;
   }

   /// Plays fine samples in the next frame instead of the ring's.
   pub fn play_fine(&mut self, frame: FineFrame) {
      self.fine = Some(frame);
   }

   fn register(&self, register: u8) -> u8 {
      self.registers[usize::from(register)]
   }

   fn mix(&self) -> u16 {
      u16::from_le_bytes([self.register(registers::MIX), self.register(registers::MIX + 1)])
   }

   fn frequency(&self, number: usize) -> u16 {
      const HIGH: u8 = 0x07;
      let of = CHANNELS[number];
      u16::from_le_bytes([self.register(of.frequency), self.register(of.control) & HIGH])
   }

   fn apply(&mut self, write: Write) {
      match write {
         Write::Mix(value) => {
            let [low, high] = value.to_le_bytes();
            self.registers[usize::from(registers::MIX)] = low;
            self.registers[usize::from(registers::MIX) + 1] = high;
         }
         Write::Wave(wave) => {
            let playing = self.playing_bank();
            self.waves[playing ^ 1] = wave;
         }
         Write::Register(register, value) => self.apply_register(register, value),
      }
   }

   fn playing_bank(&self) -> usize {
      usize::from(self.register(CHANNELS[WAVE_NUMBER].first) >> 6 & 1)
   }

   fn apply_register(&mut self, register: u8, value: u8) {
      const LENGTH: u8 = 0x3F;
      const HAS_SOUND: u8 = 0xF8;
      self.registers[usize::from(register)] = value;

      for (number, of) in CHANNELS.into_iter().enumerate() {
         let is_wave = number == WAVE_NUMBER;

         if register == of.length {
            self.tones[number].length = if is_wave {
               longest(number) - u16::from(value)
            } else {
               longest(number) - u16::from(value & LENGTH)
            };
         } else if register == of.envelope && !is_wave && value & HAS_SOUND == 0 {
            self.tones[number].is_on = false;
         } else if (register == of.control || register == of.frequency) && number != NOISE_NUMBER {
            self.tones[number].frequency = self.frequency(number);
         }

         if register == of.control && value & TRIGGER != 0 {
            self.begin(number);
         }
      }

      if register == CHANNELS[WAVE_NUMBER].first && value & WAVE_ON == 0 {
         self.tones[WAVE_NUMBER].is_on = false;
      }
   }

   /// Begins a tone.
   fn begin(&mut self, number: usize) {
      const HAS_SOUND: u8 = 0xF8;
      let envelope = self.register(CHANNELS[number].envelope);
      let is_wave = number == WAVE_NUMBER;
      let is_on = if is_wave {
         self.register(CHANNELS[number].first) & WAVE_ON != 0
      } else {
         envelope & HAS_SOUND != 0
      };
      let frequency = self.frequency(number);
      let old = self.tones[number];
      let mut tone = Tone {
         is_on,
         length: if old.length == 0 {
            longest(number)
         } else {
            old.length
         },
         volume: envelope >> 4,
         envelope_left: envelope & SPEED,
         frequency,
         cycles: 0,
         step: if is_wave { 0 } else { old.step },
      };
      tone.cycles = self.period(number, frequency);
      self.tones[number] = tone;

      match number {
         0 => self.begin_slide(),
         NOISE_NUMBER => self.noise = FULL_NOISE,
         _ => (),
      }
   }

   fn begin_slide(&mut self) {
      let slide = self.register(CHANNELS[0].first);
      let (time, shift) = (slide >> 4 & SPEED, slide & SPEED);
      self.slide = Slide {
         is_on: time != 0 || shift != 0,
         frequency: self.tones[0].frequency,
         left: slide_time(time),
      };

      if shift != 0 && self.next_slide() > HIGHEST_FREQUENCY {
         self.tones[0].is_on = false;
      }
   }

   /// The frequency the slide goes to.
   fn next_slide(&self) -> u32 {
      let slide = self.register(CHANNELS[0].first);
      let frequency = u32::from(self.slide.frequency);
      let change = frequency >> (slide & SPEED);

      if slide & SLIDES_DOWN != 0 {
         frequency - change
      } else {
         frequency + change
      }
   }

   /// Cycles of a tone's step.
   fn period(&self, number: usize, frequency: u16) -> u32 {
      const SQUARE_CYCLES: u32 = 16;
      const WAVE_CYCLES: u32 = 8;

      match number {
         WAVE_NUMBER => (HIGHEST_FREQUENCY + 1 - u32::from(frequency)) * WAVE_CYCLES,
         NOISE_NUMBER => {
            let kind = self.register(CHANNELS[number].frequency);
            let divider = match u32::from(kind & SPEED) {
               0 => 32,
               divider => divider * 64,
            };
            divider << (kind >> 4)
         }
         _ => (HIGHEST_FREQUENCY + 1 - u32::from(frequency)) * SQUARE_CYCLES,
      }
   }

   /// A step of the chip's clock: lengths, slide and envelopes.
   fn step_clock(&mut self) {
      const SLIDE_STEPS: [u8; 2] = [2, 6];
      const ENVELOPE_STEP: u8 = 7;
      let step = self.step;
      self.step = (step + 1) % STEPS;

      if step.is_multiple_of(2) {
         for (tone, of) in self.tones.iter_mut().zip(CHANNELS) {
            let has_length = self.registers[usize::from(of.control)] & HAS_LENGTH != 0;

            if has_length && tone.length > 0 {
               tone.length -= 1;
               tone.is_on &= tone.length != 0;
            }
         }
      }

      if SLIDE_STEPS.contains(&step) {
         self.step_slide();
      }

      if step == ENVELOPE_STEP {
         for number in [0, 1, NOISE_NUMBER] {
            step_envelope(
               &mut self.tones[number],
               self.registers[usize::from(CHANNELS[number].envelope)],
            );
         }
      }
   }

   fn step_slide(&mut self) {
      let slide = self.register(CHANNELS[0].first);
      let time = slide >> 4 & SPEED;
      self.slide.left = self.slide.left.saturating_sub(1);

      if self.slide.left != 0 {
         return;
      }

      self.slide.left = slide_time(time);

      if !self.slide.is_on || time == 0 {
         return;
      }

      let next = self.next_slide();

      if next > HIGHEST_FREQUENCY {
         self.tones[0].is_on = false;
      } else if slide & SPEED != 0 {
         self.slide.frequency = next as u16;
         self.tones[0].frequency = next as u16;
         self.tones[0].is_on &= self.next_slide() <= HIGHEST_FREQUENCY;
      }
   }

   /// Runs the tones for some cycles.
   fn run(&mut self, mut cycles: u32) {
      while cycles > 0 {
         let now = cycles.min(STEP_CYCLES - self.cycles);

         for number in 0..WAVE_NUMBER {
            self.run_tone(number, now, u32::from(STEPS));
         }

         let has_both = self.register(CHANNELS[WAVE_NUMBER].first) & BOTH_BANKS != 0;
         self.run_tone(
            WAVE_NUMBER,
            now,
            if has_both { BANK_LEVELS * 2 } else { BANK_LEVELS },
         );
         self.run_noise(now);
         cycles -= now;
         self.cycles += now;

         if self.cycles == STEP_CYCLES {
            self.cycles = 0;
            self.step_clock();
         }
      }
   }

   fn run_tone(&mut self, number: usize, cycles: u32, steps: u32) {
      let tone = self.tones[number];

      if !tone.is_on {
         return;
      }

      let tone = &mut self.tones[number];

      if cycles < tone.cycles {
         tone.cycles -= cycles;
         return;
      }

      let over = cycles - tone.cycles;
      let frequency = tone.frequency;
      let period = self.period(number, frequency);
      let tone = &mut self.tones[number];
      tone.step = ((u32::from(tone.step) + 1 + over / period) % steps) as u8;
      tone.cycles = period - over % period;
   }

   fn run_noise(&mut self, mut cycles: u32) {
      const STANDS_FROM: u8 = 14;
      const TOP: u32 = 14;
      const SHORT_TOP: u32 = 6;
      let kind = self.register(CHANNELS[NOISE_NUMBER].frequency);

      if !self.tones[NOISE_NUMBER].is_on || kind >> 4 >= STANDS_FROM {
         return;
      }

      let period = self.period(NOISE_NUMBER, 0);
      let left = &mut self.tones[NOISE_NUMBER].cycles;

      while cycles >= *left {
         cycles -= *left;
         *left = period;
         let bit = (self.noise ^ (self.noise >> 1)) & 1;
         self.noise = self.noise >> 1 | bit << TOP;

         if kind & SHORT_NOISE != 0 {
            self.noise = self.noise & !(1 << SHORT_TOP) | bit << SHORT_TOP;
         }
      }

      *left -= cycles;
   }

   /// The levels of the four tones now.
   fn levels(&self) -> [i32; CHANNELS.len()] {
      let mut levels = [0; CHANNELS.len()];

      for (number, level) in levels.iter_mut().enumerate() {
         let tone = &self.tones[number];
         let is_high = match number {
            WAVE_NUMBER => {
               *level = if tone.is_on { self.wave_level() } else { 0 };
               continue;
            }
            NOISE_NUMBER => self.noise & 1 == 0,
            _ => {
               let duty = DUTIES[usize::from(self.register(CHANNELS[number].length) >> 6)];
               duty >> (STEPS - 1 - tone.step) & 1 != 0
            }
         };
         *level = if tone.is_on && is_high {
            tone.volume.into()
         } else {
            0
         };
      }

      levels
   }

   fn wave_level(&self) -> i32 {
      const THREE_QUARTERS: u8 = 0x80;
      let step = u32::from(self.tones[WAVE_NUMBER].step);
      let bank = self.playing_bank() ^ usize::from(step >= BANK_LEVELS);
      let step = step % BANK_LEVELS;
      let byte = self.waves[bank][step as usize / 2];
      let level = i32::from(if step.is_multiple_of(2) {
         byte >> 4
      } else {
         byte & 0x0F
      });
      let volume = self.register(CHANNELS[WAVE_NUMBER].envelope);

      if volume & THREE_QUARTERS != 0 {
         return (level * 3) >> 2;
      }

      match volume >> 5 & 3 {
         0 => 0,
         shift => level >> (shift - 1),
      }
   }

   /// What the tones add to the left and the right.
   fn tone_mix(&self) -> [i32; 2] {
      const ALL: u16 = 2;
      let levels = self.levels();
      let shares = (self.mix() & 3).min(ALL);

      [4, 0].map(|shift| {
         let sides = self.register(registers::SIDES) >> shift;
         let heard = levels
            .iter()
            .enumerate()
            .filter(|(number, _)| sides >> number & 1 != 0);
         let sum: i32 = heard.map(|(_, level)| level).sum();
         let volume = i32::from((self.register(registers::VOLUME) >> shift) & SPEED) + 1;
         (sum * 2 * volume) >> (ALL - shares)
      })
   }

   /// What the samples add to the left and the right.
   fn sample_mix(&self, right: i32, left: i32) -> [i32; 2] {
      const TO_RIGHT: [u16; 2] = [0x0100, 0x1000];
      const TO_LEFT: [u16; 2] = [0x0200, 0x2000];
      let mix = self.mix();
      [TO_LEFT, TO_RIGHT].map(|[takes_right, takes_left]| {
         let first = if mix & takes_right != 0 { right } else { 0 };
         let second = if mix & takes_left != 0 { left } else { 0 };
         first + second
      })
   }

   /// Whether each side of the samples is played at its whole volume.
   fn is_whole(&self) -> [bool; 2] {
      const RIGHT_WHOLE: u16 = 0x0004;
      const LEFT_WHOLE: u16 = 0x0008;
      [RIGHT_WHOLE, LEFT_WHOLE].map(|bit| self.mix() & bit != 0)
   }

   /// Plays a frame of the ring.
   pub fn play_frame(
      &mut self,
      ring_right: &[i8; RING_SAMPLES],
      ring_left: &[i8; RING_SAMPLES],
   ) -> PlayedFrame {
      let mut writes = Vec::new();

      for write in std::mem::take(&mut self.pending) {
         match write {
            Write::Register(register, value) => writes.push((register, value)),
            Write::Mix(value) => writes.extend((registers::MIX..).zip(value.to_le_bytes())),
            Write::Wave(wave) => writes.extend((registers::WAVE..).zip(wave)),
         }

         self.apply(write);
      }

      let samples = match self.fine.take() {
         Some(frame) => self.play_fine_samples(&frame),
         None => {
            // Past the right side the chip reads on in the left one, and past that nothing.
            let read = |at: usize| {
               let both = ring_right.iter().chain(ring_left);
               both
                  .skip(at)
                  .copied()
                  .chain(std::iter::repeat(0))
                  .take(self.frame_samples)
            };
            let right: Vec<i8> = read(self.read_at).collect();
            let left: Vec<i8> = read(self.read_at + RING_SAMPLES).collect();
            self.play_samples(&right, &left)
         }
      };
      self.read_at += self.frame_samples;
      PlayedFrame { samples, writes }
   }

   /// Runs the tones up to a sample of a frame.
   fn run_to(&mut self, sample: usize, count: usize, done: &mut u32) {
      let instant = (sample as u32 + 1) * FRAME_CYCLES / count as u32;
      self.run(instant - *done);
      *done = instant;
   }

   fn play_samples(&mut self, right: &[i8], left: &[i8]) -> Vec<i16> {
      const HIGHEST: i32 = 0x3FF;
      const BIAS_BITS: i32 = 0x3FE;
      const TO_16_BITS: i32 = 6;
      let mut samples = Vec::with_capacity(right.len() * 2);
      let mut done = 0;

      for (at, (right, left)) in right.iter().zip(left).enumerate() {
         self.run_to(at, self.frame_samples, &mut done);
         let bias = [
            self.register(registers::BIAS),
            self.register(registers::BIAS_HIGH),
         ];
         let silence = i32::from(u16::from_le_bytes(bias)) & BIAS_BITS;
         let lost_bits = (2 << (bias[1] >> 6)) - 1;
         let [is_right_whole, is_left_whole] = self.is_whole();
         let right = i32::from(*right) * if is_right_whole { 4 } else { 2 };
         let left = i32::from(*left) * if is_left_whole { 4 } else { 2 };
         let sides = self.tone_mix().into_iter().zip(self.sample_mix(right, left));
         samples.extend(sides.map(|(tones, sound)| {
            let level = (silence + tones + sound).clamp(0, HIGHEST) & !lost_bits;
            clamped((level - silence) << TO_16_BITS)
         }));
      }

      samples
   }

   fn play_fine_samples(&mut self, frame: &FineFrame) -> Vec<i16> {
      const TO_16_BITS: i32 = 6;
      let count = frame.right.len();
      let mut samples = Vec::with_capacity(count * 2);
      let mut done = 0;

      for (at, (right, left)) in frame.right.iter().zip(&frame.left).enumerate() {
         self.run_to(at, count, &mut done);
         let [is_right_whole, is_left_whole] = self.is_whole();
         let right = i32::from(*right) >> i32::from(!is_right_whole);
         let left = i32::from(*left) >> i32::from(!is_left_whole);
         let sides = self.tone_mix().into_iter().zip(self.sample_mix(right, left));
         samples.extend(sides.map(|(tones, sound)| clamped((tones << TO_16_BITS) + sound)));
      }

      samples
   }
}

/// Levels of one bank of the wave.
const BANK_LEVELS: u32 = WAVE_BYTES as u32 * 2;

/// The longest length of a tone.
fn longest(number: usize) -> u16 {
   if number == WAVE_NUMBER { 256 } else { 64 }
}

/// Steps between two changes of a slide.
fn slide_time(time: u8) -> u8 {
   if time == 0 { STEPS } else { time }
}

fn step_envelope(tone: &mut Tone, envelope: u8) {
   const LOUDEST: u8 = 15;
   let speed = envelope & SPEED;

   if speed == 0 {
      return;
   }

   tone.envelope_left = tone.envelope_left.saturating_sub(1);

   if tone.envelope_left == 0 {
      tone.envelope_left = speed;
      tone.volume = if envelope & LOUDER != 0 {
         (tone.volume + 1).min(LOUDEST)
      } else {
         tone.volume.saturating_sub(1)
      };
   }
}

fn clamped(level: i32) -> i16 {
   level.clamp(i16::MIN.into(), i16::MAX.into()) as i16
}

const _: () = assert!(FRAME_SAMPLES[11] * 2 <= RING_SAMPLES);
