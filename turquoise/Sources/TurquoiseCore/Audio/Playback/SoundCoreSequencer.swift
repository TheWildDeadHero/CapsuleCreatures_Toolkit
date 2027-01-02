/// Players and tracks: the songs' commands and what changes the notes they play.
extension SoundCore
{
   private static let COMMANDS_MAX = 1 << 16
   private static let SIGNED_OFFSET = 64
   private static let WORD_BYTES = 2
   private static let START_BYTES = 4

   private static let TRACK_BEND_RANGE = 2
   private static let TRACK_VOLUME_SCALE = 64
   private static let TRACK_LFO_SPEED = 22

   private static let VARIABLE_MASK = SongCommands.VAR_BYTES - 1
   private static let OPERATIONS_WITH_VALUE = 3
   private static let COMPARISONS = 6

   private static let EXT_ECHO_VOLUME = 0
   private static let EXT_ECHO_LENGTH = 1
   private static let EXT_RELEASE = 2
   private static let EXT_ATTACK = 5
   private static let EXT_DECAY = 6
   private static let EXT_SUSTAIN = 7
   private static let EXT_LENGTH = 8
   private static let EXT_SWEEP = 9

   private static let LFO_QUARTER = 64
   private static let LFO_HALF = 128
   private static let LFO_SHIFT = 6

   /// The low byte of a number, with a sign.
   static func signed(_ value: Int) -> Int { Int(Int8(truncatingIfNeeded: value)) }

   /// Runs a player's ticks of one frame, then passes its tracks' changes on to their channels.
   func run_player(_ player: Player) throws
   {
      if player.status & SoundCore.PLAYER_PAUSED != 0
      {
         return
      }

      player.tempo_left += player.tempo

      while player.tempo_left >= SoundCore.TEMPO_START
      {
         var running: UInt32 = 0

         for index in 0..<player.count
            where tracks[player.first + index].flags & SoundCore.TRACK_EXISTS != 0
         {
            running |= 1 << index
            try run_track(player, player.first + index)
         }

         player.clock += 1

         if running == 0
         {
            player.status = SoundCore.PLAYER_PAUSED
            return
         }

         player.status = running
         player.tempo_left -= SoundCore.TEMPO_START
      }

      for track in tracks(of: player)
         where track.flags & SoundCore.TRACK_EXISTS != 0 && track.flags & SoundCore.TRACK_CHANGES != 0
      {
         change_channels(track)
      }
   }

   /// Resets the vibrato when it is off.
   func clear_mod(_ track: Track, _ is_off: Bool)
   {
      if is_off
      {
         track.mod = 0
         track.lfo_phase = 0
         note_mod(track)
      }
   }

   /// The next byte. A song that runs past its last byte ends there.
   static func peek(_ data: [UInt8], _ track: Track) -> Int
   {
      return track.offset < data.count ? Int(data[track.offset]) : SongCommands.END
   }

   /// Takes the next byte.
   static func take(_ data: [UInt8], _ track: Track) -> Int
   {
      let value = peek(data, track)
      track.offset += 1
      return value
   }

   private static func take_word(_ data: [UInt8], _ track: Track) -> Int
   {
      let low = take(data, track)
      return low | take(data, track) << BYTE_BITS
   }

   /// Goes to the address that follows, or past it.
   private static func jump(_ data: [UInt8], _ track: Track, _ is_taken: Bool = true)
   {
      let target = take_word(data, track)
      track.offset = is_taken ? target : track.offset
   }

   /// One tick of a track.
   private func run_track(_ player: Player, _ index: Int) throws
   {
      let song = player.song ?? PlayedSong()
      var track = tracks[index]

      for channel in channels(of: track)
      {
         if !channel.is_on
         {
            unlink(channel)
         }
         else if channel.gate > 0
         {
            channel.gate -= 1
            channel.status |= channel.gate == 0 ? SoundCore.CHANNEL_STOP : 0
         }
      }

      if track.flags & SoundCore.TRACK_START != 0
      {
         track = SoundCore.started(track)
         tracks[index] = track
      }

      var commands = 0

      while track.wait == 0
      {
         if commands == SoundCore.COMMANDS_MAX
         {
            throw DocumentError("track \(index - player.first) goes in a circle without a wait")
         }

         commands += 1
         run_command(player, song, track, index + 1)

         if track.flags == 0
         {
            return
         }
      }

      track.wait -= 1
      run_lfo(track)
   }

   /// A track as it is when its song starts.
   private static func started(_ track: Track) -> Track
   {
      let fresh = Track(at: track.offset)
      fresh.flags = TRACK_EXISTS
      fresh.bend_range = TRACK_BEND_RANGE
      fresh.volume_scale = TRACK_VOLUME_SCALE
      fresh.lfo_speed = TRACK_LFO_SPEED
      fresh.voice.kind = .square_sweep
      return fresh
   }

