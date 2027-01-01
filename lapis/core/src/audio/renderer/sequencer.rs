//! Players and their tracks: ticks, commands, volume and pitch.

use super::driver::Driver;
use super::state::{CALL_LEVELS, Player, Playing, SHARED_BYTES, channel_status, tone_change, track_flags};
use super::table::{SPLIT, is_tone, plain_kind};
use crate::compilers::audio::commands::{self, LENGTHS};

/// What the tempo adds up to for a tick, and the tempo a song begins with: a tick a frame.
const TICK: u16 = 150;
/// The scale of a tempo that is not changed.
const WHOLE_TEMPO: u16 = 256;
/// Volumes, bends, places and tunings count from here.
const CENTRE: u8 = 64;

/// What the modulation changes.
const MODULATES_PITCH: u8 = 0;
const MODULATES_VOLUME: u8 = 1;
const MODULATES_PAN: u8 = 2;

/// Bytes of the numbers in commands.
const WORD_BYTES: u16 = 2;
const LONG_BYTES: u16 = 4;

impl Driver<'_> {
   /// A frame of a player: its ticks, then what they changed.
   pub(super) fn run_player(&mut self, slot: usize) {
      if self.players[slot].is_paused() {
         return;
      }

      let player = &self.players[slot];
      let mut sum = u32::from(player.tempo_sum) + u32::from(player.tempo_step);

      loop {
         self.players[slot].tempo_sum = sum as u16;

         if sum < u32::from(TICK) {
            break;
         }

         if !self.tick(slot) {
            return;
         }

         sum = u32::from(self.players[slot].tempo_sum).wrapping_sub(u32::from(TICK));
      }

      self.apply_changes(slot);
   }

   /// A tick of a player. False when none of its tracks was left.
   fn tick(&mut self, slot: usize) -> bool {
      let mut running = 0;

      for (number, track) in self.players[slot].tracks().enumerate() {
         if !self.tracks[track].exists() {
            continue;
         }

         running |= 1 << number;
         self.count_gates(track);

         if self.tracks[track].flags & track_flags::START != 0 {
            self.tracks[track].restart();
         }

         if self.run_commands(slot, track) {
            self.tracks[track].wait = self.tracks[track].wait.wrapping_sub(1);
            self.step_modulation(track);
         }
      }

      let player = &mut self.players[slot];
      player.clock = player.clock.wrapping_add(1);
      player.status = if running == 0 { Player::PAUSED } else { running };
      running != 0
   }

   /// Counts how long the notes of a track last, and lets go the ones at their end.
   fn count_gates(&mut self, track: usize) {
      let mut at = self.tracks[track].channel;

      while let Some(channel) = at {
         let here = &mut self.channels[usize::from(channel)];
         at = here.next;

         if !here.is_on() {
            self.unlink(channel);
         } else if here.gate != 0 {
            here.gate -= 1;

            if here.gate == 0 {
               here.status |= channel_status::STOP;
            }
         }
      }
   }

   fn byte(&mut self, slot: usize, track: usize) -> u8 {
      let at = self.tracks[track].offset;
      self.tracks[track].offset = at.wrapping_add(1);
      self.command_byte(slot, at)
   }

   /// A number of two bytes where the track is, which stays there.
   fn word(&self, slot: usize, track: usize) -> u16 {
      let at = self.tracks[track].offset;
      u16::from_le_bytes([0, 1].map(|byte: u16| self.command_byte(slot, at.wrapping_add(byte))))
   }

   /// Goes to the target the track is at, or past it.
   fn jump_if(&mut self, slot: usize, track: usize, is_taken: bool) {
      let target = self.word(slot, track);
      let track = &mut self.tracks[track];
      track.offset = if is_taken {
         target
      } else {
         track.offset.wrapping_add(WORD_BYTES)
      };
   }

   /// Runs a track until it waits. False when it ended.
   fn run_commands(&mut self, slot: usize, track: usize) -> bool {
      while self.tracks[track].wait == 0 {
         let byte = self.command_byte(slot, self.tracks[track].offset);
         let here = &mut self.tracks[track];
         let mut command = here.running;

         if byte >= commands::COMMAND_FIRST {
            here.offset = here.offset.wrapping_add(1);
            command = byte;

            if byte <= commands::NOTE_LAST || byte >= commands::RUNNING_FIRST {
               here.running = byte;
            }
         }

         here.events = here.events.wrapping_add(1);

         if command < commands::COMMAND_FIRST {
            self.end_track(track);
            return false;
         }

         if commands::is_note(command) {
            self.begin_note(slot, track, usize::from(command - commands::NOTE));
         } else if commands::is_wait(command) {
            self.tracks[track].wait = LENGTHS[usize::from(command - commands::WAIT)];
         } else {
            self.run_command(slot, track, command);

            if self.tracks[track].flags == 0 {
               return false;
            }
         }
      }

      true
   }

   fn run_command(&mut self, slot: usize, track: usize, command: u8) {
      match command {
         commands::JUMP => self.jump_if(slot, track, true),
         commands::CALL => {
            let here = &mut self.tracks[track];
            let depth = usize::from(here.call_depth);

            if depth == CALL_LEVELS {
               return self.end_track(track);
            }

            here.stack[depth] = here.offset.wrapping_add(WORD_BYTES);
            here.call_depth += 1;
            self.jump_if(slot, track, true);
         }
         commands::RETURN => {
            let here = &mut self.tracks[track];

            if here.call_depth != 0 {
               here.call_depth -= 1;
               here.offset = here.stack[usize::from(here.call_depth)];
            }
         }
         commands::REPEAT => {
            let times = self.byte(slot, track);
            let here = &mut self.tracks[track];

            if times != 0 {
               here.repeat = here.repeat.wrapping_add(1);
            }

            let is_again = times == 0 || here.repeat < times;

            if !is_again {
               here.repeat = 0;
            }

            self.jump_if(slot, track, is_again);
         }
         commands::VAR => self.run_shared_command(slot, track),
         commands::PRIORITY => self.tracks[track].priority = self.byte(slot, track),
         commands::TEMPO => {
            let tempo = u16::from(self.byte(slot, track)) * 2;
            let player = &mut self.players[slot];
            player.tempo = tempo;
            player.tempo_step = ((u32::from(tempo) * u32::from(player.tempo_scale)) >> 8) as u16;
         }
         commands::PROGRAM => {
            let program = self.byte(slot, track);
            self.tracks[track].program = program;
            self.tracks[track].voice = self.voice_of(slot, program);
         }
         commands::EXT => self.run_extended_command(slot, track),
         commands::NOTE_OFF => self.let_note_go(slot, track),
         commands::TRANSPOSE
         | commands::VOLUME
         | commands::PAN
         | commands::BEND
         | commands::BEND_RANGE
         | commands::FINE_TUNE => self.set_volume_or_pitch(slot, track, command),
         commands::LFO_SPEED..=commands::MOD_TYPE => self.set_modulation(slot, track, command),
         _ => self.end_track(track),
      }
   }

   fn set_volume_or_pitch(&mut self, slot: usize, track: usize, command: u8) {
      let value = self.byte(slot, track);
      let from_centre = value.wrapping_sub(CENTRE) as i8;
      let here = &mut self.tracks[track];

      match command {
         commands::TRANSPOSE => here.transpose = value as i8,
         commands::VOLUME => here.volume = value,
         commands::PAN => here.pan = from_centre,
         commands::BEND => here.bend = from_centre,
         commands::BEND_RANGE => here.bend_range = value,
         _ => here.tune = from_centre,
      }

      here.flags |= match command {
         commands::VOLUME | commands::PAN => track_flags::VOLUME_CHANGE,
         _ => track_flags::PITCH_CHANGE,
      };
   }

   fn set_modulation(&mut self, slot: usize, track: usize, command: u8) {
      let value = self.byte(slot, track);
      let here = &mut self.tracks[track];

      match command {
         commands::LFO_SPEED => here.wave_speed = value,
         commands::LFO_DELAY => here.wave_delay = value,
         commands::MOD_DEPTH => here.depth = value,
         _ if value != here.modulated => {
            here.modulated = value;
            here.flags |= track_flags::CHANGES;
         }
         _ => (),
      }

      if value == 0 && matches!(command, commands::LFO_SPEED | commands::MOD_DEPTH) {
         self.clear_modulation(track);
      }
   }

   /// The commands with the bytes all songs share.
   fn run_shared_command(&mut self, slot: usize, track: usize) {
      let operation = self.byte(slot, track);
      let place = usize::from(self.byte(slot, track)) % SHARED_BYTES;
      let data = self.byte(slot, track);
      let value = self.shared[place];
      let other = self.shared[usize::from(data) % SHARED_BYTES];
      // The second half of each group works with another shared byte instead of the number.
      let (operation, with) = match operation {
         0..=2 => (operation, data),
         3..=5 => (operation - 3, other),
         6..=11 => (operation - 3, data),
         12..=17 => (operation - 9, other),
         _ => return,
      };

      let is_met = match operation {
         0 => return self.shared[place] = with,
         1 => return self.shared[place] = value.wrapping_add(with),
         2 => return self.shared[place] = value.wrapping_sub(with),
         3 => value == with,
         4 => value != with,
         5 => value > with,
         6 => value >= with,
         7 => value <= with,
         _ => value < with,
      };
      self.jump_if(slot, track, is_met);
   }

   fn run_extended_command(&mut self, slot: usize, track: usize) {
      let command = self.byte(slot, track);

      match command {
         commands::EXT_HOLD => return self.hold(slot, track),
         commands::EXT_START_OFFSET => {
            let bytes = [(); LONG_BYTES as usize].map(|()| self.byte(slot, track));
            self.tracks[track].start_offset = u32::from_le_bytes(bytes);
            return;
         }
         commands::EXT_ECHO_VOLUME..=commands::EXT_SWEEP => (),
         _ => return self.end_track(track),
      }

      let value = self.byte(slot, track);
      let here = &mut self.tracks[track];
      let is_split = plain_kind(here.voice.kind) == SPLIT;

      match command {
         commands::EXT_ECHO_VOLUME => here.echo_volume = value,
         commands::EXT_ECHO_LENGTH => here.echo_length = value,
         commands::EXT_TONE_LENGTH => here.voice.tone_length = value,
         commands::EXT_SWEEP => here.voice.pan_sweep = value,
         _ if is_split => (),
         commands::EXT_ATTACK => here.voice.envelope[0] = value,
         commands::EXT_DECAY => here.voice.envelope[1] = value,
         commands::EXT_SUSTAIN => here.voice.envelope[2] = value,
         _ => here.voice.envelope[3] = value,
      }
   }

   /// Runs itself again each tick until it was held for so many.
   fn hold(&mut self, slot: usize, track: usize) {
      let ticks = self.word(slot, track);
      let here = &mut self.tracks[track];

      if here.hold < ticks {
         here.hold += 1;
         // Back to the command itself; its second byte was read.
         here.offset = here.offset.wrapping_sub(WORD_BYTES);
         here.wait = 1;
      } else {
         here.hold = 0;
         here.offset = here.offset.wrapping_add(WORD_BYTES);
      }
   }

   fn step_modulation(&mut self, track: usize) {
      const HALF: i32 = 128;
      const QUARTER: u8 = 64;
      const DEPTH_SHIFT: i32 = 6;
      let here = &mut self.tracks[track];

      if here.wave_speed == 0 || here.depth == 0 {
         return;
      }

      if here.wave_delay_left != 0 {
         here.wave_delay_left -= 1;
         return;
      }

      here.wave_phase = here.wave_phase.wrapping_add(here.wave_speed);
      let is_falling = here.wave_phase.wrapping_sub(QUARTER) as i8 >= 0;
      let height = if is_falling {
         HALF - i32::from(here.wave_phase)
      } else {
         i32::from(here.wave_phase as i8)
      };
      let value = ((i32::from(here.depth) * height) >> DEPTH_SHIFT) as i8;

      if value != here.modulation {
         here.modulation = value;
         here.flags |= modulation_change(here.modulated);
      }
   }

   pub(super) fn clear_modulation(&mut self, track: usize) {
      let here = &mut self.tracks[track];
      here.wave_phase = 0;
      here.modulation = 0;
      here.flags |= modulation_change(here.modulated);
   }

   /// Computes a track's volume and pitch when they changed.
   pub(super) fn compute_volume_and_pitch(&mut self, track: usize) {
      let here = &mut self.tracks[track];
      let modulation = |what: u8| {
         if here.modulated == what {
            i32::from(here.modulation)
         } else {
            0
         }
      };

      if here.flags & track_flags::VOLUME != 0 {
         let mut volume = (u32::from(here.volume) * u32::from(here.volume_scale)) >> 5;

         if here.modulated == MODULATES_VOLUME {
            volume = volume.wrapping_mul((modulation(MODULATES_VOLUME) + 128) as u32) >> 7;
         }

         let place = (2 * i32::from(here.pan) + modulation(MODULATES_PAN)).clamp(-128, 127);
         here.right = (((place + 128) as u32).wrapping_mul(volume) >> 8) as u8;
         here.left = (((127 - place) as u32).wrapping_mul(volume) >> 8) as u8;
      }

      if here.flags & track_flags::PITCH != 0 {
         let bend = i32::from(here.bend) * i32::from(here.bend_range);
         let pitch = (i32::from(here.tune) + bend) * 4
            + i32::from(here.transpose) * 256
            + modulation(MODULATES_PITCH) * 16;
         here.key_added = (pitch >> 8) as i8;
         here.fine_added = pitch as u8;
      }

      here.flags &= !(track_flags::VOLUME | track_flags::PITCH);
   }

   /// Gives what changed to the channels.
   fn apply_changes(&mut self, slot: usize) {
      for track in self.players[slot].tracks() {
         let flags = self.tracks[track].flags;

         if !self.tracks[track].exists() || flags & track_flags::CHANGES == 0 {
            continue;
         }

         self.compute_volume_and_pitch(track);
         // Computing took the lower bit of each change away; the upper one tells that the channels need it.
         let flags = self.tracks[track].flags;
         let mut at = self.tracks[track].channel;

         while let Some(channel) = at {
            let index = usize::from(channel);
            at = self.channels[index].next;

            if !self.channels[index].is_on() {
               self.unlink(channel);
               continue;
            }

            let is_tone = is_tone(self.channels[index].kind);

            if flags & track_flags::VOLUME_CHANGE != 0 {
               self.set_channel_volume(index, track);
               self.channels[index].changed |= if is_tone { tone_change::VOLUME } else { 0 };
            }

            if flags & track_flags::PITCH_CHANGE != 0 {
               self.set_channel_pitch(index, track);
               self.channels[index].changed |= if is_tone { tone_change::PITCH } else { 0 };
            }
         }

         self.tracks[track].flags &= track_flags::KEPT;
      }
   }

   /// Begins a song of the table, or the one without tracks.
   pub(super) fn begin_song(&mut self, slot: usize, song: Option<usize>, sound: u16) {
      const SETS_REVERB: u8 = 0x80;
      let table = self.table;
      let Some(number) = song else {
         self.begin_tracks(slot, Playing::Empty, sound, 0, &[]);
         return;
      };
      let song = &table.songs[number];
      let has_begun = self.begin_tracks(slot, Playing::Song(number), sound, song.priority, &song.tracks);

      if has_begun && song.reverb & SETS_REVERB != 0 {
         self.reverb = song.reverb & !SETS_REVERB;
      }
   }

   /// Begins a song's tracks. False when the player plays one of a higher priority, and checks that.
   pub(super) fn begin_tracks(
      &mut self,
      slot: usize,
      song: Playing,
      sound: u16,
      priority: u8,
      starts: &[u16],
   ) -> bool {
      let player = &self.players[slot];
      let first = &self.tracks[usize::from(player.first_track)];
      let is_starting = player.song != Playing::Nothing && first.flags & track_flags::START != 0;
      let is_idle = !is_starting && (player.has_ended() || player.is_paused());

      if player.has_start_check && !is_idle && player.priority > priority {
         return false;
      }

      self.players[slot] = Player {
         song,
         sound,
         priority,
         status: 0,
         clock: 0,
         tempo: TICK,
         tempo_step: TICK,
         tempo_scale: WHOLE_TEMPO,
         tempo_sum: 0,
         ..self.players[slot]
      };

      for (number, track) in self.players[slot].tracks().enumerate() {
         self.stop_track(track);
         let here = &mut self.tracks[track];
         here.flags = 0;

         if let Some(start) = starts.get(number) {
            here.flags = track_flags::EXISTS | track_flags::START;
            here.channel = None;
            here.offset = *start;
         }
      }

      true
   }
}

fn modulation_change(modulated: u8) -> u8 {
   if modulated == MODULATES_PITCH {
      track_flags::PITCH_CHANGE
   } else {
      track_flags::VOLUME_CHANGE
   }
}
