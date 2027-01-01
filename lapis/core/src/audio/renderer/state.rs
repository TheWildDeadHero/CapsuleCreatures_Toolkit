//! What the renderer keeps of its players, tracks and channels, as the engine does.

use super::table::{SQUARE_SWEEP, Source, Voice};

/// Players a game's table has at most.
pub const MAX_PLAYERS: usize = 8;
/// Players of clips, after the game's.
pub const CLIP_PLAYERS: usize = 2;
/// All players.
pub const PLAYER_SLOTS: usize = MAX_PLAYERS + CLIP_PLAYERS;
/// Tracks of a clip player.
pub const CLIP_TRACKS: usize = 2;
/// Tracks of one player at most.
pub const MAX_PLAYER_TRACKS: usize = 16;
/// Tracks of all players together at most.
pub const MAX_TRACKS: usize = 40;
/// Channels for samples at most.
pub const SAMPLE_CHANNELS: usize = 12;
/// Channels for tones: two squares, wave and noise.
pub const TONE_CHANNELS: usize = 4;
/// All channels: the ones for samples, then the ones for tones.
pub const CHANNEL_SLOTS: usize = SAMPLE_CHANNELS + TONE_CHANNELS;
/// Bytes the songs share.
pub const SHARED_BYTES: usize = 16;
/// Calls inside each other a track can have.
pub const CALL_LEVELS: usize = 3;

/// The sound of a player that never played.
pub const NO_SOUND: u16 = 0xFFFF;

/// What a track has to do and be: its flags.
pub mod track_flags {
   /// The volume is computed anew.
   pub const VOLUME: u8 = 0x01;
   /// The volume is computed anew and goes to the channels.
   pub const VOLUME_CHANGE: u8 = 0x03;
   /// The pitch is computed anew.
   pub const PITCH: u8 = 0x04;
   /// The pitch is computed anew and goes to the channels.
   pub const PITCH_CHANGE: u8 = 0x0C;
   /// Every change.
   pub const CHANGES: u8 = 0x0F;
   /// The track begins at the next tick.
   pub const START: u8 = 0x40;
   /// The track runs.
   pub const EXISTS: u8 = 0x80;
   /// What stays once the changes are done.
   pub const KEPT: u8 = 0xF0;
}

/// What a channel does: its status.
pub mod channel_status {
   /// The note begins at the next frame.
   pub const START: u8 = 0x80;
   /// The note was let go.
   pub const STOP: u8 = 0x40;
   /// A sample that is compressed or plays backwards was set up.
   pub const DECODER: u8 = 0x20;
   /// The sample loops.
   pub const LOOP: u8 = 0x10;
   /// The echo after the note.
   pub const ECHO: u8 = 0x04;
   /// The part of the envelope.
   pub const PHASE: u8 = 0x03;
   /// The parts of the envelope; after them comes the release, 0.
   pub const ATTACK: u8 = 3;
   /// See [`ATTACK`].
   pub const DECAY: u8 = 2;
   /// Any of these: the channel sounds.
   pub const SOUNDING: u8 = START | STOP | ECHO | PHASE;
}

/// What of a tone changed and has to be written.
pub mod tone_change {
   /// Volume and side.
   pub const VOLUME: u8 = 0x01;
   /// Frequency.
   pub const PITCH: u8 = 0x02;
}

/// The song a player plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playing {
   /// None yet.
   Nothing,
   /// The song without tracks.
   Empty,
   /// A song of the table.
   Song(usize),
   /// The song made for a clip.
   Clip,
}

