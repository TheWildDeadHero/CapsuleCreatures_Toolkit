/// The four tone channels: their envelopes, and the registers they write.
extension SoundCore
{
   /// The sides of the first tone channel; each further one has the next bits.
   static let TONE_PAN_BASE = 0x11

   /// Changes that a tone channel still has to write.
   static let TONE_VOLUME = 1
   static let TONE_PITCH = 2

   private static let TONE_LEVEL_MAX = 15
   private static let TONE_LEVEL_SHIFT = 4
   private static let TONE_SUSTAIN_FRAMES = 7
   private static let PAN_RIGHT = 0x0F
   private static let PAN_LEFT = 0xF0
   private static let ENVELOPE_FRAMES = 14
   private static let ENVELOPE_UP = 0x08
   private static let ENVELOPE_MASK = 0x0F
   private static let CONTROL_TRIGGER = 0x80
   private static let CONTROL_LENGTH = 0x40
   private static let DUTY_SHIFT = 6
   private static let NOISE_PERIOD_SHIFT = 3
   private static let NOISE_PERIOD_BIT = 0x08
   private static let SWEEP_DOWN = 0x08
   private static let WAVE_ON = 0x80
   private static let WAVE_BANK = 0x40
   private static let EVEN_STEP: UInt32 = 1
   private static let EVEN_MASK: UInt32 = 0x7FE

   /// The wave channel's volume register for each level.
   private static let WAVE_VOLUMES = [
      0, 0, 0x60, 0x60, 0x60, 0x60, 0x40, 0x40, 0x40, 0x40, 0x80, 0x80, 0x80, 0x80, 0x20, 0x20]

   /// The registers of each tone channel.
   private static let TONE_REGISTERS = [
      ToneRegisters(first: ToneModel.NR10, length: ToneModel.NR11, volume: ToneModel.NR12, pitch: ToneModel.NR13,
                    control: ToneModel.NR14),
      ToneRegisters(first: ToneModel.NR10, length: ToneModel.NR21, volume: ToneModel.NR22, pitch: ToneModel.NR23,
                    control: ToneModel.NR24),
      ToneRegisters(first: ToneModel.NR30, length: ToneModel.NR31, volume: ToneModel.NR32, pitch: ToneModel.NR33,
                    control: ToneModel.NR34),
      ToneRegisters(first: ToneModel.NR10, length: ToneModel.NR41, volume: ToneModel.NR42, pitch: ToneModel.NR43,
                    control: ToneModel.NR44)]

   /// What a tone's envelope does next.
   private enum ToneStep
   {
      /// The frame's step is done.
      case done

      /// It counts on.
      case counted

      /// The tone ends.
      case off
   }

   /// A tone channel's registers.
   private struct ToneRegisters
   {
      /// The sweep of the first square, or the wave's switch.
      let first: Int

      /// Its duty and length.
      let length: Int

      /// Its volume and envelope.
      let volume: Int

      /// The low bits of its frequency.
      let pitch: Int

      /// The high ones, and its start.
      let control: Int
   }

   /// Silences a tone channel.
   func stop_tone(_ kind: VoiceKind)
   {
      let registers = SoundCore.TONE_REGISTERS[kind.tone_channel]

      if kind == .wave
      {
         tones.write(registers.first, 0)
      }
      else
      {
         tones.write(registers.volume, SoundCore.ENVELOPE_UP)
         tones.write(registers.control, SoundCore.CONTROL_TRIGGER)
      }
   }

   /// One frame of the tone channels.
   func run_tones()
   {
      // The envelopes run at 64 steps a second, a little faster than the frames: each 15th frame has two.
      envelope_frame = envelope_frame == 0 ? SoundCore.ENVELOPE_FRAMES : envelope_frame - 1

      for channel in channels[SoundCore.TONES_FIRST...] where channel.is_on
      {
         run_tone(channel)
      }
   }

   private func run_tone(_ channel: Channel)
   {
      let registers = SoundCore.TONE_REGISTERS[channel.voice.kind.tone_channel]

      // The low bits of the envelope register: which way the hardware's own envelope goes, and how fast.
      var slope = tones.read(registers.volume)
      var step = run_envelope(channel, registers, &slope)

      if step == .counted && envelope_frame == 0
      {
         step = next_level(channel, &slope)
      }

      if step == .off
      {
         stop_tone(channel.voice.kind)
         channel.status = 0
         channel.changes = 0
         return
      }

      if channel.changes & SoundCore.TONE_PITCH != 0
      {
         write_pitch(channel, registers)
      }

      if channel.changes & SoundCore.TONE_VOLUME != 0
      {
         write_volume(channel, registers, slope)
      }

      channel.changes = 0
   }

