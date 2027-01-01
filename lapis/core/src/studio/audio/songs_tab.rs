//! The songs: their tracks with mute and solo, their notes, commands and tempo, and how they sound.

use std::rc::Rc;

use super::channel_lanes::ChannelLanes;
use super::desk::{
   Desk, LIST_WIDTH, Panel, choice_of, column, key_list, page, picture, reading, row, still_there,
};
use super::piano_roll::PianoRoll;
use super::render_bar::{BarDeed, RenderBar};
use super::song_info::{
   MUTE_COLUMN, SOLO_COLUMN, channel_table, frame_line, summary, tempo_table, track_table,
};
use super::wave_view::{PEAK_16, WaveView};
use crate::audio::manifest::name_of;
use crate::audio::song_view::{FIRST_RENDER_FRAME, SongView, silent_tracks};
use crate::audio::state_timeline::StateTimeline;
use crate::audio::{AudioManifest, Kind};
use crate::compilers::audio::checks::{MAX_PRIORITY, MAX_REVERB, whole_of};
use crate::compilers::audio::decoder::disassemble;
use crate::error::system_message;
use crate::json::Json;
use crate::studio::canvas::Canvas;
use crate::studio::form::{Element, Input, Kind as Form};
use crate::studio::page::{Answer, Ask, AskKind, SoundChange};

/// The commands of every track, as the text form has them.
const ALL_TRACKS: &str = "All tracks (text form)";

/// The reverb that leaves the mixer's as it is.
const LEAVE_REVERB: i64 = -1;

/// The suffix of the text form.
const TEXT_SUFFIX: &str = ".cseq";

const EXPORT: &str = "export";

/// The tab.
pub struct SongsTab {
   desk: Desk,
   filter: String,
   keys: Vec<String>,
   chosen: String,
   song: Option<Rc<SongView>>,
   /// Why the song cannot be shown.
   problem: Option<String>,
   /// The song and the revision of the manifest that [`Self::song`] is of.
   made_for: Option<(String, u64)>,
   muted: Vec<usize>,
   solo: Vec<usize>,
   /// The player the song is heard on.
   player: String,
   bar: RenderBar,
   views: String,
   roll: PianoRoll,
   /// The track whose commands are shown; nothing for the text form of all.
   command_track: Option<usize>,
   commands: Vec<String>,
   lanes: ChannelLanes,
   timeline: Option<Rc<StateTimeline>>,
   frame: Option<usize>,
   wave: WaveView,
}

impl SongsTab {
   /// The tab for a manifest.
   pub fn new(audio: &Rc<AudioManifest>) -> Self {
      Self {
         desk: Desk::new(audio),
         filter: String::new(),
         keys: Vec::new(),
         chosen: String::new(),
         song: None,
         problem: None,
         made_for: None,
         muted: Vec::new(),
         solo: Vec::new(),
         player: String::new(),
         bar: RenderBar::new("bar", "Render"),
         views: "timeline".to_string(),
         roll: PianoRoll::default(),
         command_track: None,
         commands: Vec::new(),
         lanes: ChannelLanes::default(),
         timeline: None,
         frame: None,
         wave: WaveView::new("Render to see the output"),
      }
   }

   fn silent(&self) -> Vec<usize> {
      let count = self.song.as_ref().map_or(0, |song| song.tracks.len());
      silent_tracks(count, &self.solo, &self.muted)
   }

   fn entry(&self) -> Json {
      self.desk.audio.entry(&self.chosen).unwrap_or_default()
   }

   /// Follows the chosen song and its changes.
   fn read_song(&mut self) {
      let made_for = Some((self.chosen.clone(), self.desk.audio.document.revision()));

      if made_for == self.made_for {
         return;
      }

      if self
         .made_for
         .as_ref()
         .is_none_or(|(song, _)| *song != self.chosen)
      {
         self.muted.clear();
         self.solo.clear();
         self.command_track = None;
         self.timeline = None;
         self.frame = None;
         self.lanes.show(None, 0);
         self.player = self.desk.audio.song_player(&self.chosen).unwrap_or_default();
      }

      self.made_for = made_for;
      let code = (!self.chosen.is_empty()).then(|| self.desk.audio.song_code(&self.chosen));
      let read = code.transpose();
      self.problem = read.as_ref().err().map(ToString::to_string);
      self.song = read.ok().flatten().map(|code| Rc::new(SongView::of(code)));
      self.roll.show(self.song.clone());
      self.roll.silence(self.silent());
      self.read_commands();
   }

   fn read_commands(&mut self) {
      self.commands = match (&self.song, self.command_track) {
         (None, _) => Vec::new(),
         (Some(song), Some(track)) if track < song.tracks.len() => song.listing(track),
         (Some(song), _) => {
            let text = disassemble(&song.code.data, &song.code.tracks);
            text.lines().map(str::to_string).collect()
         }
      };
   }

   fn set_field(&mut self, field: &str, value: Option<Json>) {
      let (song, entry) = (self.chosen.clone(), self.entry());
      let is_same = match &value {
         None => entry.get(field).is_none_or(Json::is_null),
         value => entry.get(field) == value.as_ref(),
      };

      if !is_same {
         self.desk.edit(&format!("{field} of {song}"), |audio| {
            audio.set_song_field(&song, field, value)
         });
      }
   }