   private func run_lfo(_ track: Track)
   {
      if track.lfo_speed == 0 || track.mod_depth == 0
      {
         return
      }

      if track.lfo_delay_left > 0
      {
         track.lfo_delay_left -= 1
         return
      }

      track.lfo_phase = (track.lfo_phase + track.lfo_speed) & SoundCore.BYTE_MASK
      let is_outer = SoundCore.signed(track.lfo_phase - SoundCore.LFO_QUARTER) < 0
      let wave = is_outer ? SoundCore.signed(track.lfo_phase) : SoundCore.LFO_HALF - track.lfo_phase
      let mod = SoundCore.signed((track.mod_depth * wave) >> SoundCore.LFO_SHIFT)

      if mod != track.mod
      {
         track.mod = mod
         note_mod(track)
      }
   }

   private func note_mod(_ track: Track)
   {
      track.flags |= track.mod_type == SoundCore.MOD_PITCH ? SoundCore.PITCH_CHANGED : SoundCore.VOLUME_CHANGED
   }

   private func run_command(_ player: Player, _ song: PlayedSong, _ track: Track, _ rank: Int)
   {
      let data = song.data
      var command = SoundCore.peek(data, track)

      if command < SongCommands.COMMAND_FIRST
      {
         command = track.running
      }
      else
      {
         track.offset += 1
         let is_kept = command < SongCommands.WAIT || command >= SongCommands.PROGRAM
         track.running = is_kept ? command : track.running
      }

      if command < SongCommands.COMMAND_FIRST
      {
         end(track)
      }
      else if SongCommands.is_note(command)
      {
         play_note(player, song, track, rank, SongCommands.LENGTHS[command - SongCommands.NOTE])
      }
      else if SongCommands.is_wait(command)
      {
         track.wait = SongCommands.LENGTHS[command - SongCommands.WAIT]
      }
      else if command < SongCommands.PRIORITY
      {
         run_flow(track, data, command)
      }
      else
      {
         run_setting(player, song, track, command)
      }
   }

   /// A command that says where the track goes on.
   private func run_flow(_ track: Track, _ data: [UInt8], _ command: Int)
   {
      switch command
      {
         case SongCommands.JUMP:
            SoundCore.jump(data, track)

         case SongCommands.CALL where track.stack.count < SoundCore.CALLS_MAX:
            track.stack.append(track.offset + SoundCore.WORD_BYTES)
            SoundCore.jump(data, track)

         case SongCommands.RETURN:
            track.offset = track.stack.popLast() ?? track.offset

         case SongCommands.REPEAT:
            let times = SoundCore.take(data, track)

            if times == 0
            {
               SoundCore.jump(data, track)
               return
            }

            track.repeats = (track.repeats + 1) & SoundCore.BYTE_MASK
            let is_again = track.repeats < times
            track.repeats = is_again ? track.repeats : 0
            SoundCore.jump(data, track, is_again)

         case SongCommands.VAR:
            run_variable(track, data)

         default:
            end(track)
      }
   }

   /// A command that changes the track or its player.
   private func run_setting(_ player: Player, _ song: PlayedSong, _ track: Track, _ command: Int)
   {
      let data = song.data

      switch command
      {
         case SongCommands.EXT:
            run_further(track, data)
            return

         case SongCommands.NOTE_OFF:
            release_note(track, data)
            return

         case SongCommands.PRIORITY..<SongCommands.EXT:
            break

         default:
            end(track)
            return
      }

      let value = SoundCore.take(data, track)
      let offset = SoundCore.signed(value - SoundCore.SIGNED_OFFSET)

      switch command
      {
         case SongCommands.PRIORITY:
            track.priority = value

         case SongCommands.TEMPO:
            player.tempo = value * SoundCore.TWICE

         case SongCommands.TRANSPOSE:
            track.transpose = SoundCore.signed(value)
            track.flags |= SoundCore.PITCH_CHANGED

         case SongCommands.PROGRAM:
            track.program = value
            track.voice = song.voice(value)

         case SongCommands.VOLUME:
            track.volume = value
            track.flags |= SoundCore.VOLUME_CHANGED

         case SongCommands.PAN:
            track.pan = offset
            track.flags |= SoundCore.VOLUME_CHANGED

         case SongCommands.BEND:
            track.bend = offset
            track.flags |= SoundCore.PITCH_CHANGED

         case SongCommands.BEND_RANGE:
            track.bend_range = value
            track.flags |= SoundCore.PITCH_CHANGED

         case SongCommands.LFO_SPEED:
            track.lfo_speed = value
            clear_mod(track, value == 0)

         case SongCommands.LFO_DELAY:
            track.lfo_delay = value

         case SongCommands.MOD_DEPTH:
            track.mod_depth = value
            clear_mod(track, value == 0)

         case SongCommands.MOD_TYPE:
            let changes = SoundCore.VOLUME_CHANGED | SoundCore.PITCH_CHANGED
            track.flags |= value == track.mod_type ? 0 : changes
            track.mod_type = value

         default:
            // Fine tuning, the last of them.
            track.tune = offset
            track.flags |= SoundCore.PITCH_CHANGED
      }
   }

