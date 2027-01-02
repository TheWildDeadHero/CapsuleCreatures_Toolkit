/// Notes: the channels they take, their volumes and their pitches.
extension SoundCore
{
   /// What a vibrato changes.
   static let MOD_PITCH = 0
   private static let MOD_VOLUME = 1
   private static let MOD_PAN = 2

   private static let PRIORITY_MAX = 255
   private static let DRUM_HAS_PAN = 0x80
   private static let DRUM_PAN_MIDDLE = 0xC0
   private static let SWEEP_OFF = 0x08
   private static let SWEEP_TIME = 0x70

   private static let MOD_PITCH_STEP = 16
   private static let PITCH_STEPS = 4
   private static let VOLUME_SCALE_SHIFT = 5
   private static let MOD_VOLUME_SHIFT = 7
   private static let SIDE_SHIFT = 8
   private static let CHANNEL_VOLUME_SHIFT = 14
   private static let SIDE_MIDDLE = 128
   private static let SIDE_MAX = 127

   private static let KEYS_PER_OCTAVE = SongCommands.KEYS_PER_OCTAVE
   private static let SAMPLE_KEY_MAX = 178
   private static let OCTAVES_MAX = 14
   private static let FRACTION_TOP_SHIFT = 24
   private static let PRODUCT_SHIFT = 32
   private static let TONE_KEY_MIN = 36
   private static let TONE_KEY_MAX = 130
   private static let TONE_FREQUENCY_BASE = 2048
   private static let NOISE_KEY_MIN = 21

   /// 2^31 times the frequency of each key of an octave.
   private static let OCTAVE: [UInt64] = [
      2147483648, 2275179671, 2410468894, 2553802834, 2705659852, 2866546760, 3037000500, 3217589947, 3408917802,
      3611622603, 3826380858, 4053909305]

   /// The tone channels' frequencies of the lowest octave.
   private static let TONE_OCTAVE = [
      -2004, -1891, -1785, -1685, -1591, -1501, -1417, -1337, -1262, -1192, -1125, -1062]

   /// The noise channel's register for each key: a shift and a divisor.
   private static let NOISE_KEYS: [UInt32] = [
      0xD7, 0xD6, 0xD5, 0xD4, 0xC7, 0xC6, 0xC5, 0xC4, 0xB7, 0xB6, 0xB5, 0xB4, 0xA7, 0xA6, 0xA5, 0xA4,
      0x97, 0x96, 0x95, 0x94, 0x87, 0x86, 0x85, 0x84, 0x77, 0x76, 0x75, 0x74, 0x67, 0x66, 0x65, 0x64,
      0x57, 0x56, 0x55, 0x54, 0x47, 0x46, 0x45, 0x44, 0x37, 0x36, 0x35, 0x34, 0x27, 0x26, 0x25, 0x24,
      0x17, 0x16, 0x15, 0x14, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, 0x00]

   /// Plays a note, if a channel is free for it.
   func play_note(_ player: Player, _ song: PlayedSong, _ track: Track, _ rank: Int, _ length: Int)
   {
      SoundCore.read_note(track, song.data, length)
      let (voice, key, drum_pan) = chosen_voice(track)

      if voice.kind.is_choice || voice.kind == .none
      {
         return
      }

      let priority = min(player.priority + track.priority, SoundCore.PRIORITY_MAX)
      let chosen = voice.kind.is_tone ? free_tone(voice.kind, priority, rank) : free_channel(priority, rank)

      if chosen == SoundCore.NONE
      {
         return
      }

      let channel = channels[chosen]
      unlink(channel)
      channel.previous = SoundCore.NONE
      channel.next = track.channel

      if track.channel != SoundCore.NONE
      {
         channels[track.channel].previous = chosen
      }

      track.channel = chosen
      channel.track = rank
      track.lfo_delay_left = track.lfo_delay
      clear_mod(track, track.lfo_delay != 0)
      SoundCore.reckon(track)

      channel.voice = voice
      channel.gate = track.gate
      channel.played_key = track.key
      channel.velocity = track.velocity
      channel.priority = priority
      channel.key = key
      channel.drum_pan = drum_pan
      channel.attack = voice.attack
      channel.decay = voice.decay
      channel.sustain = voice.sustain
      channel.release = voice.release
      channel.echo_volume = track.echo_volume
      channel.echo_length = track.echo_length
      SoundCore.set_sides(channel, track)
      channel.frequency = SoundCore.frequency(channel, track)

      if voice.kind.is_tone
      {
         let is_swept = voice.pan_sweep & SoundCore.DRUM_HAS_PAN == 0 && voice.pan_sweep & SoundCore.SWEEP_TIME != 0
         channel.length = voice.length
         channel.sweep = is_swept ? voice.pan_sweep : SoundCore.SWEEP_OFF
      }
      else
      {
         channel.count = track.start_offset
      }

      channel.status = SoundCore.CHANNEL_START
      track.flags &= ~SoundCore.TRACK_CHANGES
   }

