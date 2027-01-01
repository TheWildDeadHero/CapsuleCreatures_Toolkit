//! The samples: their pitch and loop, their wave form and how they sound, and WAV files taken in.

use std::path::Path;
use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, Panel, choice_of, column, key_list, picture, row, still_there};
use super::render_bar::{BarDeed, RenderBar};
use super::wave_view::{PEAK_8, WaveView};
use crate::audio::previews::DEFAULT_NOTE_TICKS;
use crate::audio::samples::{PITCH_SCALE, convert_wav};
use crate::audio::{AudioManifest, Kind};
use crate::compilers::audio::checks::whole_of;
use crate::compilers::audio::commands::{BYTE_MAX, MAX_KEY};
use crate::compilers::audio::wav_sample::{BASE_KEY, DPCM4, PCM8, Sample, Settings};
use crate::json::{Json, plain};
use crate::studio::canvas::Canvas;
use crate::studio::form::{Element, Input, Kind as Form};
use crate::studio::page::{Answer, Ask, AskKind, SoundChange};

/// The highest count and pitch that can be typed.
const MOST: i64 = i32::MAX as i64;

/// The steps DPCM can look ahead.
const LOOKAHEAD: (i64, i64) = (1, 8);

/// The tuning's limit in cents, either way.
const MOST_CENTS: f64 = 1200.0;

/// Digits of the tuning after the point.
const CENT_DIGITS: u32 = 1;

/// Voices named where a sample is used.
const SHOWN_USERS: usize = 4;

const BROWSE: &str = "import.browse";

/// A value that is used instead of the file's while its box is ticked.
#[derive(Clone, Copy, Debug)]
struct Own {
   is_used: bool,
   value: i64,
}

impl Own {
   fn of(value: i64) -> Self {
      Self {
         is_used: false,
         value,
      }
   }

   fn given(self) -> Option<i64> {
      self.is_used.then_some(self.value)
   }
}

/// What is filled in to take a WAV file in.
struct WavForm {
   path: String,
   name: String,
   format: String,
   lookahead: i64,
   is_padded: bool,
   loop_start: Own,
   length: Own,
   key: Own,
   has_cents: bool,
   cents: f64,
   replaces: bool,
   status: String,
}

impl Default for WavForm {
   fn default() -> Self {
      Self {
         path: String::new(),
         name: String::new(),
         format: PCM8.to_string(),
         lookahead: LOOKAHEAD.0,
         is_padded: true,
         loop_start: Own::of(0),
         length: Own::of(1),
         key: Own::of(BASE_KEY),
         has_cents: false,
         cents: 0.0,
         replaces: false,
         status: "Convert to preview the sample before it is added".to_string(),
      }
   }
}

impl WavForm {
   fn settings(&self) -> Settings {
      Settings {
         format: self.format.clone(),
         lookahead: self.lookahead,
         is_padded: self.is_padded,
         loop_start: self.loop_start.given(),
         length: self.length.given(),
         key: self.key.given(),
         cents: self.has_cents.then_some(self.cents),
      }
   }

   fn form(&self) -> Element {
      let own = |id: &str, label: &str, own: Own, first: i64, last: i64| {
         let number = Element::number(format!("import.{id}"), "", own.value, first, last);
         [
            Element::check(format!("import.use_{id}"), label, own.is_used),
            number.when(own.is_used),
         ]
      };
      let mut numbers = Vec::new();
      numbers.extend(own("loop", "Loop from", self.loop_start, 0, MOST));
      numbers.extend(own("length", "Length", self.length, 1, MOST));
      numbers.extend(own("key", "Base key", self.key, 0, MAX_KEY));
      numbers.push(Element::check("import.use_tune", "Tune", self.has_cents));
      let range = (-MOST_CENTS, MOST_CENTS);
      let cents = Element::decimal("import.tune", "", self.cents, range, CENT_DIGITS).in_unit(" cents");
      numbers.push(cents.when(self.has_cents));
      let (first, last) = LOOKAHEAD;
      let elements = vec![
         row(
            "import.file",
            vec![
               Element::line("import.path", "WAV", &self.path)
                  .with_hint("a WAV file (PCM 8/16/24/32-bit or float, mono)")
                  .growing(),
               Element::button(BROWSE, "Browse...", ""),
            ],
         ),
         row(
            "import.kind",
            vec![
               Element::line("import.name", "Name", &self.name).with_hint("sample name"),
               choice_of("import.format", "Format", &self.format, [PCM8, DPCM4]),
               Element::number("import.lookahead", "Lookahead", self.lookahead, first, last),
               Element::check("import.pad", "Whole DPCM blocks", self.is_padded),
               Element::check("import.replace", "Replace a sample of that name", self.replaces),
            ],
         ),
         row("import.numbers", numbers),
         row(
            "import.buttons",
            vec![
               Element::button(
                  "import.convert",
                  "Convert",
                  "Convert the WAV and show it (nothing changes)",
               ),
               Element::button("import.add", "Import", "Add the sample to the manifest"),
            ],
         ),
         Element::text("import.status", &self.status),
      ];
      Element::section("import", "Import a WAV", true, elements)
   }

