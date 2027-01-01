//! The instrument sets: the voices each reads, a voice's fields and envelope, key splits, drums, and the banks.

use std::rc::Rc;

use super::bank_view::BankView;
use super::desk::{Desk, Panel, choice_of, column, key_list, page, picture, reading, row, still_there};
use super::envelope_view::EnvelopeView;
use super::key_strip::KeyStrip;
use super::render_bar::{BarDeed, RenderBar};
use super::voice_form::{field_input, voice_fields};
use crate::audio::envelopes::{Envelope, SAMPLE_FULL};
use crate::audio::keymaps::KeyRange;
use crate::audio::voices::{WindowVoice, voice_line};
use crate::audio::{AudioManifest, Kind};
use crate::compilers::audio::checks::{SET_VOICES, whole_of};
use crate::compilers::audio::commands::{BYTE_MAX, MAX_KEY, key_name};
use crate::compilers::audio::voices::VOICE_KINDS;
use crate::compilers::audio::wav_sample::BASE_KEY;
use crate::json::Json;
use crate::studio::canvas::Canvas;
use crate::studio::form::{CellForm, Element, Input, Kind as Form, Row};
use crate::studio::page::{Answer, SoundChange};

/// The highest first voice a set can have.
const MOST_OFFSET: i64 = u16::MAX as i64;

/// The frames a note is held in the envelope's picture.
const HELD: (i64, i64) = (1, 600);
const USUAL_HELD: i64 = 30;

/// Widths the lists start with, in pixels.
const SETS_WIDTH: i32 = 220;
const VOICES_WIDTH: i32 = 420;

/// Kinds of voices that are made of others.
const SPLIT: &str = "split";
const DRUMS: &str = "drums";
const NO_VOICE: &str = "none";

/// The pages beside the voices.
const VOICE_PAGE: &str = "voice_page";

const SPLIT_HELP: &str = "Select a split voice (a key split: a keymap picks a voice of a set per key)";
const DRUMS_HELP: &str =
   "Select a drum set voice (each key plays its own voice of the set, at that voice's key and pan)";

/// The voices of a set as the table shows them.
struct Line {
   entry: WindowVoice,
   /// The other sets that read it.
   others: Vec<String>,
}

/// The tab.
pub struct InstrumentsTab {
   desk: Desk,
   sets: Vec<String>,
   chosen: String,
   /// What is told of the set.
   facts: String,
   /// The set's first voice in its bank; nothing when its voices are its own.
   offset: Option<i64>,
   new_offset: i64,
   new_name: String,
   lines: Vec<Line>,
   program: usize,
   container: String,
   shows_empty: bool,
   new_kind: String,
   side: String,
   envelope: EnvelopeView,
   held: i64,
   play_key: i64,
   bar: RenderBar,
   keys: KeyStrip,
   ranges: Vec<(KeyRange, Option<Json>)>,
   entry_value: i64,
   drums: Vec<(usize, Json)>,
   banks: BankView,
   overlaps: Vec<String>,
}

fn kind_of(voice: Option<&Json>) -> &str {
   voice.and_then(|voice| voice.text("kind")).unwrap_or_default()
}

impl InstrumentsTab {
   /// The tab for a manifest.
   pub fn new(audio: &Rc<AudioManifest>) -> Self {
      Self {
         desk: Desk::new(audio),
         sets: Vec::new(),
         chosen: String::new(),
         facts: String::new(),
         offset: None,
         new_offset: 0,
         new_name: String::new(),
         lines: Vec::new(),
         program: 0,
         container: String::new(),
         shows_empty: false,
         new_kind: VOICE_KINDS[0].to_string(),
         side: VOICE_PAGE.to_string(),
         envelope: EnvelopeView::default(),
         held: USUAL_HELD,
         play_key: BASE_KEY,
         bar: RenderBar::new("bar", "Play note"),
         keys: KeyStrip::default(),
         ranges: Vec::new(),
         entry_value: 0,
         drums: Vec::new(),
         banks: BankView::default(),
         overlaps: Vec::new(),
      }
   }

   fn line(&self) -> Option<&Line> {
      self.lines.iter().find(|line| line.entry.index == self.program)
   }

   fn voice(&self) -> Option<&Json> {
      self.line()?.entry.voice.as_ref()
   }

   /// The chosen voice when it is of a kind.
   fn voice_of(&self, kind: &str) -> Option<&Json> {
      self.voice().filter(|voice| kind_of(Some(voice)) == kind)
   }