   /// Passes what changed in a track on to its channels.
   func change_channels(_ track: Track)
   {
      SoundCore.reckon(track)

      for channel in channels(of: track)
      {
         if !channel.is_on
         {
            unlink(channel)
            continue
         }

         if track.flags & SoundCore.VOLUME_CHANGED != 0
         {
            SoundCore.set_sides(channel, track)
            channel.changes |= SoundCore.TONE_VOLUME
         }

         if track.flags & SoundCore.PITCH_CHANGED != 0
         {
            channel.frequency = SoundCore.frequency(channel, track)
            channel.changes |= SoundCore.TONE_PITCH
         }
      }

      track.flags &= ~SoundCore.TRACK_CHANGES
   }

   /// Reads a note's key, velocity and further ticks. Each may follow; what is missing stays as it was.
   private static func read_note(_ track: Track, _ data: [UInt8], _ length: Int)
   {
      track.gate = length

      if peek(data, track) < SongCommands.COMMAND_FIRST
      {
         track.key = take(data, track)

         if peek(data, track) < SongCommands.COMMAND_FIRST
         {
            track.velocity = take(data, track)

            if peek(data, track) < SongCommands.COMMAND_FIRST
            {
               track.gate = (track.gate + take(data, track)) & BYTE_MASK
            }
         }
      }
   }

   /// The voice of a track's note, its key and, of a drum, its panning.
   private func chosen_voice(_ track: Track) -> (PlayedVoice, key: Int, drum_pan: Int)
   {
      let voice = track.voice

      switch voice.kind
      {
         case .split:
            return (bank.voice_at(voice.set, voice.keymap[track.key]), track.key, 0)

         case .drums:
            let drum = bank.voice_at(voice.set, track.key)
            let pan = SoundCore.signed((drum.pan_sweep - SoundCore.DRUM_PAN_MIDDLE) * SoundCore.TWICE)
            return (drum, drum.key, drum.pan_sweep & SoundCore.DRUM_HAS_PAN != 0 ? pan : 0)

         default:
            return (voice, track.key, 0)
      }
   }

   /// The channel of a tone, unless a more important note has it.
   private func free_tone(_ kind: VoiceKind, _ priority: Int, _ rank: Int) -> Int
   {
      let chosen = SoundCore.TONES_FIRST + kind.tone_channel
      let channel = channels[chosen]
      let is_taken = channel.is_on && channel.status & SoundCore.CHANNEL_STOP == 0
      let is_ours = channel.priority < priority || channel.priority == priority && channel.track >= rank
      return !is_taken || is_ours ? chosen : SoundCore.NONE
   }

   /// A channel for a sample: a silent one, else the least important of those being released, else the least important
   /// that is not above the new note; of equals, the one of the last track.
   private func free_channel(_ priority: Int, _ rank: Int) -> Int
   {
      var found = SoundCore.NONE
      var best = (priority: priority, track: rank)
      var has_released = false

      for (index, channel) in channels[..<bank.channels].enumerated()
      {
         if !channel.is_on
         {
            return index
         }

         let is_released = channel.status & SoundCore.CHANNEL_STOP != 0
         let is_better = channel.priority < best.priority
            || channel.priority == best.priority && channel.track >= best.track

         if is_released && !has_released || is_released == has_released && is_better
         {
            has_released = is_released
            best = (channel.priority, channel.track)
            found = index
         }
      }

      return found
   }