   /// Takes a new value.
   fn input(&mut self, part: &str, input: &Input) {
      let text = input.text().unwrap_or_default();
      let flag = input.flag();
      let number =
         |old: i64, first: i64, last: i64| input.number().map_or(old, |number| number.clamp(first, last));

      match part {
         "path" => self.path = text.trim().to_string(),
         "name" => self.name = text.trim().to_string(),
         "format" => self.format = text.to_string(),
         "lookahead" => self.lookahead = number(self.lookahead, LOOKAHEAD.0, LOOKAHEAD.1),
         "pad" => self.is_padded = flag,
         "replace" => self.replaces = flag,
         "use_loop" => self.loop_start.is_used = flag,
         "loop" => self.loop_start.value = number(self.loop_start.value, 0, MOST),
         "use_length" => self.length.is_used = flag,
         "length" => self.length.value = number(self.length.value, 1, MOST),
         "use_key" => self.key.is_used = flag,
         "key" => self.key.value = number(self.key.value, 0, MAX_KEY),
         "use_tune" => self.has_cents = flag,
         "tune" => {
            let cents = text.trim().replace(',', ".").parse::<f64>().ok();
            let cents = cents.filter(|cents| cents.is_finite());
            self.cents = cents.map_or(self.cents, |cents| cents.clamp(-MOST_CENTS, MOST_CENTS));
         }
         _ => {}
      }
   }
}

/// The tab.
pub struct SamplesTab {
   desk: Desk,
   keys: Vec<String>,
   chosen: String,
   /// The sample and the revision the wave form is of; nothing while a converted file is shown.
   made_for: Option<(String, u64)>,
   play_key: i64,
   wave: WaveView,
   bar: RenderBar,
   import: WavForm,
}

fn is_loop(entry: &Json) -> bool {
   entry.get("loop").is_some_and(Json::is_true)
}

fn place_of(number: i64) -> Option<usize> {
   usize::try_from(number).ok()
}

impl SamplesTab {
   /// The tab for a manifest.
   pub fn new(audio: &Rc<AudioManifest>) -> Self {
      Self {
         desk: Desk::new(audio),
         keys: Vec::new(),
         chosen: String::new(),
         made_for: None,
         play_key: BASE_KEY,
         wave: WaveView::new("No sample"),
         bar: RenderBar::new("bar", "Render note"),
         import: WavForm::default(),
      }
   }

   fn entry(&self) -> Json {
      self.desk.audio.entry(&self.chosen).unwrap_or_default()
   }