   // -- following the manifest ---------------------------------------------------------------------------------------

   fn read_set(&mut self) {
      let audio = Rc::clone(&self.desk.audio);
      self.lines.clear();
      self.offset = None;
      self.container.clear();

      if self.chosen.is_empty() {
         self.facts = "No instrument set".to_string();
         return;
      }

      let read = audio
         .window(&self.chosen)
         .and_then(|window| Ok((audio.window_voices(&self.chosen, SET_VOICES)?, window)));

      let (voices, window) = match read {
         Ok(read) => read,
         Err(problem) => {
            self.facts = problem.to_string();
            return;
         }
      };

      if window.container == self.chosen {
         self.facts = format!("{} voices of its own", window.length);
      } else {
         self.facts = format!("Window of {} ({} voices)", window.container, window.length);
         self.offset = i64::try_from(window.offset).ok();
      }

      self.new_offset = self.offset.unwrap_or_default();
      self.container = window.container;
      let shown = voices
         .into_iter()
         .filter(|entry| entry.voice.is_some() || self.shows_empty);
      self.lines = shown
         .map(|entry| {
            let mut others = entry.position.map_or(Vec::new(), |position| {
               audio.sets_reading(&self.container, position)
            });
            others.retain(|set| *set != self.chosen);
            Line { entry, others }
         })
         .collect();

      if self.line().is_none() {
         self.program = self.lines.first().map_or(0, |line| line.entry.index);
      }
   }

   fn read_voice(&mut self) {
      let audio = Rc::clone(&self.desk.audio);
      let voice = self.voice().cloned();
      let envelope = voice
         .as_ref()
         .filter(|voice| ![NO_VOICE, SPLIT, DRUMS].contains(&kind_of(Some(voice))))
         .map(Envelope::of);

      match envelope {
         Some(envelope) => self
            .envelope
            .show(envelope.levels(self.held), envelope.full(), self.held),
         None => self.envelope.show(Vec::new(), SAMPLE_FULL, 0),
      }

      let split = voice.as_ref().filter(|voice| kind_of(Some(voice)) == SPLIT);
      let ranges = split.and_then(|voice| audio.split_voices(voice).ok());
      self.ranges = ranges.unwrap_or_default();
      let mut entries = Vec::new();

      for (range, _) in &self.ranges {
         let entry = range.voice().unwrap_or_default();
         entries.extend(std::iter::repeat_n(entry, range.last + 1 - range.first));
      }

      self.keys.show(entries);
      let drums = voice.as_ref().filter(|voice| kind_of(Some(voice)) == DRUMS);
      let drums = drums.and_then(|voice| audio.window_voices(voice.text("instruments")?, SET_VOICES).ok());
      self.drums = drums
         .into_iter()
         .flatten()
         .filter_map(|entry| Some((entry.index, entry.voice?)))
         .filter(|(_, voice)| kind_of(Some(voice)) != NO_VOICE)
         .collect();
   }