   /// Reckons a track's volumes and pitch from what the commands have set.
   private static func reckon(_ track: Track)
   {
      if track.flags & VOLUME_SET != 0
      {
         var volume = (track.volume * track.volume_scale) >> VOLUME_SCALE_SHIFT
         var pan = track.pan * TWICE

         if track.mod_type == MOD_VOLUME
         {
            volume = (volume * (track.mod + SIDE_MIDDLE)) >> MOD_VOLUME_SHIFT
         }
         else if track.mod_type == MOD_PAN
         {
            pan += track.mod
         }

         pan = min(max(pan, -SIDE_MIDDLE), SIDE_MAX)
         track.right = (((pan + SIDE_MIDDLE) * volume) >> SIDE_SHIFT) & BYTE_MASK
         track.left = (((SIDE_MAX - pan) * volume) >> SIDE_SHIFT) & BYTE_MASK
      }

      if track.flags & PITCH_SET != 0
      {
         var pitch = (track.tune + track.bend * track.bend_range) * PITCH_STEPS + track.transpose << BYTE_BITS
         pitch += track.mod_type == MOD_PITCH ? track.mod * MOD_PITCH_STEP : 0
         track.key_offset = signed(pitch >> BYTE_BITS)
         track.pitch_offset = pitch & BYTE_MASK
      }

      track.flags &= ~(VOLUME_SET | PITCH_SET)
   }

   private static func set_sides(_ channel: Channel, _ track: Track)
   {
      let right = channel.velocity * (SIDE_MIDDLE + channel.drum_pan) * track.right
      let left = channel.velocity * (SIDE_MAX - channel.drum_pan) * track.left
      channel.right = min(right >> CHANNEL_VOLUME_SHIFT, LEVEL_MAX)
      channel.left = min(left >> CHANNEL_VOLUME_SHIFT, LEVEL_MAX)
   }

   private static func frequency(_ channel: Channel, _ track: Track) -> UInt32
   {
      let key = max(channel.key + track.key_offset, 0)

      guard let sample = channel.voice.sample else
      {
         return tone_frequency(channel.voice.kind, key, track.pitch_offset)
      }

      return sample_frequency(sample, key, track.pitch_offset)
   }

   /// How fast a sample plays at a key.
   /// - Parameters:
   ///   - sample: The sample.
   ///   - key: The key.
   ///   - fine: 256ths of the way to the next one.
   private static func sample_frequency(_ sample: PlayedSample, _ key: Int, _ fine: Int) -> UInt32
   {
      let (key, fine) = key > SAMPLE_KEY_MAX ? (SAMPLE_KEY_MAX, BYTE_MASK) : (key, fine)
      let low = factor(key)
      let between = low + ((factor(key + 1) &- low) &* (UInt64(fine) << FRACTION_TOP_SHIFT)) >> PRODUCT_SHIFT
      return UInt32(truncatingIfNeeded: (sample.pitch &* between) >> PRODUCT_SHIFT)
   }

   private static func factor(_ key: Int) -> UInt64
   {
      return OCTAVE[key % KEYS_PER_OCTAVE] >> (OCTAVES_MAX - key / KEYS_PER_OCTAVE)
   }

   /// The register value of a tone at a key.
   private static func tone_frequency(_ kind: VoiceKind, _ key: Int, _ fine: Int) -> UInt32
   {
      if kind == .noise
      {
         return NOISE_KEYS[min(max(key - NOISE_KEY_MIN, 0), NOISE_KEYS.count - 1)]
      }

      let place = key - TONE_KEY_MIN
      let (key, fine) = place < 0 ? (0, 0) : place > TONE_KEY_MAX ? (TONE_KEY_MAX, BYTE_MASK) : (place, fine)
      let low = TONE_OCTAVE[key % KEYS_PER_OCTAVE] >> (key / KEYS_PER_OCTAVE)
      let high = TONE_OCTAVE[(key + 1) % KEYS_PER_OCTAVE] >> ((key + 1) / KEYS_PER_OCTAVE)
      return UInt32(truncatingIfNeeded: low + (fine * (high - low)) >> BYTE_BITS + TONE_FREQUENCY_BASE)
   }
}
