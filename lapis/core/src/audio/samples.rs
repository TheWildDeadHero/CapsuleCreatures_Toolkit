//! Samples: WAV files taken into a manifest, their levels, and their fields.

use std::path::Path;

use super::manifest::{AudioManifest, Kind, name_of};
use crate::compilers::PixelImage;
use crate::compilers::audio::checks::whole_of;
use crate::compilers::audio::dpcm;
use crate::compilers::audio::wav_sample::{self, DPCM4, PCM8, Sample, Settings};
use crate::compilers::colors::Rgb;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::Json;
use crate::refuse;

/// The folder beside a manifest for new samples.
const FOLDER: &str = "samples";

/// The ending of a sample's data file.
const SUFFIX: &str = ".bin";

/// The fields of a sample that can be changed.
const FIELDS: [&str; 5] = ["pitch", "loop", "loop_start", "length", "format"];

/// A sample's pitch is its rate times this.
pub const PITCH_SCALE: f64 = 1024.0;

/// The height of a drawn wave form, in pixels.
const PICTURE_HEIGHT: usize = 128;

/// The colors of a drawn wave form: behind it, the wave, its middle, and where its loop begins.
const PICTURE_COLORS: [Rgb; 4] = [[24, 24, 32], [120, 200, 255], [80, 80, 96], [255, 180, 60]];

/// Reads a WAV file and makes a sample of it.
pub fn convert_wav(path: &Path, settings: &Settings) -> Outcome<Sample> {
   if ![PCM8, DPCM4].contains(&settings.format.as_str()) {
      refuse!("format must be one of {PCM8}, {DPCM4}");
   }

   let name = path.file_name().unwrap_or_default().to_string_lossy();
   let bytes = std::fs::read(path)
      .map_err(|problem| StudioError::new(format!("{name}: {}", system_message(&problem, path))))?;
   wav_sample::read(&bytes)
      .and_then(|recording| wav_sample::convert(&recording, settings))
      .map_err(|problem| StudioError::new(format!("{name}: {problem}")))
}

/// Draws levels as a wave form.
pub fn picture(levels: &[i8], width: i64, loop_start: Option<i64>) -> PixelImage {
   let [back, wave, middle, mark] = PICTURE_COLORS;
   let width = usize::try_from(width).unwrap_or(0).max(1);
   let mut picture = PixelImage::new(width, PICTURE_HEIGHT);
   picture.fill(back);
   let row = |level: i8| {
      let below_top = (i64::from(i8::MAX) - i64::from(level)) as usize;
      below_top * (PICTURE_HEIGHT - 1) / usize::from(u8::MAX)
   };

   for x in 0..width {
      picture.set(x, PICTURE_HEIGHT / 2, middle);
      let start = x * levels.len() / width;
      let end = ((x + 1) * levels.len() / width).max(start + 1).min(levels.len());
      let part = levels.get(start..end).unwrap_or_default();

      if let (Some(highest), Some(lowest)) = (part.iter().max(), part.iter().min()) {
         (row(*highest)..=row(*lowest)).for_each(|y| picture.set(x, y, wave));
      }
   }

   let marked = loop_start
      .filter(|_| !levels.is_empty())
      .map(|start| (start * width as i64).div_euclid(levels.len() as i64))
      .and_then(|x| usize::try_from(x).ok())
      .filter(|x| *x < width);

   if let Some(x) = marked {
      (0..PICTURE_HEIGHT).for_each(|y| picture.set(x, y, mark));
   }

   picture
}

impl AudioManifest {
   /// Takes a WAV file in as a sample. Its data waits for the next save. A sample that is replaced keeps its name and
   /// its data file. Gives the entry.
   pub fn import_wav(&self, path: &Path, name: &str, settings: &Settings, replaces: bool) -> Outcome<Json> {
      let key = Kind::Sample.key(name);
      let old = if replaces && self.has(Kind::Sample, &key) {
         Some(self.place(&key)?.1)
      } else {
         self.check_new_key(&key, Kind::Sample)?;
         None
      };
      let sample = convert_wav(path, settings)?;
      let kept = old.and_then(|_| self.entry(&key).ok()?.text("data").map(str::to_string));
      let stem = name_of(&key).replace('/', "_");
      let file = kept.unwrap_or_else(|| self.unused_file(FOLDER, &stem, SUFFIX));
      let entry = sample.entry(&key, &file);
      let shown = path.file_name().unwrap_or_default().to_string_lossy();
      self.import(
         &format!("Import {shown} as {key}"),
         &file,
         sample.data,
         |manifest| {
            let samples = manifest.list_or_new(Kind::Sample.section());

            match old {
               Some(place) => samples[place] = entry.clone(),
               None => samples.push(entry.clone()),
            }
         },
      )?;
      Ok(entry)
   }

   /// The levels of a sample as they are played, at most some of them.
   pub fn sample_levels(&self, key: &str, most: Option<usize>) -> Outcome<Vec<i8>> {
      let entry = self.entry(key)?;
      let Some(file) = entry.text("data") else {
         refuse!("{key}: no 'data' file");
      };
      let data = self.file_bytes(file)?;
      let length = whole_of(entry.get("length")).unwrap_or_default();
      let length = usize::try_from(length).unwrap_or_default();
      let count = most.map_or(length, |most| length.min(most));

      if entry.text("format") == Some(DPCM4) {
         return dpcm::decode(&data, count).map_err(|problem| StudioError::new(format!("{key}: {problem}")));
      }

      match data.get(..count) {
         Some(bytes) => Ok(bytes.iter().map(|byte| *byte as i8).collect()),
         None => refuse!("{key}: {} bytes for {count} samples", data.len()),
      }
   }

   /// Changes a field of a sample.
   pub fn set_sample_field(&self, key: &str, field: &str, value: Json) -> Outcome<()> {
      if !FIELDS.contains(&field) {
         refuse!("{field}: a sample's fields are {}", FIELDS.join(", "));
      }

      self.edit_entry(&format!("{field} of {key}"), key, |sample| {
         sample.set(field, value)
      })
   }
}
