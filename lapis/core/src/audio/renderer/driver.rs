//! The engine's sound driver: its players, tracks and channels, and what one frame of it does.
//!
//! It computes with the engine's whole numbers, their widths and their wrapping, so the samples are the same.

use super::chip::Chip;
use super::fine_mixer::FineMixer;
use super::state::{
   CHANNEL_SLOTS, CLIP_PLAYERS, CLIP_TRACKS, Channel, MAX_PLAYER_TRACKS, MAX_PLAYERS, MAX_TRACKS, NO_SOUND,
   PLAYER_SLOTS, Player, Playing, SAMPLE_CHANNELS, SHARED_BYTES, TONE_CHANNELS, Track,
};
use super::table::{SQUARE_SWEEP, Table, Voice};

/// Samples a frame has at each rate.
pub const FRAME_SAMPLES: [usize; 12] = [96, 132, 176, 224, 264, 304, 352, 448, 528, 608, 672, 704];

/// Samples of one side of the ring the mixer writes.
pub const RING_SAMPLES: usize = 1584;

/// Frames a second, times 10,000.
const FRAME_RATE: u32 = 597_275;
/// What [`FRAME_RATE`] is a multiple of.
const FRAME_RATE_SCALE: u32 = 10_000;
/// The processor's clock in hertz.
const CLOCK: u32 = 1 << 24;

/// Bits of the first tone channel's two sides; the others' are moved by one each.
const FIRST_SIDE_BITS: u8 = 0x11;

/// Bytes of a song made for a clip.
pub const CLIP_SONG_BYTES: usize = 32;

/// Samples a second of a rate.
pub fn rate_of(frame_samples: usize) -> u32 {
   (FRAME_RATE * frame_samples as u32 + FRAME_RATE_SCALE / 2) / FRAME_RATE_SCALE
}

/// The song made for a clip.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClipSong {
   /// Its commands.
   pub data: [u8; CLIP_SONG_BYTES],
   /// Which clip's voice it plays.
   pub clip: usize,
}

/// The driver.
pub struct Driver<'t> {
   /// What it plays.
   pub(super) table: &'t Table,
   /// The players: the game's, then the ones for clips.
   pub players: [Player; PLAYER_SLOTS],
   /// The tracks of all players.
   pub tracks: [Track; MAX_TRACKS],
   /// The channels for samples, then the ones for tones.
   pub channels: [Channel; CHANNEL_SLOTS],
   /// The bytes the songs share.
   pub shared: [u8; SHARED_BYTES],
   /// The songs of the clip players.
   pub(super) clip_songs: [ClipSong; CLIP_PLAYERS],
   /// The right side of the mixed samples.
   pub(super) right: [i8; RING_SAMPLES],
   /// The left side.
   pub(super) left: [i8; RING_SAMPLES],
   /// The sound chip.
   pub chip: Chip,
   /// The mixer of the finer sound, when it is wanted.
   pub(super) fine: Option<Box<FineMixer>>,
   /// Steps of a sample's position for each hertz.
   pub(super) step_per_hertz: u32,
   /// Samples of a frame.
   pub frame_samples: usize,
   /// Frames until the ring is read from its start again.
   pub frames_left: u8,
   /// Frames the ring holds.
   pub ring_frames: u8,
   /// The reverb.
   pub reverb: u8,
   /// Channels for samples in use.
   pub channel_count: usize,
   /// The master volume.
   pub master_volume: u8,
   /// Whether it plays in mono.
   pub is_mono: bool,
   /// Counts down to the frame tones step twice in.
   pub tone_clock: u8,
   /// The part of the ring written last.
   pub segment: usize,
   /// Players of the game.
   pub player_count: usize,
   /// Tracks in use.
   pub track_count: usize,
}