/// A track.
#[derive(Clone, Copy, Debug)]
pub struct Track {
   /// Commands run since the song began.
   pub events: u32,
   /// Samples a note leaves out.
   pub start_offset: u32,
   /// The next command.
   pub offset: u16,
   /// How long a hold lasted.
   pub hold: u16,
   /// Where the calls return to.
   pub stack: [u16; CALL_LEVELS],
   /// See [`track_flags`].
   pub flags: u8,
   /// Ticks to wait.
   pub wait: u8,
   /// Calls the track is in.
   pub call_depth: u8,
   /// Times a part was repeated.
   pub repeat: u8,
   /// Ticks the next note sounds.
   pub gate: u8,
   /// The key.
   pub key: u8,
   /// The velocity.
   pub velocity: u8,
   /// The command arguments without one belong to.
   pub running: u8,
   /// Keys the pitch adds.
   pub key_added: i8,
   /// What the pitch adds to that, in 256ths of a key.
   pub fine_added: u8,
   /// Keys the song adds.
   pub transpose: i8,
   /// The fine tuning.
   pub tune: i8,
   /// The bend.
   pub bend: i8,
   /// Keys a whole bend is.
   pub bend_range: u8,
   /// Volume to the right.
   pub right: u8,
   /// Volume to the left.
   pub left: u8,
   /// The song's volume.
   pub volume: u8,
   /// How much of it counts; 64 is all of it.
   pub volume_scale: u8,
   /// The place between left and right.
   pub pan: i8,
   /// What the modulation adds now.
   pub modulation: i8,
   /// How deep the modulation is.
   pub depth: u8,
   /// What it changes: pitch, volume or place.
   pub modulated: u8,
   /// How fast it is.
   pub wave_speed: u8,
   /// Where in its wave it is.
   pub wave_phase: u8,
   /// Ticks before it begins.
   pub wave_delay: u8,
   /// Ticks left before it begins.
   pub wave_delay_left: u8,
   /// The priority of its notes.
   pub priority: u8,
   /// Volume of the echo.
   pub echo_volume: u8,
   /// Frames of the echo.
   pub echo_length: u8,
   /// The first of its channels.
   pub channel: Option<u8>,
   /// The program chosen last.
   pub program: u8,
   /// Its voice.
   pub voice: Voice,
}

impl Track {
   /// A track that does not run.
   pub const IDLE: Self = Self {
      events: 0,
      start_offset: 0,
      offset: 0,
      hold: 0,
      stack: [0; CALL_LEVELS],
      flags: 0,
      wait: 0,
      call_depth: 0,
      repeat: 0,
      gate: 0,
      key: 0,
      velocity: 0,
      running: 0,
      key_added: 0,
      fine_added: 0,
      transpose: 0,
      tune: 0,
      bend: 0,
      bend_range: 0,
      right: 0,
      left: 0,
      volume: 0,
      volume_scale: 0,
      pan: 0,
      modulation: 0,
      depth: 0,
      modulated: 0,
      wave_speed: 0,
      wave_phase: 0,
      wave_delay: 0,
      wave_delay_left: 0,
      priority: 0,
      echo_volume: 0,
      echo_length: 0,
      channel: None,
      program: 0,
      voice: Voice::SILENT,
   };

   /// Whether the track runs.
   pub fn exists(&self) -> bool {
      self.flags & track_flags::EXISTS != 0
   }

   /// Sets everything as at the start of a song, but where it is.
   pub fn restart(&mut self) {
      const BEND_RANGE: u8 = 2;
      const WHOLE_VOLUME: u8 = 64;
      const WAVE_SPEED: u8 = 22;

      *self = Self {
         offset: self.offset,
         stack: self.stack,
         flags: track_flags::EXISTS,
         bend_range: BEND_RANGE,
         volume_scale: WHOLE_VOLUME,
         wave_speed: WAVE_SPEED,
         voice: Voice {
            kind: SQUARE_SWEEP,
            ..Voice::SILENT
         },
         ..Self::IDLE
      };
   }
}