   private func write_pitch(_ channel: Channel, _ registers: ToneRegisters)
   {
      let is_noise = channel.voice.kind == .noise

      if channel.voice.has_even_pitch && !is_noise
      {
         channel.frequency = (channel.frequency + SoundCore.EVEN_STEP) & SoundCore.EVEN_MASK
      }

      let frequency = Int(channel.frequency)
      let kept = is_noise ? tones.read(registers.pitch) & SoundCore.NOISE_PERIOD_BIT : 0
      tones.write(registers.pitch, kept | frequency)
      channel.control = channel.control & (SoundCore.CONTROL_TRIGGER | SoundCore.CONTROL_LENGTH)
         + (frequency >> SoundCore.BYTE_BITS) & SoundCore.BYTE_MASK
      tones.write(registers.control, channel.control)
   }

   private func write_volume(_ channel: Channel, _ registers: ToneRegisters, _ slope: Int)
   {
      tones.write(ToneModel.NR51, tones.read(ToneModel.NR51) & ~channel.pan_mask | channel.pan)

      if channel.voice.kind != .wave
      {
         let level = channel.envelope << SoundCore.TONE_LEVEL_SHIFT
         tones.write(registers.volume, slope & SoundCore.ENVELOPE_MASK + level)
         tones.write(registers.control, channel.control | SoundCore.CONTROL_TRIGGER)

         if channel.voice.kind == .square_sweep && tones.read(registers.first) & SoundCore.SWEEP_DOWN == 0
         {
            tones.write(registers.control, channel.control | SoundCore.CONTROL_TRIGGER)
         }

         return
      }

      // A song can set a higher sustain than a tone has levels; only the low bits count then.
      tones.write(registers.volume, SoundCore.WAVE_VOLUMES[channel.envelope & SoundCore.TONE_LEVEL_MAX])

      if channel.control & SoundCore.CONTROL_TRIGGER != 0
      {
         tones.write(registers.first, SoundCore.WAVE_ON)
         tones.write(registers.control, channel.control)
         channel.control &= ~SoundCore.CONTROL_TRIGGER
      }
   }

   /// Starts, releases or goes on with a tone's envelope.
   private func run_envelope(_ channel: Channel, _ registers: ToneRegisters, _ slope: inout Int) -> ToneStep
   {
      let is_stopping = channel.status & SoundCore.CHANNEL_STOP != 0

      if channel.status & SoundCore.CHANNEL_START != 0
      {
         return is_stopping ? .off : start_tone(channel, registers, &slope)
      }

      if channel.status & SoundCore.CHANNEL_ECHO != 0
      {
         channel.echo_length = (channel.echo_length - 1) & SoundCore.BYTE_MASK
         return SoundCore.signed(channel.echo_length) <= 0 ? .off : .done
      }

      if is_stopping && channel.status & SoundCore.CHANNEL_PHASE != 0
      {
         channel.status &= ~SoundCore.CHANNEL_PHASE
         channel.counter = channel.release

         if channel.release == 0
         {
            return SoundCore.start_echo(channel, &slope)
         }

         channel.changes |= SoundCore.TONE_VOLUME
         slope = channel.release
         return SoundCore.count(channel)
      }

      return next_level(channel, &slope)
   }

   private func start_tone(_ channel: Channel, _ registers: ToneRegisters, _ slope: inout Int) -> ToneStep
   {
      let voice = channel.voice
      channel.status = SoundCore.PHASE_ATTACK
      channel.changes = SoundCore.TONE_VOLUME | SoundCore.TONE_PITCH
      set_goal(channel)
      channel.control = channel.length != 0 ? SoundCore.CONTROL_LENGTH : 0

      if voice.kind == .wave
      {
         if let wave = voice.wave, wave !== channel.loaded_wave
         {
            tones.write(registers.first, SoundCore.WAVE_BANK)
            tones.write_wave(wave.levels)
            channel.loaded_wave = wave
         }

         tones.write(registers.first, 0)
         tones.write(registers.length, channel.length)
         channel.control |= SoundCore.CONTROL_TRIGGER
      }
      else
      {
         slope = channel.attack + SoundCore.ENVELOPE_UP
         start_square_or_noise(channel, registers)
      }

      channel.counter = channel.attack

      if channel.attack == 0
      {
         return SoundCore.start_decay(channel, &slope)
      }

      channel.envelope = 0
      return SoundCore.count(channel)
   }

