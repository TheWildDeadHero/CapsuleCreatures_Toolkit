//! WAV files as samples of the engine.

use super::dpcm;
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// The name of plain samples in a manifest.
pub const PCM8: &str = "pcm8";
/// The name of compressed samples in a manifest.
pub const DPCM4: &str = "dpcm4";

/// Hertz times this is a sample's pitch.
pub const PITCH_SCALE: f64 = 1024.0;

/// The key that plays a sample at its own rate.
pub const BASE_KEY: i64 = 60;

/// Plain samples are filled up to a multiple of this many bytes.
const PCM_ALIGNMENT: usize = 4;

/// Bytes of a chunk's name and length.
const CHUNK_HEAD: usize = 8;
/// Bytes of a chunk's name.
const NAME_BYTES: usize = 4;
/// Where the chunks begin.
const FIRST_CHUNK: usize = CHUNK_HEAD + NAME_BYTES;

/// Places in the "fmt " chunk.
const FORMAT_TAG: usize = 0;
const FORMAT_CHANNELS: usize = 2;
const FORMAT_RATE: usize = 4;
const FORMAT_ALIGNMENT: usize = 12;
const FORMAT_BITS: usize = 14;

/// Places in the "smpl" chunk: the key, its fraction, the number of loops, and the first loop.
const SAMPLER_KEY: usize = 12;
const SAMPLER_FRACTION: usize = 16;
const SAMPLER_LOOPS: usize = 28;
const LOOP_TYPE: usize = 40;
const LOOP_START: usize = 44;
const LOOP_END: usize = 48;

/// Divides the key's fraction into cents.
const FRACTION_SCALE: f64 = 4_294_967_296.0 * 100.0;

/// Highest key.
const KEY_MAX: i64 = 127;

/// Semitones and cents of an octave.
const SEMITONES: f64 = 12.0;
const CENTS_PER_OCTAVE: f64 = 1200.0;

/// Tags of the "fmt " chunk.
const TAG_WHOLE: u16 = 1;
const TAG_DECIMAL: u16 = 3;

/// How a file holds its samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
   Unsigned,
   /// This many bytes.
   Signed(usize),
   Single,
   Double,
}

impl Form {
   fn of(tag: u16, alignment: u16, bits: u16) -> Option<Self> {
      match (tag, alignment, bits) {
         (TAG_WHOLE, 1, 8) => Some(Self::Unsigned),
         (TAG_WHOLE, 2, 16) | (TAG_WHOLE, 3, 24) | (TAG_WHOLE, 4, 32) => Some(Self::Signed(alignment.into())),
         (TAG_DECIMAL, 4, 32) => Some(Self::Single),
         (TAG_DECIMAL, 8, 64) => Some(Self::Double),
         _ => None,
      }
   }

   fn bytes(self) -> usize {
      match self {
         Self::Unsigned => 1,
         Self::Signed(bytes) => bytes,
         Self::Single => size_of::<f32>(),
         Self::Double => size_of::<f64>(),
      }
   }

   /// The value of a sample, from its bytes.
   fn value(self, bytes: &[u8]) -> f64 {
      const MIDDLE: f64 = 128.0;
      let mut wide = [0; size_of::<f64>()];
      wide[..bytes.len()].copy_from_slice(bytes);

      match self {
         Self::Unsigned => (f64::from(bytes[0]) - MIDDLE) / MIDDLE,
         Self::Signed(count) => {
            // The sample as the top bits of 64: its sign is theirs.
            let unused = i64::BITS - count as u32 * u8::BITS;
            let value = i64::from_le_bytes(wide) << unused >> unused;
            value as f64 / (1_i64 << (count as u32 * u8::BITS - 1)) as f64
         }
         Self::Single => f64::from(f32::from_bits(u64::from_le_bytes(wide) as u32)),
         Self::Double => f64::from_le_bytes(wide),
      }
   }
}

/// What a WAV file holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Recording {
   /// Samples per second.
   pub rate: u32,
   /// The samples, from -1 to 1.
   pub values: Vec<f64>,
   /// Where its loop begins, if it has one.
   pub loop_start: Option<u32>,
   /// The sample after the last one played.
   pub end: usize,
   /// The key it was recorded at.
   pub key: i64,
   /// Its tuning in cents.
   pub cents: f64,
   /// A pitch that counts instead of the rate and key.
   pub exact_pitch: Option<u32>,
   /// A length that counts instead of the end.
   pub exact_length: Option<u32>,
}

/// How a recording becomes a sample. What is not given is as the file says.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
   /// [`PCM8`] or [`DPCM4`].
   pub format: String,
   /// Samples the compression looks ahead at, 1 to 8.
   pub lookahead: i64,
   /// Whether compressed data ends with a whole block.
   pub is_padded: bool,
   /// Where the loop begins; turns it on.
   pub loop_start: Option<i64>,
   /// The samples played.
   pub length: Option<i64>,
   /// The key it was recorded at.
   pub key: Option<i64>,
   /// Tuning in cents.
   pub cents: Option<f64>,
}

