//! MIDI files taken in: what one becomes with the options chosen, how it sounds, and the song made of it.

use std::path::Path;
use std::rc::Rc;

use super::desk::{Desk, Panel, choice_of, page, picture, reading, row};
use super::piano_roll::PianoRoll;
use super::render_bar::{BarDeed, RenderBar};
use crate::audio::previews::OwnSong;
use crate::audio::song_view::SongView;
use crate::audio::songs::{MidiImport, SongForm, convert_midi, midi_options, midi_report};
use crate::audio::{AudioManifest, Kind};
use crate::compilers::audio::Assembled;
use crate::compilers::audio::checks::{MAX_PRIORITY, MAX_REVERB};
use crate::compilers::audio::commands::BYTE_MAX;
use crate::compilers::audio::midi::Song;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::Json;
use crate::studio::canvas::Canvas;
use crate::studio::form::{Element, Input, Kind as Form};
use crate::studio::page::{Answer, Ask, AskKind, SoundChange};

/// The choice that adds no sound for the song.
const NO_SOUND: &str = "(no song table entry)";

/// The reverb that leaves the mixer's as it is.
const NO_REVERB: i64 = -1;

/// The clocks of a beat to choose from: as usual, and twice as many.
const CLOCKS: [&str; 2] = ["24", "48"];

/// The volume that is not changed by anything.
const USUAL_VOLUME: i64 = 127;

const BROWSE: &str = "browse";

/// A converted file.
struct Converted {
   song: Song,
   view: Rc<SongView>,
   report: Vec<String>,
   listing: Vec<String>,
}

/// The tab.
pub struct MidiTab {
   desk: Desk,
   path: String,
   name: String,
   instruments: String,
   volume: i64,
   priority: i64,
   reverb: i64,
   clocks: String,
   is_exact: bool,
   is_compressed: bool,
   /// The line of options the build reads; the fields above write it, and it can be typed too.
   options: String,
   form: String,
   player: String,
   sound_name: String,
   replaces: bool,
   status: String,
   converted: Option<Converted>,
   /// Why the file could not be converted.
   problem: Option<String>,
   roll: PianoRoll,
   bar: RenderBar,
   views: String,
}

impl MidiTab {
   /// The tab for a manifest.
   pub fn new(audio: &Rc<AudioManifest>) -> Self {
      let mut tab = Self {
         desk: Desk::new(audio),
         path: String::new(),
         name: String::new(),
         instruments: String::new(),
         volume: USUAL_VOLUME,
         priority: 0,
         reverb: NO_REVERB,
         clocks: CLOCKS[0].to_string(),
         is_exact: false,
         is_compressed: true,
         options: String::new(),
         form: SongForm::default().name().to_string(),
         player: NO_SOUND.to_string(),
         sound_name: String::new(),
         replaces: false,
         status: "Choose a MIDI file and convert it".to_string(),
         converted: None,
         problem: None,
         roll: PianoRoll::default(),
         bar: RenderBar::new("bar", "Render"),
         views: "report_page".to_string(),
      };
      tab.refresh();
      tab.write_options();
      tab
   }

   /// Writes the line of options from the fields.
   fn write_options(&mut self) {
      let mut words = vec![format!("-V{:03}", self.volume)];

      if let Some((_, set)) = self.instruments.split_once(':') {
         words.push(format!("-G{set}"));
      }

      words.push(format!("-P{}", self.priority));

      if self.reverb != NO_REVERB {
         words.push(format!("-R{}", self.reverb));
      }

      let switches = [
         (self.clocks == CLOCKS[1], "-X"),
         (self.is_exact, "-E"),
         (!self.is_compressed, "-N"),
      ];
      words.extend(
         switches
            .iter()
            .filter(|(is_on, _)| *is_on)
            .map(|(_, word)| word.to_string()),
      );
      self.options = words.join(" ");
   }

   fn convert_file(&self) -> Outcome<Converted> {
      let path = Path::new(&self.path);
      let data = std::fs::read(path).map_err(|problem| StudioError::new(system_message(&problem, path)))?;
      let options = midi_options(&self.options, &Json::object([]))?;
      let stem = path.file_stem().unwrap_or_default().to_string_lossy();
      let name = if self.name.is_empty() { &*stem } else { &self.name };
      let song = convert_midi(&data, &options, name)?;
      let mut report = midi_report(&song)?;
      report.extend([String::new(), format!("options: {}", options.line())]);
      let code = Assembled {
         data: song.data.clone(),
         tracks: song.tracks.iter().map(|start| i64::from(*start)).collect(),
      };
      Ok(Converted {
         listing: song.listing()?.lines().map(str::to_string).collect(),
         view: Rc::new(SongView::of(code)),
         report,
         song,
      })
   }