impl<'t> Driver<'t> {
   /// A driver that plays nothing yet. The fine sound has four times the samples.
   pub fn new(table: &'t Table, is_fine: bool) -> Self {
      let frame_samples = FRAME_SAMPLES[table.rate];
      let mut driver = Self {
         table,
         players: [Player::IDLE; PLAYER_SLOTS],
         tracks: [Track::IDLE; MAX_TRACKS],
         channels: [Channel::IDLE; CHANNEL_SLOTS],
         shared: [0; SHARED_BYTES],
         clip_songs: [ClipSong::default(); CLIP_PLAYERS],
         right: [0; RING_SAMPLES],
         left: [0; RING_SAMPLES],
         chip: Chip::new(frame_samples),
         fine: is_fine.then(|| Box::new(FineMixer::new(frame_samples))),
         step_per_hertz: (CLOCK / rate_of(frame_samples) + 1) >> 1,
         frame_samples,
         frames_left: 0,
         ring_frames: (RING_SAMPLES / frame_samples) as u8,
         reverb: 0,
         channel_count: table.channels.min(SAMPLE_CHANNELS),
         master_volume: table.master_volume,
         is_mono: table.is_mono,
         tone_clock: 0,
         segment: 0,
         player_count: table.players.len().min(MAX_PLAYERS),
         track_count: 0,
      };

      for (number, channel) in driver.channels[SAMPLE_CHANNELS..].iter_mut().enumerate() {
         channel.kind = SQUARE_SWEEP + number as u8;
         channel.side_bits = FIRST_SIDE_BITS << number;
      }

      let clip_tracks = CLIP_PLAYERS * CLIP_TRACKS;

      for (slot, setup) in table.players.iter().take(MAX_PLAYERS).enumerate() {
         let free = MAX_TRACKS - clip_tracks - driver.track_count;
         let count = usize::from(setup.tracks).min(MAX_PLAYER_TRACKS).min(free);
         driver.open_player(slot, count, setup.has_start_check);
      }

      for slot in 0..CLIP_PLAYERS {
         driver.open_player(MAX_PLAYERS + slot, CLIP_TRACKS, false);
      }

      driver.chip.set_output(!driver.is_mono);
      driver
   }

   fn open_player(&mut self, slot: usize, track_count: usize, has_start_check: bool) {
      self.players[slot] = Player {
         status: Player::PAUSED,
         sound: NO_SOUND,
         track_count: track_count as u8,
         first_track: self.track_count as u8,
         has_start_check,
         ..Player::IDLE
      };
      self.track_count += track_count;
   }

   /// Switches to mono.
   pub fn play_in_mono(&mut self) {
      self.is_mono = true;
      self.chip.set_output(false);
   }

   /// Counts the frames until the ring is read from its start again; before each frame but the first.
   pub fn count_frame(&mut self) {
      if self.frames_left > 1 {
         self.frames_left -= 1;
      } else {
         self.frames_left = self.ring_frames;
         self.chip.read_from_start();
      }
   }

   /// Runs the players, the tones and the mixer for a frame.
   pub fn run_frame(&mut self) {
      let slots = (0..self.player_count).chain(MAX_PLAYERS..PLAYER_SLOTS);

      for slot in slots {
         self.run_player(slot);
      }

      self.step_tones();
      self.mix();
   }

   /// The game's players, then the ones for clips.
   pub fn active_players(&self) -> impl Iterator<Item = &Player> {
      let clips = &self.players[MAX_PLAYERS..];
      self.players[..self.player_count].iter().chain(clips)
   }

   /// Whether a sound channel is in use by the table: the ones for samples behind its count never play.
   pub fn active_channels(&self) -> impl Iterator<Item = (usize, &Channel)> {
      let count = self.channel_count;
      let channels = self.channels.iter().enumerate();
      channels.filter(move |(index, _)| *index < count || *index >= SAMPLE_CHANNELS)
   }

   /// The tone channel of a number from 0 on.
   pub(super) fn tone_slot(number: usize) -> usize {
      debug_assert!(number < TONE_CHANNELS);
      SAMPLE_CHANNELS + number
   }

   /// A byte of a player's commands; behind them there is a 0.
   pub(super) fn command_byte(&self, slot: usize, at: u16) -> u8 {
      let at = usize::from(at);
      let data: &[u8] = match self.players[slot].song {
         Playing::Song(song) => &self.table.songs[song].data,
         Playing::Clip => &self.clip_songs[slot - MAX_PLAYERS].data,
         Playing::Nothing | Playing::Empty => &[],
      };
      data.get(at).copied().unwrap_or_default()
   }

   /// A voice of a player's instrument set.
   pub(super) fn voice_of(&self, slot: usize, program: u8) -> Voice {
      let program = usize::from(program);

      match self.players[slot].song {
         Playing::Song(song) => {
            let (bank, first) = self.table.songs[song].window;
            self.bank_voice(bank, first + program)
         }
         Playing::Clip => {
            let clip = self.clip_songs[slot - MAX_PLAYERS].clip;
            self
               .table
               .clips
               .get(clip + program)
               .copied()
               .unwrap_or(Voice::SILENT)
         }
         Playing::Nothing | Playing::Empty => Voice::SILENT,
      }
   }

   pub(super) fn bank_voice(&self, bank: usize, voice: usize) -> Voice {
      let voices = self.table.banks.get(bank);
      voices
         .and_then(|voices| voices.get(voice))
         .copied()
         .unwrap_or(Voice::SILENT)
   }
}