impl Default for Settings {
   fn default() -> Self {
      Self {
         format: PCM8.to_string(),
         lookahead: 1,
         is_padded: true,
         loop_start: None,
         length: None,
         key: None,
         cents: None,
      }
   }
}

/// A sample as the engine plays it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
   /// [`PCM8`] or [`DPCM4`].
   pub format: String,
   /// Hertz times 1024 at the base key.
   pub pitch: u32,
   /// Whether it loops.
   pub is_loop: bool,
   /// Where the loop begins.
   pub loop_start: i64,
   /// Samples played.
   pub length: i64,
   /// Its bytes.
   pub data: Vec<u8>,
}

impl Sample {
   /// Its entry in a manifest.
   pub fn entry(&self, key: &str, file: &str) -> Json {
      Json::object([
         ("key", key.into()),
         ("format", self.format.as_str().into()),
         ("pitch", self.pitch.into()),
         ("loop", self.is_loop.into()),
         ("loop_start", self.loop_start.into()),
         ("length", self.length.into()),
         ("data", file.into()),
      ])
   }

   /// The levels it plays.
   pub fn levels(&self) -> Outcome<Vec<i8>> {
      let length = usize::try_from(self.length).unwrap_or_default();

      if self.format == DPCM4 {
         return dpcm::decode(&self.data, length);
      }

      Ok(self.data.iter().take(length).map(|byte| *byte as i8).collect())
   }
}

fn number<const N: usize>(chunk: &[u8], at: usize) -> Outcome<[u8; N]> {
   match chunk.get(at..at + N).and_then(|bytes| bytes.try_into().ok()) {
      Some(bytes) => Ok(bytes),
      None => refuse!("a chunk is too short"),
   }
}

fn word(chunk: &[u8], at: usize) -> Outcome<u16> {
   number(chunk, at).map(u16::from_le_bytes)
}

fn long(chunk: &[u8], at: usize) -> Outcome<u32> {
   number(chunk, at).map(u32::from_le_bytes)
}

/// The rate and form of a "fmt " chunk.
fn read_format(chunk: &[u8]) -> Outcome<(u32, Form)> {
   if word(chunk, FORMAT_CHANNELS)? != 1 {
      refuse!("not mono");
   }

   let tag = word(chunk, FORMAT_TAG)?;
   let alignment = word(chunk, FORMAT_ALIGNMENT)?;
   let bits = word(chunk, FORMAT_BITS)?;

   match Form::of(tag, alignment, bits) {
      Some(form) => Ok((long(chunk, FORMAT_RATE)?, form)),
      None => refuse!("unsupported sample format (tag, align, bits) ({tag}, {alignment}, {bits})"),
   }
}

/// Reads a WAV file: one channel, whole numbers of 8 to 32 bits or decimal ones of 32 or 64.
pub fn read(file: &[u8]) -> Outcome<Recording> {
   if !file.starts_with(b"RIFF") || file.len() < FIRST_CHUNK {
      refuse!("not a RIFF file");
   }

   if long(file, NAME_BYTES)? as usize + CHUNK_HEAD != file.len() {
      refuse!("the RIFF length does not match the file");
   }

   if &file[CHUNK_HEAD..FIRST_CHUNK] != b"WAVE" {
      refuse!("not a WAVE file");
   }

   let mut at = FIRST_CHUNK;
   let (mut format, mut data, mut sampler) = (None, None, None);
   let (mut exact_pitch, mut exact_length) = (None, None);

   while at + CHUNK_HEAD <= file.len() {
      let size = long(file, at + NAME_BYTES)? as usize;
      let begin = at + CHUNK_HEAD;
      let Some(chunk) = file.get(begin..begin + size) else {
         refuse!("a chunk runs past the end of the file (offset {at})");
      };

      match &file[at..at + NAME_BYTES] {
         b"fmt " => format = Some(read_format(chunk)?),
         b"data" => data = Some(chunk),
         b"smpl" => sampler = Some(chunk),
         b"agbp" if size >= NAME_BYTES => exact_pitch = Some(long(chunk, 0)?),
         b"agbl" if size >= NAME_BYTES => exact_length = Some(long(chunk, 0)?),
         _ => {}
      }

      // A chunk of odd length has a byte more behind it.
      at = begin + size + size % 2;
   }

   let Some((rate, form)) = format else {
      refuse!("no fmt chunk");
   };
   let Some(data) = data else {
      refuse!("no data chunk");
   };
   let values: Vec<f64> = data
      .chunks_exact(form.bytes())
      .map(|bytes| form.value(bytes))
      .collect();
   let mut recording = Recording {
      rate,
      loop_start: None,
      end: values.len(),
      values,
      key: BASE_KEY,
      cents: 0.0,
      exact_pitch: exact_pitch.filter(|pitch| *pitch != 0),
      exact_length: exact_length.filter(|length| *length != 0),
   };

   if let Some(chunk) = sampler {
      read_sampler(chunk, &mut recording)?;
   }

   Ok(recording)
}