   fn render(&mut self) {
      if self.chosen.is_empty() {
         return;
      }

      let job = self.desk.audio.song_job(
         &self.chosen,
         Some(&self.player),
         self.silent(),
         &self.bar.options(),
         &|_, _| {},
      );
      self.bar.start(job, &self.chosen, true);
   }

   /// Shows a render that ended.
   fn show_render(&mut self) {
      let Some(result) = self.bar.result() else {
         return;
      };
      let levels = result.peaks.iter().flat_map(|(low, high)| [*low, *high]);
      self.wave.show(levels.map(i32::from).collect(), PEAK_16, None);
      self.timeline.clone_from(&result.timeline);
      self.frame = None;
      let players = self.desk.audio.players();
      let player = players.iter().position(|player| player.name == self.player);
      self.lanes.show(self.timeline.clone(), player.unwrap_or_default());
   }

   /// Shows a frame's channels.
   fn show_frame(&mut self, frame: usize) {
      let count = self.timeline.as_ref().map_or(0, |timeline| timeline.frames.len());

      if frame < count {
         self.frame = Some(frame);
         self.lanes.mark(Some(frame));
      }
   }

   fn export(&mut self, answer: &Answer) {
      let (Some(path), Some(song)) = (answer.name("path"), &self.song) else {
         return;
      };
      let text = disassemble(&song.code.data, &song.code.tracks);

      match std::fs::write(path, text) {
         Ok(()) => self.desk.say(format!("Wrote {path}")),
         Err(problem) => {
            let text = system_message(&problem, std::path::Path::new(path));
            self.desk.warn("Export text form", &text);
         }
      }
   }

   fn box_changed(&mut self, track: &str, column: usize, is_on: bool) {
      let Ok(track) = track.parse::<usize>() else {
         return;
      };
      let tracks = match column {
         MUTE_COLUMN => &mut self.muted,
         SOLO_COLUMN => &mut self.solo,
         _ => return,
      };
      tracks.retain(|known| *known != track);

      if is_on {
         tracks.push(track);
      }

      self.roll.silence(self.silent());

      if self.bar.result().is_some() {
         self.desk.say("Render again to hear the change");
      }
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn header(&self) -> Element {
      let entry = self.entry();
      let number = |field: &str| whole_of(entry.get(field));
      let is_open = !self.chosen.is_empty();
      let sets = self.desk.audio.keys(Kind::Instruments);
      let players = self.desk.audio.players();
      let players = players.into_iter().map(|player| player.name);
      let set = entry.text("instruments").unwrap_or_default();
      let reverb = number("reverb").unwrap_or(LEAVE_REVERB);
      row(
         "header",
         vec![
            choice_of("instruments", "Instruments", set, sets).when(is_open),
            Element::number(
               "priority",
               "Priority",
               number("priority").unwrap_or_default(),
               0,
               MAX_PRIORITY,
            )
            .when(is_open),
            Element::number("reverb", "Reverb", reverb, LEAVE_REVERB, MAX_REVERB)
               .lowest_as("leave as it is")
               .when(is_open),
            choice_of("player", "Play on", &self.player, players)
               .with_tip("The player the preview plays the song on (its track count and order)"),
         ],
      )
   }

   fn facts(&self) -> Element {
      match (&self.problem, &self.song) {
         (Some(problem), _) => Element::problem("facts", problem),
         (None, Some(song)) => Element::text("facts", summary(song, &self.entry())),
         (None, None) => Element::text("facts", "No song"),
      }
   }

   fn command_choice(&self) -> Element {
      let count = self.song.as_ref().map_or(0, |song| song.tracks.len());
      let tracks =
         (0..count).map(|track| (track.to_string(), format!("Track {track} (commands with ticks)")));
      let all = (String::new(), ALL_TRACKS.to_string());
      let chosen = self.command_track.map(|track| track.to_string());
      Element::choice(
         "command_track",
         "",
         chosen.unwrap_or_default(),
         std::iter::once(all).chain(tracks),
      )
   }

   fn state(&self) -> Vec<Element> {
      let shown = self.timeline.as_deref().zip(self.frame);
      let line = shown.map_or("Click a frame".to_string(), |(timeline, at)| {
         frame_line(timeline, at)
      });
      vec![
         self.lanes.zoom().form("lanes_zoom"),
         picture("lanes"),
         Element::text("frame", line),
         channel_table("channels", shown, &self.desk.audio),
      ]
   }

   fn shown_views(&self) -> Element {
      let song = self.song.as_deref();
      let pages = vec![
         page(
            "timeline",
            "Timeline",
            vec![self.roll.zoom().form("roll_zoom"), picture("roll")],
         ),
         page(
            "commands_page",
            "Commands",
            vec![self.command_choice(), reading("commands", &self.commands)],
         ),
         page("tempo_page", "Tempo", vec![tempo_table("tempo", song)]),
         page("state", "Player state", self.state()),
         page("output", "Output", vec![picture("wave")]),
      ];
      Element::group(Form::Tabs, "views", pages)
         .with_value(&self.views)
         .growing()
   }
}

impl Panel for SongsTab {
   fn id(&self) -> &'static str {
      "audio_songs"
   }