   /// Converts the file and shows what it becomes. Tells whether it could be.
   fn convert(&mut self) -> bool {
      if self.path.is_empty() {
         self.status = "Choose a MIDI file first".to_string();
         return false;
      }

      let converted = self.convert_file();
      self.problem = converted.as_ref().err().map(ToString::to_string);
      self.converted = converted.ok();
      self.status = match (&self.converted, &self.problem) {
         (Some(converted), _) => converted.report.first().cloned().unwrap_or_default(),
         (None, problem) => problem.clone().unwrap_or_default(),
      };
      self.roll.show(
         self
            .converted
            .as_ref()
            .map(|converted| Rc::clone(&converted.view)),
      );
      self.converted.is_some()
   }

   fn chosen_player(&self) -> Option<String> {
      Some(self.player.clone()).filter(|player| player != NO_SOUND && !player.is_empty())
   }

   fn render(&mut self) {
      if self.converted.is_none() && !self.convert() {
         return;
      }

      let Some(song) = self.converted.as_ref().map(|converted| &converted.song) else {
         return;
      };

      if !self.desk.audio.has(Kind::Instruments, &song.instruments) {
         let set = &song.instruments;
         self
            .bar
            .say(format!("{set} is not in the manifest: choose its instrument set"));
         return;
      }

      let name = format!("song:{}", song.name);
      let own = OwnSong {
         code: Assembled {
            data: song.data.clone(),
            tracks: song.tracks.iter().map(|start| i64::from(*start)).collect(),
         },
         instruments: song.instruments.clone(),
         priority: song.priority,
      };
      let player = self.chosen_player();
      let options = self.bar.options();
      let job = self
         .desk
         .audio
         .code_job(&name, own, player.as_deref(), &options, &|_, _| {});
      self.bar.start(job, &name, false);
   }

   fn import(&mut self) {
      if self.path.is_empty() || self.name.is_empty() {
         self.status = "Choose a MIDI file and a name first".to_string();
         return;
      }

      let path = Path::new(&self.path).to_path_buf();
      let player = self.chosen_player();
      let title = format!(
         "Import {}",
         path.file_name().unwrap_or_default().to_string_lossy()
      );
      let import = SongForm::of(&self.form).map(|form| MidiImport {
         name: self.name.clone(),
         options: self.options.clone(),
         fields: None,
         form,
         player: player.clone(),
         sound_name: Some(self.sound_name.clone()).filter(|name| !name.is_empty()),
         replaces: self.replaces,
      });
      let added = self.desk.edit(&title, |audio| audio.import_midi(&path, &import?));

      if let Some((_, number)) = added {
         let sound = number.zip(player);
         let sound = sound.map(|(number, player)| format!(" as sound {number} on {player}"));
         self.status = format!(
            "Added {} ({} form){}",
            Kind::Song.key(&self.name),
            self.form,
            sound.unwrap_or_default()
         );
      }
   }

   fn fields(&self) -> Vec<Element> {
      let sets = self.desk.audio.keys(Kind::Instruments);
      let players = self.desk.audio.players();
      let players = players.into_iter().map(|player| player.name);
      let options_tip = "One conversion config line: -V volume, -G instrument set, -P priority, -R reverb, -X 48 \
                         clocks per beat, -E exact gate times, -N no compression";
      let form_tip =
         "midi: the MIDI file and its options (the build converts it); compiled: the converted bytes";
      vec![
         row(
            "file",
            vec![
               Element::line("path", "MIDI", &self.path)
                  .with_hint("a MIDI file (format 0 or 1)")
                  .growing(),
               Element::button(BROWSE, "Browse...", ""),
            ],
         ),
         row(
            "song",
            vec![
               Element::line("name", "Name", &self.name).with_hint("song name"),
               choice_of("instruments", "Instruments", &self.instruments, sets),
               Element::number("volume", "Volume", self.volume, 0, BYTE_MAX),
            ],
         ),
         row(
            "numbers",
            vec![
               Element::number("priority", "Priority", self.priority, 0, MAX_PRIORITY),
               Element::number("reverb", "Reverb", self.reverb, NO_REVERB, MAX_REVERB).lowest_as("none"),
               choice_of("clocks", "Clocks per beat", &self.clocks, CLOCKS),
            ],
         ),
         row(
            "switches",
            vec![
               Element::check("exact", "Exact gate (-E)", self.is_exact),
               Element::check(
                  "compress",
                  "Compress (patterns, running status)",
                  self.is_compressed,
               ),
            ],
         ),
         Element::line("options", "Options", &self.options).with_tip(options_tip),
         row(
            "target",
            vec![
               choice_of("form", "Form", &self.form, SongForm::NAMES).with_tip(form_tip),
               choice_of(
                  "player",
                  "Add to",
                  &self.player,
                  std::iter::once(NO_SOUND.to_string()).chain(players),
               ),
               Element::line("sound_name", "Sound name", &self.sound_name).with_hint("optional sound:NAME"),
               Element::check("replace", "Replace a song of that name", self.replaces),
            ],
         ),
         row(
            "actions",
            vec![
               Element::button("convert", "Convert", "Convert and report (nothing changes)"),
               Element::button("import", "Import", "Add the song to the manifest"),
            ],
         ),
         Element::text("status", &self.status),
         self.bar.form(Vec::new()),
      ]
   }

