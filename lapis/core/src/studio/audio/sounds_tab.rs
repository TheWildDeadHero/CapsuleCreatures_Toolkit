//! The sound effects: the song table, the players, the mixer, two sounds at once, and clips.

use std::rc::Rc;

use super::clips_panel::ClipsPanel;
use super::desk::{Desk, Panel, choice_of, column, page, row};
use super::pair_panel::PairPanel;
use super::render_bar::{BarDeed, RenderBar};
use crate::audio::sounds::{Player, PlayerChanges, Sound, SoundChanges};
use crate::audio::{AudioManifest, Kind};
use crate::compilers::audio::checks::{CHANNELS, CLIP_TRACKS, MAX_ALL_TRACKS, MAX_MASTER_VOLUME, RATES};
use crate::json::Json;
use crate::studio::canvas::Canvas;
use crate::studio::form::{CellForm, Element, Input, Kind as Form, Row};
use crate::studio::page::{Answer, SoundChange};

/// The choice of no song.
const EMPTY_SONG: &str = "(none: the empty song)";

/// The mixer's outputs.
const OUTPUTS: [&str; 2] = ["stereo", "mono"];

/// What the mixer's ids begin with.
const MIXER: &str = "mixer.";

/// The columns of the players' table that can be changed.
const NAME_COLUMN: usize = 0;
const TRACKS_COLUMN: usize = 1;
const CHECK_COLUMN: usize = 2;

/// Width the song table starts with, in pixels.
const TABLE_WIDTH: i32 = 760;

/// The tab.
pub struct SoundsTab {
   desk: Desk,
   sounds: Vec<Sound>,
   players: Vec<Player>,
   chosen: usize,
   /// The sound and the revision the fields below are of.
   made_for: Option<(usize, u64)>,
   /// The chosen sound's song, player and name while they are changed.
   song: String,
   player: String,
   name: String,
   from_saved: bool,
   bar: RenderBar,
   new_player: String,
   pages: String,
   pair: PairPanel,
   clips: ClipsPanel,
}

impl SoundsTab {
   /// The tab for a manifest.
   pub fn new(audio: &Rc<AudioManifest>) -> Self {
      Self {
         desk: Desk::new(audio),
         sounds: Vec::new(),
         players: Vec::new(),
         chosen: 0,
         made_for: None,
         song: EMPTY_SONG.to_string(),
         player: String::new(),
         name: String::new(),
         from_saved: false,
         bar: RenderBar::new("bar", "Play sound"),
         new_player: String::new(),
         pages: "table_page".to_string(),
         pair: PairPanel::default(),
         clips: ClipsPanel::default(),
      }
   }