   private func start_square_or_noise(_ channel: Channel, _ registers: ToneRegisters)
   {
      let voice = channel.voice

      if voice.kind == .noise
      {
         tones.write(registers.length, channel.length)
         tones.write(registers.pitch, voice.shape << SoundCore.NOISE_PERIOD_SHIFT)
         return
      }

      if voice.kind == .square_sweep
      {
         tones.write(registers.first, channel.sweep)
      }

      tones.write(registers.length, voice.shape << SoundCore.DUTY_SHIFT + channel.length)
   }

   private static func count(_ channel: Channel) -> ToneStep
   {
      channel.counter = (channel.counter - 1) & BYTE_MASK
      return .counted
   }

   /// Counts on, or takes the envelope to its next level.
   private func next_level(_ channel: Channel, _ slope: inout Int) -> ToneStep
   {
      if channel.counter != 0
      {
         return SoundCore.count(channel)
      }

      channel.changes |= channel.voice.kind == .wave ? SoundCore.TONE_VOLUME : 0
      set_goal(channel)

      switch channel.status & SoundCore.CHANNEL_PHASE
      {
         case SoundCore.PHASE_RELEASE:
            channel.envelope = (channel.envelope - 1) & SoundCore.BYTE_MASK

            if SoundCore.signed(channel.envelope) <= 0
            {
               return SoundCore.start_echo(channel, &slope)
            }

            channel.counter = channel.release

         case SoundCore.PHASE_SUSTAIN:
            channel.envelope = channel.sustain_goal
            channel.counter = SoundCore.TONE_SUSTAIN_FRAMES

         case SoundCore.PHASE_DECAY:
            channel.envelope = (channel.envelope - 1) & SoundCore.BYTE_MASK

            if SoundCore.signed(channel.envelope) <= SoundCore.signed(channel.sustain_goal)
            {
               return SoundCore.start_sustain(channel, &slope)
            }

            channel.counter = channel.decay

         default:
            channel.envelope = (channel.envelope + 1) & SoundCore.BYTE_MASK

            if channel.envelope >= channel.goal
            {
               return SoundCore.start_decay(channel, &slope)
            }

            channel.counter = channel.attack
      }

      return SoundCore.count(channel)
   }

   private static func start_decay(_ channel: Channel, _ slope: inout Int) -> ToneStep
   {
      channel.status -= 1
      channel.counter = channel.decay

      if channel.counter == 0
      {
         return start_sustain(channel, &slope)
      }

      channel.changes |= TONE_VOLUME
      channel.envelope = channel.goal
      slope = channel.decay
      return count(channel)
   }

   private static func start_sustain(_ channel: Channel, _ slope: inout Int) -> ToneStep
   {
      if channel.sustain == 0
      {
         channel.status &= ~CHANNEL_PHASE
         return start_echo(channel, &slope)
      }

      channel.status -= 1
      channel.changes |= TONE_VOLUME
      slope = ENVELOPE_UP
      channel.envelope = channel.sustain_goal
      channel.counter = TONE_SUSTAIN_FRAMES
      return count(channel)
   }

   /// The quiet rest of a note, or its end.
   private static func start_echo(_ channel: Channel, _ slope: inout Int) -> ToneStep
   {
      channel.envelope = ((channel.goal * channel.echo_volume + BYTE_MASK) >> BYTE_BITS) & BYTE_MASK

      if channel.envelope == 0
      {
         return .off
      }

      channel.status |= CHANNEL_ECHO
      channel.changes |= TONE_VOLUME
      slope = ENVELOPE_UP
      return .done
   }

   /// A tone's level and sides. A tone is only ever on one side, on the other, or on both.
   private func set_goal(_ channel: Channel)
   {
      let (right, left) = (channel.right, channel.left)
      let is_right = !is_mono && right >= left && right / SoundCore.TWICE >= left
      let is_left = !is_mono && right < left && left / SoundCore.TWICE >= right
      let sides = is_right ? SoundCore.PAN_RIGHT : is_left ? SoundCore.PAN_LEFT : SoundCore.BYTE_MASK
      channel.goal = ((left + right) & SoundCore.BYTE_MASK) >> SoundCore.TONE_LEVEL_SHIFT
      channel.pan = sides & channel.pan_mask
      channel.sustain_goal = (channel.goal * channel.sustain + SoundCore.TONE_LEVEL_MAX)
         >> SoundCore.TONE_LEVEL_SHIFT
   }
}