   fn facts(&self) -> String {
      if self.chosen.is_empty() {
         return "No sample".to_string();
      }

      let entry = self.entry();
      let shown = |field: &str, usual: &str| entry.get(field).map_or(usual.to_string(), plain);
      let rate = whole_of(entry.get("pitch")).unwrap_or_default() as f64 / PITCH_SCALE;
      let file = entry.text("data").unwrap_or_default();
      let waits = self.desk.audio.document.imported_files().get(file).is_some();
      let state = if waits {
         " (imported, saved with the manifest)"
      } else {
         ""
      };
      let users = self.desk.audio.users(&self.chosen);
      let named = users
         .iter()
         .take(SHOWN_USERS)
         .cloned()
         .collect::<Vec<_>>()
         .join(", ");
      let named = if users.is_empty() {
         String::new()
      } else {
         format!(" ({named}...)")
      };
      format!(
         "{}: {}, {rate:.1} Hz at key {BASE_KEY}, {} samples, data {}{state}; used by {} voices{named}",
         self.chosen,
         shown("format", PCM8),
         shown("length", "None"),
         shown("data", "None"),
         users.len()
      )
   }

   fn read_wave(&mut self) {
      let made_for = Some((self.chosen.clone(), self.desk.audio.document.revision()));

      if made_for == self.made_for {
         return;
      }

      self.made_for = made_for;

      if self.chosen.is_empty() {
         self.wave.tell("No sample");
         return;
      }

      let entry = self.entry();
      let start = whole_of(entry.get("loop_start")).unwrap_or_default();

      match self.desk.audio.sample_levels(&self.chosen, None) {
         Ok(levels) => {
            let levels = levels.into_iter().map(i32::from).collect();
            let start = place_of(start).filter(|_| is_loop(&entry));
            self.wave.show(levels, PEAK_8, start);
         }
         Err(problem) => self.wave.tell(problem.message()),
      }
   }

   fn set_field(&mut self, field: &str, value: Option<Json>) {
      let Some(value) = value.filter(|value| self.entry().get(field) != Some(value)) else {
         return;
      };
      let sample = self.chosen.clone();
      self.desk.edit(&format!("{field} of {sample}"), |audio| {
         audio.set_sample_field(&sample, field, value)
      });
   }

   fn render(&mut self) {
      if self.chosen.is_empty() {
         return;
      }

      let voice = Json::object([
         ("kind", "sample".into()),
         ("sample", self.chosen.as_str().into()),
         ("key", BASE_KEY.into()),
         ("attack", BYTE_MAX.into()),
         ("decay", 0.into()),
         ("sustain", BYTE_MAX.into()),
         ("release", 0.into()),
      ]);
      let options = self.bar.options();
      let job = self
         .desk
         .audio
         .note_job(&voice, self.play_key, DEFAULT_NOTE_TICKS, &options, &|_, _| {});
      self.bar.start(job, &self.chosen, false);
   }

   // -- WAV files ----------------------------------------------------------------------------------------------------

   /// Shows what the file becomes.
   fn convert(&mut self) {
      if self.import.path.is_empty() {
         self.import.status = "Choose a WAV first".to_string();
         return;
      }

      let converted = convert_wav(Path::new(&self.import.path), &self.import.settings());
      let shown = converted.and_then(|sample| Ok((sample.levels()?, sample)));

      match shown {
         Ok((levels, sample)) => {
            let Sample {
               format,
               pitch,
               is_loop,
               loop_start,
               length,
               data,
            } = sample;
            let levels = levels.into_iter().map(i32::from).collect();
            let start = place_of(loop_start).filter(|_| is_loop);
            self.wave.show(levels, PEAK_8, start);
            let ending = if is_loop {
               format!("loop from {loop_start}")
            } else {
               "one-shot".to_string()
            };
            self.import.status = format!(
               "{format}, {:.1} Hz at key {BASE_KEY}, {length} samples, {} data bytes, {ending}",
               f64::from(pitch) / PITCH_SCALE,
               data.len()
            );
         }
         Err(problem) => self.import.status = problem.to_string(),
      }
   }

   fn add(&mut self) {
      if self.import.path.is_empty() || self.import.name.is_empty() {
         self.import.status = "Choose a WAV and a name first".to_string();
         return;
      }

      let path = Path::new(&self.import.path).to_path_buf();
      let (name, settings, replaces) = (
         self.import.name.clone(),
         self.import.settings(),
         self.import.replaces,
      );
      let title = format!(
         "Import {}",
         path.file_name().unwrap_or_default().to_string_lossy()
      );
      let added = self.desk.edit(&title, |audio| {
         audio.import_wav(&path, &name, &settings, replaces)
      });

      if added.is_some() {
         let key = Kind::Sample.key(&name);
         self.import.status = format!("Added {key} (its data is written when the manifest is saved)");
         self.chosen = key;
      }
   }