   fn title(&self) -> &'static str {
      "Songs"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      let mut filter = Element::new(Form::Search, "filter", "Filter songs");
      filter.value.clone_from(&self.filter);
      let list = column(
         "list",
         vec![
            filter,
            key_list("songs", &self.chosen, &self.keys),
            Element::button(EXPORT, "Export text form...", "Write the song's .cseq text form")
               .when(self.song.is_some()),
         ],
      )
      .wide(LIST_WIDTH);
      let song = column(
         "song",
         vec![
            self.header(),
            self.facts(),
            track_table("tracks", self.song.as_deref(), &self.muted, &self.solo),
            self.bar.form(Vec::new()),
            self.shown_views(),
         ],
      );
      Element::group(Form::Split, "split", vec![list, song]).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match self.bar.input(&mut self.desk, id, &input) {
         BarDeed::NotMine => {}
         BarDeed::Done => return,
         BarDeed::Render => return self.render(),
      }

      let text = input.text().unwrap_or_default().to_string();

      match id {
         "filter" => self.filter = text,
         "songs" => self.chosen = text,
         "instruments" => self.set_field("instruments", Some(text.into())),
         "priority" => self.set_field("priority", input.number().map(Json::from)),
         "reverb" => {
            let reverb = input.number().filter(|reverb| *reverb != LEAVE_REVERB);
            self.set_field("reverb", reverb.map(Json::from));
         }
         "player" => self.player = text,
         "views" => self.views = text,
         "command_track" => {
            self.command_track = text.parse().ok();
            self.read_commands();
         }
         "roll_zoom" => {
            if self.roll.zoom_mut().set(&input) {
               self.roll.redraw();
            }
         }
         "lanes_zoom" => {
            if self.lanes.zoom_mut().set(&input) {
               self.lanes.redraw();
            }
         }
         "tracks" => {
            if let Input::EditCell(track, column, value) = input {
               self.box_changed(&track, column, value == "true");
            }
         }
         EXPORT => {
            let name = format!("{}{TEXT_SUFFIX}", name_of(&self.chosen));
            self
               .desk
               .ask(Ask::path(EXPORT, AskKind::SaveFile, "Export text form", &["*.cseq"]).starting(name));
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if id == EXPORT {
         self.export(answer);
      } else {
         self.bar.answer(id, answer);
      }
   }

   fn refresh(&mut self) {
      let filter = self.filter.trim().to_lowercase();
      let mut keys = self.desk.audio.keys(Kind::Song);
      keys.retain(|key| key.to_lowercase().contains(&filter));
      self.chosen = still_there(&self.chosen, &keys);
      self.keys = keys;
      let players = self.desk.audio.players();

      if !players.iter().any(|player| player.name == self.player) {
         self.player = players
            .first()
            .map(|player| player.name.clone())
            .unwrap_or_default();
      }

      self.read_song();
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      match id {
         "roll" => Some(&mut self.roll),
         "lanes" => Some(&mut self.lanes),
         "wave" => Some(&mut self.wave),
         _ => None,
      }
   }

   fn canvas_to_draw(&self, id: &str) -> Option<&dyn Canvas> {
      match id {
         "roll" => Some(&self.roll),
         "lanes" => Some(&self.lanes),
         "wave" => Some(&self.wave),
         _ => None,
      }
   }

   fn canvas_used(&mut self, _id: &str) {
      if let Some(frame) = self.lanes.take_picked() {
         self.show_frame(frame);
         self.desk.touch();
      }

      let picked = self.roll.take_picked();

      if let (Some(tick), Some(song)) = (picked, &self.song) {
         let frame = song.frame_of(tick) + FIRST_RENDER_FRAME - 1;
         self.roll.play_at(Some(tick));

         if let Some(timeline) = &self.timeline {
            let last = timeline.frames.len().saturating_sub(1);
            let place = usize::try_from(frame - 1).unwrap_or_default();
            self.show_frame(place.min(last));
            self.desk.touch();
         }
      }
   }

   fn is_moving(&self) -> bool {
      self.bar.is_moving()
   }

   fn tick(&mut self, now: u64) {
      let news = self.bar.tick(now);

      if news.is_finished {
         self.show_render();
         self.desk.touch();
      }

      match news.place {
         None => {}
         Some(None) => {
            self.roll.play_at(None);
            self.wave.play_at(None);
         }
         Some(Some(seconds)) => {
            let tick = self
               .song
               .as_ref()
               .and_then(|song| self.bar.tick_at(song, seconds));
            self.roll.play_at(tick);
            let length = self.bar.result().map_or(0.0, |result| result.seconds);
            self.wave.play_at((length > 0.0).then(|| seconds / length));
            let frame = self.bar.frame_at(seconds);
            self
               .lanes
               .mark(frame.and_then(|frame| usize::try_from(frame - 1).ok()));
         }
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