   fn shown_views(&self) -> Element {
      let none = Vec::new();
      let problem = self.problem.iter().cloned().collect();
      let (report, listing) = match &self.converted {
         Some(converted) => (&converted.report, &converted.listing),
         None => (&problem, &none),
      };
      let pages = vec![
         page("report_page", "Report", vec![reading("report", report)]),
         page("listing_page", "Commands", vec![reading("listing", listing)]),
         page(
            "timeline",
            "Timeline",
            vec![self.roll.zoom().form("roll_zoom"), picture("roll")],
         ),
      ];
      Element::group(Form::Tabs, "views", pages)
         .with_value(&self.views)
         .growing()
   }

   /// Takes a new value of a field that the line of options has too. Tells whether it is one.
   fn option_input(&mut self, id: &str, input: &Input) -> bool {
      let text = input.text().unwrap_or_default();
      let number =
         |old: i64, first: i64, last: i64| input.number().map_or(old, |number| number.clamp(first, last));

      match id {
         "instruments" => self.instruments = text.to_string(),
         "volume" => self.volume = number(self.volume, 0, BYTE_MAX),
         "priority" => self.priority = number(self.priority, 0, MAX_PRIORITY),
         "reverb" => self.reverb = number(self.reverb, NO_REVERB, MAX_REVERB),
         "clocks" => self.clocks = text.to_string(),
         "exact" => self.is_exact = input.flag(),
         "compress" => self.is_compressed = input.flag(),
         _ => return false,
      }

      self.write_options();
      true
   }
}

impl Panel for MidiTab {
   fn id(&self) -> &'static str {
      "audio_midi"
   }

   fn title(&self) -> &'static str {
      "MIDI import"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      let mut elements = self.fields();
      elements.push(self.shown_views());
      Element::group(Form::Column, "midi", elements).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match self.bar.input(&mut self.desk, id, &input) {
         BarDeed::NotMine => {}
         BarDeed::Done => return,
         BarDeed::Render => return self.render(),
      }

      if self.option_input(id, &input) {
         return;
      }

      let text = input.text().unwrap_or_default().trim().to_string();

      match id {
         "path" => self.path = text,
         "name" => self.name = text,
         "options" => self.options = text,
         "form" => self.form = text,
         "player" => self.player = text,
         "sound_name" => self.sound_name = text,
         "replace" => self.replaces = input.flag(),
         "views" => self.views = text,
         "roll_zoom" => {
            if self.roll.zoom_mut().set(&input) {
               self.roll.redraw();
            }
         }
         "convert" => {
            self.convert();
         }
         "import" => self.import(),
         BROWSE => {
            let patterns = ["*.mid", "*.midi"];
            self.desk.ask(Ask::path(
               BROWSE,
               AskKind::OpenFile,
               "Import a MIDI file",
               &patterns,
            ));
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if id != BROWSE {
         self.bar.answer(id, answer);
      } else if let Some(path) = answer.name("path") {
         self.path = path.to_string();

         if self.name.is_empty() {
            let stem = Path::new(path).file_stem().unwrap_or_default();
            self.name = stem.to_string_lossy().into_owned();
         }
      }
   }

   fn refresh(&mut self) {
      let sets = self.desk.audio.keys(Kind::Instruments);

      // The options follow when the chosen set is gone, and keep what was typed otherwise.
      if !sets.contains(&self.instruments) {
         self.instruments = sets.first().cloned().unwrap_or_default();
         self.write_options();
      }

      let players = self.desk.audio.players();

      if !players.iter().any(|player| player.name == self.player) {
         self.player = NO_SOUND.to_string();
      }
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      (id == "roll").then_some(&mut self.roll as &mut dyn Canvas)
   }

   fn canvas_to_draw(&self, id: &str) -> Option<&dyn Canvas> {
      (id == "roll").then_some(&self.roll as &dyn Canvas)
   }

   fn is_moving(&self) -> bool {
      self.bar.is_moving()
   }

   fn tick(&mut self, now: u64) {
      let news = self.bar.tick(now);

      if news.is_finished {
         self.desk.touch();
      }

      if let Some(place) = news.place {
         let view = self.converted.as_ref().map(|converted| &converted.view);
         let tick = place
            .zip(view)
            .and_then(|(seconds, view)| self.bar.tick_at(view, seconds));
         self.roll.play_at(tick);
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