   /// The fields follow the chosen sound.
   fn read_sound(&mut self) {
      let made_for = Some((self.chosen, self.desk.audio.document.edits()));

      if made_for == self.made_for {
         return;
      }

      self.made_for = made_for;

      match self.sounds.get(self.chosen) {
         Some(sound) => {
            self.song = sound.song.clone().unwrap_or(EMPTY_SONG.to_string());
            self.player.clone_from(&sound.player);
            self.name = sound.name.clone().unwrap_or_default();
            self.pair.follow(self.chosen);
         }
         None if self.player.is_empty() => {
            self.player = self
               .players
               .first()
               .map_or(String::new(), |player| player.name.clone());
         }
         None => {}
      }
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn typed_song(&self) -> Option<String> {
      Some(self.song.clone()).filter(|song| song != EMPTY_SONG)
   }

   fn typed_name(&self) -> Option<String> {
      Some(self.name.trim().to_string()).filter(|name| !name.is_empty())
   }

   fn apply(&mut self) {
      if self.chosen >= self.sounds.len() {
         return;
      }

      let changes = SoundChanges {
         song: Some(self.typed_song()),
         player: Some(self.player.clone()),
         name: Some(self.typed_name()),
      };
      let number = self.chosen as i64;
      self.desk.edit(&format!("Sound {number}"), |audio| {
         audio.set_sound(number, changes)
      });
   }

   fn add(&mut self) {
      let (song, player, name) = (self.typed_song(), self.player.clone(), self.typed_name());
      let title = format!("Add sound {}", self.sounds.len());
      let added = self.desk.edit(&title, |audio| {
         audio.add_sound(song.as_deref(), &player, name.as_deref())
      });
      self.chosen = added.unwrap_or(self.chosen);
   }

   fn remove_last(&mut self) {
      if let Some(last) = self.sounds.len().checked_sub(1) {
         self.desk.edit(&format!("Remove sound {last}"), |audio| {
            audio.remove_sound(last as i64)
         });
      }
   }

   fn change_player(&mut self, player: &str, column: usize, text: &str) {
      let Ok(number) = player.parse::<i64>() else {
         return;
      };
      let text = text.trim();
      let mut changes = PlayerChanges::default();

      match column {
         NAME_COLUMN => changes.name = Some(text.to_string()),
         TRACKS_COLUMN => match text.parse() {
            Ok(tracks) => changes.tracks = Some(tracks),
            Err(_) => return,
         },
         CHECK_COLUMN => changes.has_start_check = Some(text == "true"),
         _ => return,
      }

      self.desk.edit(&format!("Player {number}"), |audio| {
         audio.set_player(number, changes)
      });
   }

   fn add_player(&mut self) {
      let name = self.new_player.trim().to_string();

      if name.is_empty() {
         self.desk.say("Type the new player's name first");
         return;
      }

      let added = self.desk.edit(&format!("Add player {name}"), |audio| {
         audio.add_player(&name, 1, false)
      });

      if added.is_some() {
         self.new_player.clear();
      }
   }

   fn set_mixer(&mut self, name: &str, input: &Input) {
      let value: Option<Json> = if name == "output" {
         input.text().map(Json::from)
      } else {
         input.number().map(Json::from)
      };
      let data = self.desk.audio.document.data();
      let old = data.get("mixer").and_then(|mixer| mixer.get(name)).cloned();
      drop(data);

      if let Some(value) = value.filter(|value| old.as_ref() != Some(value)) {
         self
            .desk
            .edit(&format!("Mixer {name}"), |audio| audio.set_mixer(name, value));
      }
   }

   fn render(&mut self) {
      if self.chosen >= self.sounds.len() {
         return;
      }

      let options = self.bar.options();
      let job = self
         .desk
         .audio
         .sound_job(self.chosen as i64, self.from_saved, &options, &|_, _| {});
      self.bar.start(job, &format!("sound {}", self.chosen), false);
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn table(&self) -> Element {
      let yes_no = |is_so: bool| if is_so { "yes" } else { "no" }.to_string();
      let rows = self.sounds.iter().map(|sound| {
         let cells = [
            sound.number.to_string(),
            sound.song.clone().unwrap_or("(none)".to_string()),
            sound.player.clone(),
            sound.name.clone().unwrap_or_default(),
            sound.priority.to_string(),
            yes_no(sound.has_start_check),
         ];
         Row::new(sound.number.to_string(), cells)
      });
      let titles = ["Sound", "Song", "Player", "Name", "Priority", "Start check"];
      let columns = titles.map(|title| (title, CellForm::Text));
      let songs = self.desk.audio.keys(Kind::Song);
      let songs = std::iter::once(EMPTY_SONG.to_string()).chain(songs);
      let players = self.players.iter().map(|player| player.name.as_str());
      let has_sounds = !self.sounds.is_empty();
      let saved_tip = "Play from the table as saved and as the game's build compiles it (every number), instead of \
                       the editor's current data";
      let saved = Element::check("from_saved", "Whole saved table", self.from_saved).with_tip(saved_tip);
      column(
         "table_side",
         vec![
            Element::heading(
               "table_title",
               "Song table (double-click a sound to play it on its player)",
            ),
            Element::table("sounds", self.chosen.to_string(), columns, rows.collect()).growing(),
            row(
               "sound_fields",
               vec![
                  choice_of("song", "Song", &self.song, songs),
                  choice_of("player", "Player", &self.player, players),
                  Element::line("name", "Name", &self.name).with_hint("optional sound:NAME"),
                  Element::button("apply", "Apply", "Write the entry").when(has_sounds),
                  Element::button("add", "Add sound", "Append an entry with this song and player"),
                  Element::button("remove_last", "Remove last", "").when(has_sounds),
               ],
            ),
            self.bar.form(vec![saved]),
         ],
      )
      .wide(TABLE_WIDTH)
   }

   fn player_side(&self) -> Element {
      let rows = self.players.iter().enumerate().map(|(at, player)| {
         let uses = self.sounds.iter().filter(|sound| sound.player_index == Some(at));
         let cells = [
            player.name.clone(),
            player.tracks.clone(),
            player.has_start_check.to_string(),
            uses.count().to_string(),
         ];
         Row::new(at.to_string(), cells)
      });
      let columns = [
         ("Player", CellForm::Edit),
         ("Tracks", CellForm::Edit),
         ("Start check", CellForm::Check),
         ("Sounds", CellForm::Text),
      ];
      let tracks = format!(
         "{} tracks of {MAX_ALL_TRACKS} with the clip players' {CLIP_TRACKS}; players run in this order",
         self.desk.audio.track_total()
      );
      let mixer = self.desk.audio.mixer();
      let setting = |name: &str| {
         let found = mixer.iter().find(|(own, _)| *own == name);
         found.map_or(String::new(), |(_, value)| value.clone())
      };
      let number = |name: &str| setting(name).parse().unwrap_or_default();
      let id = |name: &str| format!("{MIXER}{name}");
      column(
         "player_side",
         vec![
            Element::heading("players_title", "Players and mixer"),
            Element::table("players", "", columns, rows.collect()).growing(),
            row(
               "new_player_row",
               vec![
                  Element::line("new_player", "", &self.new_player).with_hint("new player"),
                  Element::button("add_player", "Add player", ""),
               ],
            ),
            Element::text("tracks", tracks),
            choice_of(
               &id("rate"),
               "Rate (Hz)",
               &setting("rate"),
               RATES.map(|rate| rate.to_string()),
            ),
            Element::number(
               id("channels"),
               "Sampled channels",
               number("channels"),
               CHANNELS.0,
               CHANNELS.1,
            ),
            Element::number(
               id("master_volume"),
               "Master volume",
               number("master_volume"),
               0,
               MAX_MASTER_VOLUME,
            ),
            choice_of(&id("output"), "Output at start", &setting("output"), OUTPUTS),
         ],
      )
   }
}

impl Panel for SoundsTab {
   fn id(&self) -> &'static str {
      "audio_sounds"
   }

   fn title(&self) -> &'static str {
      "Sound effects"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      let sides = Element::group(Form::Split, "table_split", vec![self.table(), self.player_side()]);
      let pages = vec![
         page("table_page", "Song table and players", vec![sides.growing()]),
         self.pair.form(),
         self.clips.form(),
      ];
      Element::group(Form::Tabs, "pages", pages)
         .with_value(&self.pages)
         .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match self.bar.input(&mut self.desk, id, &input) {
         BarDeed::NotMine => {}
         BarDeed::Done => return,
         BarDeed::Render => return self.render(),
      }

      if self.pair.input(&mut self.desk, id, &input) || self.clips.input(&mut self.desk, id, &input) {
         return;
      }

      let text = input.text().unwrap_or_default().to_string();

      match id {
         "pages" => self.pages = text,
         "sounds" => {
            let (row, is_played) = match &input {
               Input::ActivateRow(row) => (row.parse().ok(), true),
               _ => (text.parse().ok(), false),
            };
            self.chosen = row.unwrap_or(self.chosen);

            if is_played {
               self.render();
            }
         }
         "song" => self.song = text,
         "player" => self.player = text,
         "name" => self.name = text,
         "from_saved" => self.from_saved = input.flag(),
         "apply" => self.apply(),
         "add" => self.add(),
         "remove_last" => self.remove_last(),
         "players" => {
            if let Input::EditCell(player, column, text) = input {
               self.change_player(&player, column, &text);
            }
         }
         "new_player" => self.new_player = text,
         "add_player" => self.add_player(),
         _ => {
            if let Some(name) = id.strip_prefix(MIXER) {
               self.set_mixer(name, &input);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let _ = self.bar.answer(id, answer) || self.pair.answer(id, answer) || self.clips.answer(id, answer);
   }

   fn refresh(&mut self) {
      self.sounds = self.desk.audio.sounds();
      self.players = self.desk.audio.players();

      if self.chosen >= self.sounds.len() {
         self.chosen = 0;
      }

      self.pair.refresh(&self.sounds);
      self.clips.refresh(&self.desk.audio);
      self.read_sound();
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      (id == "chart").then(|| self.pair.chart_mut())
   }

   fn canvas_to_draw(&self, id: &str) -> Option<&dyn Canvas> {
      (id == "chart").then(|| self.pair.chart())
   }

   fn is_moving(&self) -> bool {
      self.bar.is_moving() || self.pair.is_moving() || self.clips.is_moving()
   }

   fn tick(&mut self, now: u64) {
      let news = [
         self.bar.tick(now),
         self.pair.tick(now, &self.desk),
         self.clips.tick(now),
      ];

      if news.iter().any(|news| news.is_finished) {
         self.desk.touch();
      }
   }

   fn hidden(&mut self) {
      self.bar.stop();
      self.pair.stop();
      self.clips.stop();
   }

   fn sound_failed(&mut self, problem: &str) {
      let files = [
         self.bar.sound_failed(problem),
         self.pair.sound_failed(problem),
         self.clips.sound_failed(problem),
      ];

      for file in files.into_iter().flatten() {
         self.desk.open_outside(file);
      }
   }

   fn take_sound(&mut self) -> Option<SoundChange> {
      let own = self.bar.take_sound();
      own.or_else(|| self.pair.take_sound())
         .or_else(|| self.clips.take_sound())
   }
}