   /// A command that reckons with the song's variables, or jumps by them.
   private func run_variable(_ track: Track, _ data: [UInt8])
   {
      let operation = SoundCore.take(data, track)
      let place = SoundCore.take(data, track) & SoundCore.VARIABLE_MASK
      let value = SoundCore.take(data, track)
      let old = variables[place]
      let other = variables[value & SoundCore.VARIABLE_MASK]

      if operation < SongCommands.VAR_FIRST_JUMP
      {
         let right = operation < SoundCore.OPERATIONS_WITH_VALUE ? value : other
         let results = [right, old + right, old - right]
         variables[place] = results[operation % SoundCore.OPERATIONS_WITH_VALUE] & SoundCore.BYTE_MASK
      }
      else if operation < SongCommands.VAR_OPERATIONS
      {
         let comparison = operation - SongCommands.VAR_FIRST_JUMP
         let right = comparison < SoundCore.COMPARISONS ? value : other
         let results = [old == right, old != right, old > right, old >= right, old <= right, old < right]
         SoundCore.jump(data, track, results[comparison % SoundCore.COMPARISONS])
      }
   }

   /// A command of the second table.
   private func run_further(_ track: Track, _ data: [UInt8])
   {
      let command = SoundCore.take(data, track)
      let has_envelope = track.voice.kind != .split

      switch command
      {
         case SoundCore.EXT_ECHO_VOLUME:
            track.echo_volume = SoundCore.take(data, track)

         case SoundCore.EXT_ECHO_LENGTH:
            track.echo_length = SoundCore.take(data, track)

         case SoundCore.EXT_ATTACK:
            let value = SoundCore.take(data, track)
            track.voice.attack = has_envelope ? value : track.voice.attack

         case SoundCore.EXT_DECAY:
            let value = SoundCore.take(data, track)
            track.voice.decay = has_envelope ? value : track.voice.decay

         case SoundCore.EXT_SUSTAIN:
            let value = SoundCore.take(data, track)
            track.voice.sustain = has_envelope ? value : track.voice.sustain

         case SoundCore.EXT_RELEASE:
            let value = SoundCore.take(data, track)
            track.voice.release = has_envelope ? value : track.voice.release

         case SongCommands.EXT_HOLD:
            hold(track, data)

         case SongCommands.EXT_START:
            track.start_offset = (0..<SoundCore.START_BYTES).reduce(0) {
               $0 | SoundCore.take(data, track) << ($1 * SoundCore.BYTE_BITS)
            }

         case SoundCore.EXT_LENGTH:
            track.voice.length = SoundCore.take(data, track)

         case SoundCore.EXT_SWEEP:
            track.voice.pan_sweep = SoundCore.take(data, track)

         default:
            end(track)
      }
   }

   /// Waits a number of ticks: the command runs again on each tick until it has waited long enough.
   private func hold(_ track: Track, _ data: [UInt8])
   {
      let before = track.offset - SoundCore.WORD_BYTES
      let ticks = SoundCore.take_word(data, track)

      if track.hold < ticks
      {
         track.hold += 1
         track.offset = before
         track.wait = 1
      }
      else
      {
         track.hold = 0
      }
   }

   /// Ends a track: its notes are released and no longer belong to it.
   private func end(_ track: Track)
   {
      for channel in channels(of: track)
      {
         channel.status |= channel.is_on ? SoundCore.CHANNEL_STOP : 0
         unlink(channel)
      }

      track.flags = 0
   }

   /// Releases the newest note of a key; without a key, of the last one played.
   private func release_note(_ track: Track, _ data: [UInt8])
   {
      if SoundCore.peek(data, track) < SongCommands.COMMAND_FIRST
      {
         track.key = SoundCore.take(data, track)
      }

      let note = channels(of: track).first {
         $0.status & (SoundCore.CHANNEL_START | SoundCore.CHANNEL_PHASE) != 0
            && $0.status & SoundCore.CHANNEL_STOP == 0 && $0.played_key == track.key
      }
      note?.status |= SoundCore.CHANNEL_STOP
   }
}
