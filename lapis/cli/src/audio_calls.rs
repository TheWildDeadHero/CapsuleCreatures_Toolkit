//! Runs a list of calls to the audio compilers and prints what each gives, to compare them with the engine's.
//! Bytes are written as hexadecimal digits.

use std::path::Path;

use studio_core::audio::renderer::{ClipSound, Play, Request, Table, render_files};
use studio_core::compilers::audio::{assembler, decoder, dpcm, midi, table_code, wav_sample};
use studio_core::json::{self, Json};
use studio_core::{Outcome, StudioError, refuse};

/// Runs the calls of a JSON file: a list of objects with "call" and its arguments. Prints a line per call, "ok" with
/// the result or "error" with the message.
pub fn run(file: &str) -> Outcome<bool> {
   let text = std::fs::read_to_string(file).map_err(|e| StudioError::new(format!("{file}: {e}")))?;

   for call in json::parse(&text)?.as_array().into_iter().flatten() {
      let line = match one(call) {
         Ok(result) => Json::object([("ok", result)]),
         Err(problem) => Json::object([("error", problem.message().into())]),
      };
      println!("{}", json::format_flat(&line));
   }

   Ok(true)
}

fn bytes(call: &Json) -> Vec<u8> {
   let digits = call.text("data").unwrap_or_default();
   (0..digits.len() / 2)
      .map(|index| u8::from_str_radix(&digits[index * 2..index * 2 + 2], 16).unwrap_or_default())
      .collect()
}

fn digits(data: &[u8]) -> Json {
   data
      .iter()
      .map(|byte| format!("{byte:02x}"))
      .collect::<String>()
      .into()
}

fn one(call: &Json) -> Outcome<Json> {
   let whole = |name: &str| call.integer(name);
   let is_set = |name: &str| call.get(name).is_some_and(Json::is_true);

   match call.text("call").unwrap_or_default() {
      "table" => table(call),
      "assemble" => {
         let song = assembler::assemble(call.text("text").unwrap_or_default(), "song")?;
         Ok(Json::object([
            ("data", digits(&song.data)),
            ("tracks", Json::array(song.tracks)),
         ]))
      }
      "decode" => {
         let data = bytes(call);
         let tracks: Vec<i64> = call
            .entries("tracks")
            .iter()
            .filter_map(Json::as_integer)
            .collect();
         let commands = decoder::decode(&data).into_iter().map(|command| {
            Json::array([
               command.at.into(),
               command.text.into(),
               command.target.map(i64::from).into(),
               Json::from(command.problem),
            ])
         });
         Ok(Json::object([
            ("commands", Json::array(commands)),
            ("text", decoder::disassemble(&data, &tracks).into()),
            (
               "problems",
               Json::array(decoder::song_problems(&data, &tracks, "song")),
            ),
         ]))
      }
      "midi" => {
         let options = midi::Options::parse(call.text("options").unwrap_or_default())?;
         let song = midi::convert(&bytes(call), &options, "song")?;
         Ok(Json::object([
            ("entry", song.entry(&format!("song:{}", song.name), "x.seq")),
            ("data", digits(&song.data)),
            ("listing", song.listing()?.into()),
            ("frames", midi::frames_to_end(&song.runs()?).into()),
         ]))
      }
      "wav" => {
         let settings = wav_sample::Settings {
            format: call.text("format").unwrap_or(wav_sample::PCM8).to_string(),
            lookahead: whole("lookahead").unwrap_or(1),
            is_padded: is_set("pad"),
            loop_start: whole("loop_start"),
            length: whole("length"),
            key: whole("key"),
            cents: call
               .get("cents")
               .and_then(|cents| json::plain(cents).parse().ok()),
         };
         let sample = wav_sample::convert(&wav_sample::read(&bytes(call))?, &settings)?;
         Ok(Json::object([
            ("entry", sample.entry("sample:X", "x.bin")),
            ("data", digits(&sample.data)),
         ]))
      }
      "render" => render(call),
      "unpack" => {
         let count = usize::try_from(whole("count").unwrap_or_default()).unwrap_or_default();
         let levels = dpcm::decode(&bytes(call), count)?;
         Ok(Json::array(levels.into_iter().map(i64::from)))
      }
      other => refuse!("no call {other}"),
   }
}

fn table(call: &Json) -> Outcome<Json> {
   let path = Path::new(call.text("file").unwrap_or_default());
   let size = |name: &str, default: usize| {
      let given = call.integer(name).and_then(|value| usize::try_from(value).ok());
      given.unwrap_or(default)
   };
   let part_bytes = size("part_bytes", table_code::DEFAULT_PART_BYTES);
   let code = table_code::compile(path, size("parts", 0), part_bytes)?;
   let used = table_code::usage(path)?;
   let mut shown = Json::object([]);

   for (category, names) in used {
      let mut counts = Json::object([]);
      names.iter().for_each(|(name, count)| counts.set(name, *count));
      shown.set(category, counts);
   }

   Ok(Json::object([
      ("main", code.main.as_str().into()),
      ("parts", Json::array(code.parts.iter().map(String::as_str))),
      ("notes", Json::array(code.notes.iter().map(String::as_str))),
      (
         "depends",
         table_code::dependency_line(Path::new("out.cpp"), &code.read).into(),
      ),
      ("used", shown),
   ]))
}

/// Renders a sound or clip of a manifest into a folder.
fn render(call: &Json) -> Outcome<Json> {
   let (manifest, set) = table_code::load(Path::new(call.text("file").unwrap_or_default()))?;
   let number = |name: &str| call.integer(name).unwrap_or_default();
   let is_set = |name: &str| call.get(name).is_some_and(Json::is_true);
   let request = Request {
      play: match call.integer("sound") {
         Some(sound) => Play::Sound(sound as usize),
         None => Play::Clip(ClipSound {
            clip: number("clip") as usize,
            volume: number("volume") as u8,
            pan: number("pan") as i8,
            pitch: number("pitch") as i16,
            hold: number("hold") as u16,
            release: number("release") as u8,
            chorus: number("chorus") as u8,
            priority: number("priority") as u8,
            offset: number("offset") as u32,
         }),
      },
      then: call
         .integer("then")
         .map(|sound| (sound as usize, number("then_frame") as u32)),
      tail: number("tail") as u32,
      most_frames: number("frames") as u32,
      is_fixed: false,
      is_mono: is_set("mono"),
      is_fine: is_set("hq"),
   };
   let folder = Path::new(call.text("out").unwrap_or_default());
   render_files(&Table::new(&manifest, &set), &request, folder, true, &|| false)
}