/// A channel.
#[derive(Clone, Copy, Debug)]
pub struct Channel {
   /// What it plays.
   pub source: Source,
   /// The wave the wave channel was given last.
   pub loaded_wave: Option<usize>,
   /// Samples a second, or for a tone what its register says.
   pub frequency: u32,
   /// The sample it is at.
   pub position: i32,
   /// Samples left; before the note begins, samples it leaves out.
   pub count: i32,
   /// The part of a sample it is behind its position.
   pub fraction: u32,
   /// See [`channel_status`].
   pub status: u8,
   /// The kind of its voice.
   pub kind: u8,
   /// Volume to the right.
   pub right: u8,
   /// Volume to the left.
   pub left: u8,
   /// Attack, decay, sustain and release.
   pub envelope: [u8; 4],
   /// The key it plays.
   pub key: u8,
   /// The envelope now.
   pub level: u8,
   /// Volume to the right with the envelope; for a tone where the envelope goes.
   pub level_right: u8,
   /// Volume to the left with the envelope; for a tone frames to its next step.
   pub level_left: u8,
   /// Volume of the echo.
   pub echo_volume: u8,
   /// Frames of the echo.
   pub echo_length: u8,
   /// Ticks to its end; 0 holds it.
   pub gate: u8,
   /// The note's key.
   pub note_key: u8,
   /// The velocity.
   pub velocity: u8,
   /// The priority.
   pub priority: u8,
   /// A drum's place between left and right.
   pub drum_pan: i8,
   /// Tone: where the envelope stays.
   pub sustain_goal: u8,
   /// Tone: what its last register holds.
   pub control: u8,
   /// Tone: the sides it goes to.
   pub sides: u8,
   /// Tone: the bits of its sides.
   pub side_bits: u8,
   /// Tone: see [`tone_change`].
   pub changed: u8,
   /// Tone: its length.
   pub length: u8,
   /// Tone: its slide.
   pub sweep: u8,
   /// Its track counted from 1; 0 for none.
   pub track: u8,
   /// The channel before it in its track's list.
   pub previous: Option<u8>,
   /// The channel after it.
   pub next: Option<u8>,
}

impl Channel {
   /// A channel that never played.
   pub const IDLE: Self = Self {
      source: Source::Value(0),
      loaded_wave: None,
      frequency: 0,
      position: 0,
      count: 0,
      fraction: 0,
      status: 0,
      kind: 0,
      right: 0,
      left: 0,
      envelope: [0; 4],
      key: 0,
      level: 0,
      level_right: 0,
      level_left: 0,
      echo_volume: 0,
      echo_length: 0,
      gate: 0,
      note_key: 0,
      velocity: 0,
      priority: 0,
      drum_pan: 0,
      sustain_goal: 0,
      control: 0,
      sides: 0,
      side_bits: 0,
      changed: 0,
      length: 0,
      sweep: 0,
      track: 0,
      previous: None,
      next: None,
   };

   /// Whether it sounds.
   pub fn is_on(&self) -> bool {
      self.status & channel_status::SOUNDING != 0
   }

   /// Its sample.
   pub fn sample(&self) -> usize {
      match self.source {
         Source::Sample(sample) => sample,
         _ => 0,
      }
   }
}

/// A player.
#[derive(Clone, Copy, Debug)]
pub struct Player {
   /// What it plays.
   pub song: Playing,
   /// The tracks that existed at the last tick, and [`Player::PAUSED`].
   pub status: u32,
   /// Ticks since the start.
   pub clock: u32,
   /// The sound or clip begun last.
   pub sound: u16,
   /// The tempo: 150 is a tick a frame.
   pub tempo: u16,
   /// The game's scale of the tempo.
   pub tempo_scale: u16,
   /// What each frame adds.
   pub tempo_step: u16,
   /// What was added and gave no tick yet.
   pub tempo_sum: u16,
   /// How many tracks it has.
   pub track_count: u8,
   /// The song's priority.
   pub priority: u8,
   /// Whether it refuses songs of a lower priority.
   pub has_start_check: bool,
   /// The first of its tracks.
   pub first_track: u8,
}

impl Player {
   /// The bit of a player that stands still.
   pub const PAUSED: u32 = 0x8000_0000;
   /// The bits of its tracks.
   pub const TRACKS: u32 = 0xFFFF;

   /// A player without tracks.
   pub const IDLE: Self = Self {
      song: Playing::Nothing,
      status: 0,
      clock: 0,
      sound: 0,
      tempo: 0,
      tempo_scale: 0,
      tempo_step: 0,
      tempo_sum: 0,
      track_count: 0,
      priority: 0,
      has_start_check: false,
      first_track: 0,
   };

   /// Whether it stands still.
   pub fn is_paused(&self) -> bool {
      self.status & Self::PAUSED != 0
   }

   /// Whether none of its tracks ran at the last tick.
   pub fn has_ended(&self) -> bool {
      self.status & Self::TRACKS == 0
   }

   /// The places of its tracks.
   pub fn tracks(&self) -> std::ops::Range<usize> {
      let first = usize::from(self.first_track);
      first..first + usize::from(self.track_count)
   }
}