   fn read_banks(&mut self) {
      let banks = self.desk.audio.banks();
      let lines = banks.iter().flat_map(|bank| {
         bank.overlaps().into_iter().map(|(one, other, shared)| {
            format!(
               "{}: {one} and {other} share {shared} voices (a program past one set's voices reads the other's)",
               bank.key
            )
         })
      });
      self.overlaps = lines.collect();

      if self.overlaps.is_empty() {
         self.overlaps.push("No windows overlap".to_string());
      }

      self.banks.show(banks, &self.chosen);
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   /// The name typed for something new; without one it says so.
   fn typed_name(&mut self, what: &str) -> Option<String> {
      let name = self.new_name.trim().to_string();

      if name.is_empty() {
         self.desk.say(format!("Type the new {what}'s name first"));
         return None;
      }

      Some(name)
   }

   fn add_set(&mut self, is_window: bool) {
      let Some(name) = self.typed_name("set") else {
         return;
      };
      let bank = if is_window {
         let own = self.offset.map(|_| self.container.clone());
         let bank = own.or_else(|| self.desk.audio.keys(Kind::Bank).into_iter().next());

         if bank.is_none() {
            self.desk.say("There is no bank: add one first");
            return;
         }

         bank
      } else {
         None
      };
      let offset = self.new_offset;
      let key = Kind::Instruments.key(&name);
      let added = self.desk.edit(&format!("Add {key}"), |audio| {
         audio.add_set(&name, bank.as_deref().map(|bank| (bank, offset)))
      });

      if let Some(key) = added {
         self.new_name.clear();
         self.chosen = key;
         self.program = 0;
      }
   }

   fn add_bank(&mut self) {
      let Some(name) = self.typed_name("bank") else {
         return;
      };

      if self
         .desk
         .edit(&format!("Add bank {name}"), |audio| audio.add_bank(&name))
         .is_some()
      {
         self.new_name.clear();
      }
   }

   fn append_voice(&mut self) {
      if self.container.is_empty() {
         return;
      }

      let (container, kind) = (self.container.clone(), self.new_kind.clone());
      self.desk.edit(&format!("Add voice to {container}"), |audio| {
         audio.add_voice(&container, audio.new_voice(&kind, None)?)
      });
   }

   fn set_kind(&mut self, kind: &str) {
      let Some(voice) = self.voice().filter(|voice| kind_of(Some(voice)) != kind).cloned() else {
         return;
      };
      let (set, program) = (self.chosen.clone(), self.program);
      self.desk.edit(&format!("Voice {program} as {kind}"), |audio| {
         audio.set_voice(&set, program as i64, audio.new_voice(kind, Some(&voice))?)
      });
   }

   fn set_field(&mut self, id: &str, input: &Input) {
      let change = self.voice().and_then(|voice| field_input(voice, id, input));
      let Some((field, value)) = change else {
         return;
      };
      let (set, program) = (self.chosen.clone(), self.program);
      self.desk.edit(&format!("{field} of voice {program}"), |audio| {
         audio.set_voice_field(&set, program, field, Some(value))
      });
   }

   fn move_window(&mut self, offset: i64) {
      self.new_offset = offset.clamp(0, MOST_OFFSET);

      if self.offset.is_some_and(|own| own != self.new_offset) {
         let (set, offset) = (self.chosen.clone(), self.new_offset);
         self.desk.edit(&format!("Window of {set}"), |audio| {
            audio.set_offset(&set, offset)
         });
      }
   }

   // -- key splits and drums -----------------------------------------------------------------------------------------

   /// The entry field follows the chosen keys.
   fn keys_chosen(&mut self) {
      if let Some((first, _)) = self.keys.chosen()
         && let Some((range, _)) = self
            .ranges
            .iter()
            .find(|(range, _)| (range.first..=range.last).contains(&first))
      {
         self.entry_value = whole_of(Some(&range.entry)).unwrap_or_default();
      }
   }

   fn set_keys(&mut self) {
      let Some(keymap) = self
         .voice_of(SPLIT)
         .and_then(|voice| voice.text("keymap"))
         .map(str::to_string)
      else {
         self.desk.say("Select a split voice first");
         return;
      };
      let Some((first, last)) = self.keys.chosen() else {
         self.desk.say("Select keys on the strip first");
         return;
      };
      let entry = self.entry_value;
      self.desk.edit(&format!("Keys of {keymap}"), |audio| {
         audio.set_keys(&keymap, first as i64, last as i64, entry)
      });
   }

   /// Shows the voice a key of the drums plays.
   fn open_drum(&mut self, key: &str) {
      let set = self.voice_of(DRUMS).and_then(|voice| voice.text("instruments"));

      if let (Some(set), Ok(key)) = (set.map(str::to_string), key.parse()) {
         self.shows_empty = true;
         self.chosen = set;
         self.program = key;
         self.side = VOICE_PAGE.to_string();
      }
   }

   fn render(&mut self) {
      let voice = self.voice().filter(|voice| kind_of(Some(voice)) != NO_VOICE);
      let Some(voice) = voice else {
         self.bar.say("Select a voice that plays");
         return;
      };
      let what = format!("song:{}_note_{}", kind_of(Some(voice)), key_name(self.play_key));
      let options = self.bar.options();
      let job = self
         .desk
         .audio
         .note_job(voice, self.play_key, self.held, &options, &|_, _| {});
      self.bar.start(job, &what, false);
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn set_side(&self) -> Element {
      let offset = Element::number("offset", "Window at", self.new_offset, 0, MOST_OFFSET)
         .with_tip("The window's first voice in its bank")
         .when(self.offset.is_some());
      let window_tip = "A new set reading the selected set's bank from the offset above";
      column(
         "sets_side",
         vec![
            Element::heading("sets_title", "Instrument sets"),
            key_list("sets", &self.chosen, &self.sets),
            Element::text("facts", &self.facts),
            offset,
            Element::line("new_name", "", &self.new_name).with_hint("new name"),
            Element::button("add_set", "Add set (own voices)", ""),
            Element::button("add_window", "Add window of this bank", window_tip),
            Element::button("add_bank", "Add bank", ""),
         ],
      )
      .wide(SETS_WIDTH)
   }

   fn voices_side(&self) -> Element {
      let rows = self.lines.iter().map(|line| {
         let voice = line.entry.voice.as_ref();
         let kind = voice.map_or("-", |voice| voice.text("kind").unwrap_or("?"));
         let text = voice_line(voice);
         let cells = [
            line.entry.index.to_string(),
            kind.to_string(),
            text.clone(),
            line.others.join(", "),
         ];
         Row::new(line.entry.index.to_string(), cells).with_tip(text)
      });
      let columns = ["Program", "Kind", "Voice", "Also in"].map(|title| (title, CellForm::Text));
      let chosen = self
         .line()
         .map_or(String::new(), |line| line.entry.index.to_string());
      let add_tip = "Append a voice of this kind to the set's voices or its bank";
      column(
         "voices_side",
         vec![
            Element::table("voices", chosen, columns, rows.collect()).growing(),
            Element::check(
               "show_empty",
               "Show entries past the bank (none voices)",
               self.shows_empty,
            ),
            row(
               "append",
               vec![
                  Element::button("append_voice", "Append voice", add_tip).when(!self.container.is_empty()),
                  choice_of("new_kind", "", &self.new_kind, VOICE_KINDS),
               ],
            ),
         ],
      )
      .wide(VOICES_WIDTH)
   }

   fn voice_facts(&self) -> String {
      let Some(line) = self.line() else {
         return "No voice selected".to_string();
      };
      let (Some(_), Some(position)) = (&line.entry.voice, line.entry.position) else {
         return "No voice: past the bank's end (a none voice)".to_string();
      };
      let sets = self.desk.audio.sets_reading(&self.container, position);
      format!(
         "Program {} of {}: {} voice {position}; a change reaches {}",
         self.program,
         self.chosen,
         self.container,
         sets.join(", ")
      )
   }

   fn voice_page(&self) -> Element {
      let voice = self.voice();
      let mut elements = vec![
         Element::text("voice_facts", self.voice_facts()),
         choice_of("kind", "Kind", kind_of(voice), VOICE_KINDS).when(voice.is_some()),
      ];
      elements.extend(voice.map(|voice| voice_fields(&self.desk.audio, voice)));
      let (first, last) = HELD;
      let key = Element::number("play_key", "Key", self.play_key, 0, MAX_KEY);
      elements.extend([
         Element::text(
            "envelope_title",
            "Envelope (level per frame; dashed: the note's end)",
         ),
         picture("envelope"),
         Element::number("held", "", self.held, first, last).in_unit(" frames held"),
         self.bar.form(vec![key]),
      ]);
      let inside = Element::group(Form::Scroll, "voice_scroll", elements).growing();
      page(VOICE_PAGE, "Voice", vec![inside])
   }

   fn split_page(&self) -> Element {
      let voice = self.voice_of(SPLIT).filter(|_| !self.ranges.is_empty());
      let help = voice.map_or(SPLIT_HELP.to_string(), |voice| {
         let name = |field: &str| voice.text(field).unwrap_or_default();
         format!(
            "{} picks a voice of {} per key; it plays at the note's key",
            name("keymap"),
            name("instruments")
         )
      });
      let rows = self.ranges.iter().enumerate().map(|(at, (range, voice))| {
         let entry = whole_of(Some(&range.entry)).unwrap_or_default();
         let keys = format!("{}-{}", key_name(range.first as i64), key_name(range.last as i64));
         Row::new(
            at.to_string(),
            [keys, entry.to_string(), voice_line(voice.as_ref())],
         )
      });
      let columns = ["Keys", "Entry", "Plays"].map(|title| (title, CellForm::Text));
      let chosen = self.keys.chosen().map_or(
         "Click a key; shift-click another for a range".to_string(),
         |(first, last)| {
            let (low, high) = (key_name(first as i64), key_name(last as i64));
            format!("Keys {low}-{high} ({first}-{last})")
         },
      );
      let set_tip = "Give the selected keys this entry of the split's instrument set";
      page(
         "split_page",
         "Key split",
         vec![
            Element::text("split_help", help),
            picture("keys"),
            row(
               "entry_row",
               vec![
                  Element::text("key_range", chosen).growing(),
                  Element::number("entry", "Entry", self.entry_value, 0, BYTE_MAX),
                  Element::button("set_keys", "Set keys", set_tip),
               ],
            ),
            Element::table("split", "", columns, rows.collect()).growing(),
         ],
      )
   }

   fn drums_page(&self) -> Element {
      let set = self.voice_of(DRUMS).and_then(|voice| voice.text("instruments"));
      let set = set.filter(|set| self.sets.iter().any(|own| own == set));
      let help = set.map_or(DRUMS_HELP.to_string(), |set| {
         let count = self.drums.len();
         format!("{set}: {count} keys play a voice (double-click one to edit it)")
      });
      let rows = self.drums.iter().map(|(key, voice)| {
         let cells = [key.to_string(), key_name(*key as i64), voice_line(Some(voice))];
         Row::new(key.to_string(), cells)
      });
      let columns = ["Key", "Name", "Voice"].map(|title| (title, CellForm::Text));
      page(
         "drums_page",
         "Drum set",
         vec![
            Element::text("drums_help", help),
            Element::table("drums", "", columns, rows.collect()).growing(),
         ],
      )
   }
}

impl Panel for InstrumentsTab {
   fn id(&self) -> &'static str {
      "audio_instruments"
   }

   fn title(&self) -> &'static str {
      "Instruments"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      let banks = page(
         "banks_page",
         "Bank windows",
         vec![picture("banks"), reading("overlaps", &self.overlaps)],
      );
      let pages = vec![self.voice_page(), self.split_page(), self.drums_page(), banks];
      let side = Element::group(Form::Tabs, "side", pages)
         .with_value(&self.side)
         .growing();
      let panes = vec![self.set_side(), self.voices_side(), side];
      Element::group(Form::Split, "split_panes", panes).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match self.bar.input(&mut self.desk, id, &input) {
         BarDeed::NotMine => {}
         BarDeed::Done => return,
         BarDeed::Render => return self.render(),
      }

      let text = input.text().unwrap_or_default().to_string();

      match id {
         "sets" => self.chosen = text,
         "offset" => self.move_window(input.number().unwrap_or(self.new_offset)),
         "new_name" => self.new_name = text,
         "add_set" => self.add_set(false),
         "add_window" => self.add_set(true),
         "add_bank" => self.add_bank(),
         "voices" => self.program = text.parse().unwrap_or(self.program),
         "show_empty" => self.shows_empty = input.flag(),
         "new_kind" => self.new_kind = text,
         "append_voice" => self.append_voice(),
         "side" => self.side = text,
         "kind" => self.set_kind(&text),
         "held" => {
            let (first, last) = HELD;
            self.held = input.number().map_or(self.held, |held| held.clamp(first, last));
         }
         "play_key" => {
            self.play_key = input.number().map_or(self.play_key, |key| key.clamp(0, MAX_KEY));
         }
         "entry" => self.entry_value = input.number().unwrap_or(self.entry_value),
         "set_keys" => self.set_keys(),
         "split" => {
            let range = text.parse().ok().and_then(|at: usize| self.ranges.get(at));

            if let Some((first, last)) = range.map(|(range, _)| (range.first, range.last)) {
               self.keys.choose(first, last);
               self.keys_chosen();
            }
         }
         "drums" => {
            if let Input::ActivateRow(key) = input {
               self.open_drum(&key);
            }
         }
         _ => self.set_field(id, &input),
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.bar.answer(id, answer);
   }

   fn refresh(&mut self) {
      self.sets = self.desk.audio.keys(Kind::Instruments);
      self.chosen = still_there(&self.chosen, &self.sets);
      self.read_set();
      self.read_voice();
      self.read_banks();
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      match id {
         "envelope" => Some(&mut self.envelope),
         "keys" => Some(&mut self.keys),
         "banks" => Some(&mut self.banks),
         _ => None,
      }
   }

   fn canvas_to_draw(&self, id: &str) -> Option<&dyn Canvas> {
      match id {
         "envelope" => Some(&self.envelope),
         "keys" => Some(&self.keys),
         "banks" => Some(&self.banks),
         _ => None,
      }
   }

   fn canvas_used(&mut self, _id: &str) {
      if self.keys.take_picked() {
         self.keys_chosen();
         self.desk.touch();
      }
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
