//! `capsule-studio audio`: samples, and WAV files taken in as samples.

use std::path::Path;

use studio_core::Outcome;
use studio_core::audio::Kind;
use studio_core::audio::samples::{PITCH_SCALE, picture};
use studio_core::compilers::audio::checks::whole_of;
use studio_core::compilers::audio::commands::parse_key;
use studio_core::compilers::audio::wav_sample::{DPCM4, PCM8, Settings};
use studio_core::compilers::png_file;
use studio_core::json::{Json, plain};

use super::audio::{DONE, open, save, value};
use super::audio_voices::{ONE_LINE, shown};
use crate::parser::{Arguments, Parser};

/// Levels of a sample that are printed, unless another number is given.
const DEFAULT_LEVELS: i64 = 16;

/// The width of a drawn wave form, unless another is given.
const DEFAULT_WIDTH: i64 = 512;

/// Adds the commands of samples.
pub fn register(group: &mut Parser) {
   let samples = group.command("samples", "the samples: format, rate, loop, length");
   samples.run(list_samples);
   let sample = group.command("sample", "one sample's header and levels (DPCM decoded)");
   sample.argument("key");
   sample
      .argument("--levels")
      .whole()
      .default(DEFAULT_LEVELS)
      .help("levels to print");
   sample.argument("--png").help("draw its waveform into this PNG");
   sample.argument("--width").whole().default(DEFAULT_WIDTH);
   sample.run(show_sample);
   register_import(group);
   let set = group.command(
      "sample-set",
      "a sample's field: FIELD VALUE (pitch, loop, loop_start, length)",
   );
   set.argument("key");
   set.argument("field");
   set.argument("value");
   set.run(|given| {
      let audio = open(given)?;
      audio.set_sample_field(given.text("key"), given.text("field"), value(given.text("value")))?;
      save(&audio)
   });
}

fn register_import(group: &mut Parser) {
   let import = group.command("sample-import", "a WAV as a sample (the engine's wav_sample.py)");
   import.argument("wav");
   import.argument("name");
   import.argument("--dpcm").flag().help("DPCM4 compression");
   import
      .argument("--lookahead")
      .whole()
      .default(1)
      .help("DPCM search depth 1-8");
   import
      .argument("--no-pad")
      .dest("pad")
      .flag_off()
      .help("DPCM: stop after the last sample");
   import
      .argument("--loop-start")
      .whole()
      .help("loop from this sample (turns the loop on)");
   import
      .argument("--length")
      .whole()
      .help("samples played (the loop end)");
   import
      .argument("--key")
      .help("the key it was recorded at (number or name, default the file's or c4 = 60)");
   import.argument("--tune").decimal().help("tuning in cents");
   import
      .argument("--replace")
      .flag()
      .help("replace the sample of that key");
   import.run(import_sample);
}

/// Whether a sample loops, and from where.
fn loop_text(sample: &Json) -> String {
   if sample.get("loop").is_some_and(Json::is_true) {
      let start = sample.get("loop_start").map_or("0".to_string(), plain);
      format!("loop from {start}")
   } else {
      "one-shot".to_string()
   }
}

fn list_samples(given: &Arguments) -> Outcome<u8> {
   let audio = open(given)?;
   let data = audio.document.data();

   for sample in data.entries(Kind::Sample.section()) {
      let rate = whole_of(sample.get("pitch")).unwrap_or_default() as f64 / PITCH_SCALE;
      println!(
         "{}: {} {rate:.1} Hz, {} samples, {}, {}",
         shown(sample, "key"),
         sample.get("format").map_or(PCM8.to_string(), plain),
         shown(sample, "length"),
         loop_text(sample),
         shown(sample, "data")
      );
   }

   Ok(DONE)
}

fn show_sample(given: &Arguments) -> Outcome<u8> {
   let audio = open(given)?;
   let key = given.text("key");
   let entry = audio.entry(key)?;
   println!("{}", ONE_LINE.format(&entry));
   let levels = audio.sample_levels(key, None)?;
   let most = given.whole("levels");
   let places = usize::try_from(most.unsigned_abs()).unwrap_or(usize::MAX);
   // Below 0 it leaves out so many at the end.
   let count = if most < 0 {
      levels.len().saturating_sub(places)
   } else {
      levels.len().min(places)
   };
   let printed: Vec<String> = levels[..count].iter().map(ToString::to_string).collect();
   let more = if levels.len() as i64 > most { " ..." } else { "" };
   println!("{}{more}", printed.join(" "));

   if let Some(path) = given.maybe("png").filter(|path| !path.is_empty()) {
      let start = whole_of(entry.get("loop_start")).unwrap_or_default();
      let start = entry.get("loop").is_some_and(Json::is_true).then_some(start);
      png_file::write(Path::new(path), &picture(&levels, given.whole("width"), start))?;
      println!("wrote {path}");
   }

   Ok(DONE)
}

fn import_sample(given: &Arguments) -> Outcome<u8> {
   let audio = open(given)?;
   let key = given.maybe("key").filter(|key| !key.is_empty());
   let settings = Settings {
      format: if given.flag("dpcm") { DPCM4 } else { PCM8 }.to_string(),
      lookahead: given.whole("lookahead"),
      is_padded: given.flag("pad"),
      loop_start: given.maybe_whole("loop_start"),
      length: given.maybe_whole("length"),
      key: key.map(|key| parse_key(key, "key")).transpose()?,
      cents: given.maybe_decimal("tune"),
   };
   let wav = Path::new(given.text("wav"));
   let entry = audio.import_wav(wav, given.text("name"), &settings, given.flag("replace"))?;
   println!(
      "{}: {}, pitch {}, {} samples, {}, {}",
      shown(&entry, "key"),
      shown(&entry, "format"),
      shown(&entry, "pitch"),
      shown(&entry, "length"),
      loop_text(&entry),
      shown(&entry, "data")
   );
   save(&audio)
}