/// Reads the key, tuning and loop of a "smpl" chunk.
fn read_sampler(chunk: &[u8], recording: &mut Recording) -> Outcome<()> {
   recording.key = i64::from(long(chunk, SAMPLER_KEY)?).min(KEY_MAX);
   recording.cents = f64::from(long(chunk, SAMPLER_FRACTION)?) / FRACTION_SCALE;
   let loops = long(chunk, SAMPLER_LOOPS)?;

   if loops > 1 {
      refuse!("more than one loop in the smpl chunk");
   }

   if loops == 1 {
      if long(chunk, LOOP_TYPE)? != 0 {
         refuse!("an unsupported loop type");
      }

      // The chunk names the last sample played.
      let end = long(chunk, LOOP_END)?.wrapping_add(1) as usize;
      recording.loop_start = Some(long(chunk, LOOP_START)?);
      recording.end = recording.end.min(end);
   }

   Ok(())
}

/// The pitch of a recording made at a rate, a key and a tuning.
pub fn pitch_of(rate: u32, key: i64, cents: f64) -> u32 {
   let rate = f64::from(rate);
   let key = key.clamp(0, KEY_MAX);
   let frequency = if key == BASE_KEY && cents == 0.0 {
      rate
   } else {
      let octaves = (BASE_KEY - key) as f64 / SEMITONES + cents / CENTS_PER_OCTAVE;
      rate * 2_f64.powf(octaves)
   };
   // Only 32 bits are kept, as the engine's converter does.
   (frequency * PITCH_SCALE) as i128 as u32
}

/// Makes the engine's sample of a recording.
pub fn convert(recording: &Recording, settings: &Settings) -> Outcome<Sample> {
   let end = recording.end as i64;
   let loop_start = settings.loop_start.map(|start| start.min(end));
   let is_loop = loop_start.is_some() || recording.loop_start.is_some();
   let own_start = recording.loop_start.map_or(0, i64::from);
   let end = settings.length.map_or(end, |length| length.min(end));
   let pitch = recording.exact_pitch.unwrap_or_else(|| {
      pitch_of(
         recording.rate,
         settings.key.unwrap_or(recording.key),
         settings.cents.unwrap_or(recording.cents),
      )
   });
   let played = usize::try_from(end).unwrap_or_default();
   let values = &recording.values[..played.min(recording.values.len())];

   if values.iter().any(|value| value.is_nan()) {
      refuse!("cannot convert float NaN to integer");
   }

   let levels: Vec<i8> = values.iter().map(|value| dpcm::level_of(*value)).collect();
   let data = if settings.format == DPCM4 {
      // 0 leaves the choice to the converter.
      let lookahead = match settings.lookahead {
         0 => dpcm::DEFAULT_LOOKAHEAD,
         chosen => usize::try_from(chosen).unwrap_or_default(),
      };
      dpcm::encode(&levels, lookahead, settings.is_padded)
   } else {
      let mut data: Vec<u8> = levels.iter().map(|level| *level as u8).collect();
      data.resize(data.len().next_multiple_of(PCM_ALIGNMENT), 0);
      data
   };
   Ok(Sample {
      format: settings.format.clone(),
      pitch,
      is_loop,
      loop_start: loop_start.unwrap_or(own_start),
      length: recording.exact_length.map_or(end, i64::from),
      data,
   })
}

#[cfg(test)]
mod tests {
   use super::*;

   fn file(bits: u16, data: &[u8]) -> Vec<u8> {
      let bytes = bits / 8;
      let mut chunks = b"WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
      chunks.extend(8000_u32.to_le_bytes());
      chunks.extend((8000 * u32::from(bytes)).to_le_bytes());
      chunks.extend(bytes.to_le_bytes());
      chunks.extend(bits.to_le_bytes());
      chunks.extend(b"data");
      chunks.extend((data.len() as u32).to_le_bytes());
      chunks.extend(data);
      let mut file = b"RIFF".to_vec();
      file.extend((chunks.len() as u32).to_le_bytes());
      file.extend(chunks);
      file
   }

   #[test]
   fn reads_signed_and_unsigned_samples() {
      let recording = read(&file(16, &[0, 0x80, 0, 0x40, 0xFF, 0xFF])).unwrap();
      assert_eq!(recording.values, [-1.0, 0.5, -1.0 / 32768.0]);
      let sample = convert(&recording, &Settings::default()).unwrap();
      assert_eq!(sample.data, [0x80, 0x40, 0xFF, 0]);
      assert_eq!(
         (sample.pitch, sample.length, sample.is_loop),
         (8000 * 1024, 3, false)
      );
      assert_eq!(read(&file(8, &[0, 192])).unwrap().values, [-1.0, 0.5]);
   }

   #[test]
   fn refuses_other_files() {
      assert_eq!(read(b"RIFX").unwrap_err().message(), "not a RIFF file");
      let mut cut = file(8, &[1, 2, 3, 4]);
      cut.pop();
      assert_eq!(
         read(&cut).unwrap_err().message(),
         "the RIFF length does not match the file"
      );
   }
}