   fn fields(&self) -> Element {
      let entry = self.entry();
      let number = |field: &str, usual: i64| whole_of(entry.get(field)).unwrap_or(usual);
      let is_open = !self.chosen.is_empty();
      row(
         "fields",
         vec![
            Element::number("pitch", "Pitch", number("pitch", 0), 0, MOST)
               .with_tip("The playback rate in Hz x 1024 at key 60 (the base key)")
               .when(is_open),
            Element::check("loop", "Loop", is_loop(&entry)).when(is_open),
            Element::number("loop_start", "Loop start", number("loop_start", 0), 0, MOST).when(is_open),
            Element::number("length", "Length", number("length", 1), 1, MOST).when(is_open),
            Element::number("play_key", "Play key", self.play_key, 0, MAX_KEY)
               .with_tip("The key Play plays (60: the sample's own rate)"),
         ],
      )
   }
}

impl Panel for SamplesTab {
   fn id(&self) -> &'static str {
      "audio_samples"
   }

   fn title(&self) -> &'static str {
      "Samples"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      let list = column(
         "list",
         vec![
            Element::heading("list_title", "Samples"),
            key_list("samples", &self.chosen, &self.keys),
         ],
      )
      .wide(LIST_WIDTH);
      let sample = Element::group(
         Form::Scroll,
         "sample",
         vec![
            Element::text("facts", self.facts()),
            self.fields(),
            picture("wave"),
            self.bar.form(Vec::new()),
            self.import.form(),
         ],
      );
      Element::group(Form::Split, "split", vec![list, sample]).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match self.bar.input(&mut self.desk, id, &input) {
         BarDeed::NotMine => {}
         BarDeed::Done => return,
         BarDeed::Render => return self.render(),
      }

      match id {
         "samples" => {
            self.chosen = input.text().unwrap_or_default().to_string();
            // A converted file may be shown instead of the sample.
            self.made_for = None;
         }
         "pitch" | "loop_start" | "length" => self.set_field(id, input.number().map(Json::from)),
         "loop" => self.set_field("loop", Some(input.flag().into())),
         "play_key" => {
            self.play_key = input.number().map_or(self.play_key, |key| key.clamp(0, MAX_KEY));
         }
         BROWSE => {
            let patterns = ["*.wav"];
            self
               .desk
               .ask(Ask::path(BROWSE, AskKind::OpenFile, "Import a WAV", &patterns));
         }
         "import.convert" => self.convert(),
         "import.add" => self.add(),
         _ => {
            if let Some(part) = id.strip_prefix("import.") {
               self.import.input(part, &input);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if id != BROWSE {
         self.bar.answer(id, answer);
      } else if let Some(path) = answer.name("path") {
         self.import.path = path.to_string();

         if self.import.name.is_empty() {
            let stem = Path::new(path).file_stem().unwrap_or_default();
            self.import.name = stem.to_string_lossy().into_owned();
         }
      }
   }

   fn refresh(&mut self) {
      self.keys = self.desk.audio.keys(Kind::Sample);
      self.chosen = still_there(&self.chosen, &self.keys);
      self.read_wave();
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      (id == "wave").then_some(&mut self.wave as &mut dyn Canvas)
   }

   fn canvas_to_draw(&self, id: &str) -> Option<&dyn Canvas> {
      (id == "wave").then_some(&self.wave as &dyn Canvas)
   }

   fn is_moving(&self) -> bool {
      self.bar.is_moving()
   }

   fn tick(&mut self, now: u64) {
      if self.bar.tick(now).is_finished {
         self.desk.touch();
      }
   }

   fn hidden(&mut self) {
      self.bar.stop();
   }

   fn sound_failed(&mut self, problem: &str) {
      if let Some(file) = self.bar.sound_failed(problem) {
         self.desk.open_outside(file);
      }
   }

   fn take_sound(&mut self) -> Option<SoundChange> {
      self.bar.take_sound()
   }
}
