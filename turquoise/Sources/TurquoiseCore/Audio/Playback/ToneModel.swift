/// The console's four tone channels (two squares, a wave and noise) and its final mix, in whole numbers, as the engine
/// models them for computers (src/hal/common/apu_model).
struct ToneModel
{
   /// Sweep of the first square.
   static let NR10 = 0x00

   /// Its duty and length.
   static let NR11 = 0x02

   /// Its volume and envelope.
   static let NR12 = 0x03

   /// The low bits of its frequency.
   static let NR13 = 0x04

   /// The high ones, and its start.
   static let NR14 = 0x05

   /// Duty and length of the second square.
   static let NR21 = 0x08

   /// Its volume and envelope.
   static let NR22 = 0x09

   /// The low bits of its frequency.
   static let NR23 = 0x0C

   /// The high ones, and its start.
   static let NR24 = 0x0D

   /// The wave's switch and bank.
   static let NR30 = 0x10

   /// Its length.
   static let NR31 = 0x12

   /// Its volume.
   static let NR32 = 0x13

   /// The low bits of its frequency.
   static let NR33 = 0x14

   /// The high ones, and its start.
   static let NR34 = 0x15

   /// Length of the noise.
   static let NR41 = 0x18

   /// Its volume and envelope.
   static let NR42 = 0x19

   /// Its frequency and period.
   static let NR43 = 0x1C

   /// Its start.
   static let NR44 = 0x1D

   /// The volumes of the two sides.
   static let NR50 = 0x20

   /// Which channels go to which side.
   static let NR51 = 0x21

   private static let REGISTERS = 0x30
   private static let CHANNELS = 4
   private static let SIDES = 2
   private static let WAVE_CHANNEL = 2
   private static let NOISE_CHANNEL = 3
   private static let BOTH_SIDES_FULL = 0x77

   private static let TRIGGER = 0x80
   private static let LENGTH_ENABLE = 0x40
   private static let LENGTH_MASK = 0x3F
   private static let FREQUENCY_HIGH_MASK = 0x07
   private static let LENGTH_RANGE = 64
   private static let WAVE_LENGTH_RANGE = 256
   private static let DUTY_SHIFT = 6
   private static let VOLUME_MASK = 0xF8
   private static let VOLUME_SHIFT = 4
   private static let ENVELOPE_UP = 0x08
   private static let ENVELOPE_PERIOD = 0x07
   private static let LEVEL_MAX = 15
   private static let SWEEP_SHIFT_MASK = 0x07
   private static let SWEEP_DOWN = 0x08
   private static let SWEEP_TIME_SHIFT = 4
   private static let SWEEP_TIME_MASK = 0x07
   private static let SWEEP_TIME_ZERO = 8
   private static let FREQUENCY_RANGE = 2048
   private static let WAVE_ON = 0x80
   private static let WAVE_BANK_SHIFT = 6
   private static let WAVE_LOUD = 0x80
   private static let WAVE_LOUD_FACTOR = 3
   private static let WAVE_LOUD_SHIFT = 2
   private static let WAVE_VOLUME_SHIFT = 5
   private static let WAVE_VOLUME_MASK = 0x03
   private static let WAVE_BANKS = 2
   private static let WAVE_LEVELS = 32
   private static let NOISE_DIVISOR_MASK = 0x07
   private static let NOISE_NARROW = 0x08
   private static let NOISE_SHIFT_SHIFT = 4
   private static let NOISE_SHIFT_STOP = 14
   private static let NOISE_START = 0x7FFF
   private static let NOISE_TOP_BIT = 14
   private static let NOISE_NARROW_BIT = 6
   private static let SIDE_VOLUME_MASK = 0x07
   private static let LEFT_SHIFT = 4

   private static let FRAME_CYCLES = 280896
   private static let SEQUENCER_CYCLES = 32768
   private static let SEQUENCER_STEPS = 8
   private static let LENGTH_STEPS = 2
   private static let SWEEP_STEP_FIRST = 2
   private static let SWEEP_STEP_SECOND = 6
   private static let ENVELOPE_STEP = 7
   private static let SQUARE_CYCLES = 16
   private static let WAVE_CYCLES = 8
   private static let NOISE_HALF_CYCLES = 32
   private static let NOISE_CYCLES = 64
   private static let DUTY_STEPS = 8

   private static let TONE_GAIN = 2
   private static let STEREO_GAIN = 4
   private static let MONO_GAIN = 2
   private static let BIAS = 0x200
   private static let OUTPUT_MAX = 0x3FF
   private static let OUTPUT_CUT = 0x03
   private static let OUTPUT_SHIFT = 6
   private static let BYTE_BITS = 8

   /// The levels of a square over its eight steps, first bit first.
   private static let DUTIES = [0x01, 0x81, 0x87, 0x7E]

   /// Each channel's registers.
   private static let PLACES: [(length: Int, volume: Int, pitch: Int, control: Int)] = [
      (NR11, NR12, NR13, NR14), (NR21, NR22, NR23, NR24), (NR31, NR32, NR33, NR34), (NR41, NR42, NR43, NR44)]

   /// One tone channel.
   private struct Tone
   {
      var is_on = false
      var level = 0
      var envelope_timer = 0
      var length = 0
      var frequency = 0

      /// Its place in the duty or the wave.
      var position = 0

      /// Cycles until the next place.
      var timer = 0
   }

   private var registers = Array(repeating: 0, count: REGISTERS)
   private var waves = Array(repeating: 0, count: WAVE_LEVELS * WAVE_BANKS)
   private var tones = Array(repeating: Tone(), count: CHANNELS)
   private let is_stereo: Bool
   private var noise = NOISE_START
   private var sequencer_cycles = 0
   private var sequencer_step = 0
   private var sweep_frequency = 0
   private var sweep_timer = 0
   private var is_sweeping = false

   /// Starts with the registers as the engine sets them.
   /// - Parameter is_stereo: Whether the sides differ.
   init(is_stereo: Bool)
   {
      self.is_stereo = is_stereo

      for channel in 0..<ToneModel.CHANNELS where channel != ToneModel.WAVE_CHANNEL
      {
         write(ToneModel.PLACES[channel].volume, ToneModel.ENVELOPE_UP)
         write(ToneModel.PLACES[channel].control, ToneModel.TRIGGER)
      }

      write(ToneModel.NR50, ToneModel.BOTH_SIDES_FULL)
   }

   /// A register as it was last written.
   func read(_ register: Int) -> Int { registers[register] }

   /// Writes a register; it keeps the low eight bits.
   mutating func write(_ register: Int, _ value: Int)
   {
      let value = value & AudioFormat.BYTE_MAX
      registers[register] = value

      for (channel, place) in ToneModel.PLACES.enumerated()
      {
         let is_wave = channel == ToneModel.WAVE_CHANNEL

         if register == place.length
         {
            tones[channel].length = is_wave ? ToneModel.WAVE_LENGTH_RANGE - value
               : ToneModel.LENGTH_RANGE - value & ToneModel.LENGTH_MASK
         }
         else if register == place.volume && !is_wave && value & ToneModel.VOLUME_MASK == 0
         {
            tones[channel].is_on = false
         }
         else if register == place.pitch || register == place.control
         {
            tones[channel].frequency = frequency(channel)
         }

         if register == place.control && value & ToneModel.TRIGGER != 0
         {
            start(channel)
         }
      }

      if register == ToneModel.NR30 && value & ToneModel.WAVE_ON == 0
      {
         tones[ToneModel.WAVE_CHANNEL].is_on = false
      }
   }

   /// Loads a wave's levels into the bank that does not play.
   mutating func write_wave(_ levels: [Int])
   {
      let bank = (registers[ToneModel.NR30] >> ToneModel.WAVE_BANK_SHIFT) & 1 ^ 1
      let first = bank * ToneModel.WAVE_LEVELS

      for (index, level) in levels.prefix(ToneModel.WAVE_LEVELS).enumerated()
      {
         waves[first + index] = level
      }
   }

   /// Runs one frame.
   /// - Parameters:
   ///   - right: The mixed samples of the right side.
   ///   - left: Those of the left side.
   ///   - output: Gets the frame, left and right in turn.
   mutating func run(right: UnsafePointer<Int8>, left: UnsafePointer<Int8>,
                     output: UnsafeMutableBufferPointer<Int16>)
   {
      let samples = output.count / ToneModel.SIDES
      var done = 0

      for index in 0..<samples
      {
         done = run(to: index, of: samples, done)
         var (on_left, on_right) = (Int(left[index]), Int(right[index]))

         if is_stereo
         {
            on_left *= ToneModel.STEREO_GAIN
            on_right *= ToneModel.STEREO_GAIN
         }
         else
         {
            on_left = (on_left + on_right) * ToneModel.MONO_GAIN
            on_right = on_left
         }

         let (tones_left, tones_right) = tone_levels()
         output[index * ToneModel.SIDES] = ToneModel.level(on_left + tones_left)
         output[index * ToneModel.SIDES + 1] = ToneModel.level(on_right + tones_right)
      }
   }

   /// Runs one frame of the fine mix, in 16 bits.
   /// - Parameters:
   ///   - mixed: The mixed samples, right and left in turn.
   ///   - output: Gets the frame, left and right in turn.
   mutating func run_fine(_ mixed: UnsafePointer<Int16>, output: UnsafeMutableBufferPointer<Int16>)
   {
      let samples = output.count / ToneModel.SIDES
      var done = 0

      for index in 0..<samples
      {
         done = run(to: index, of: samples, done)
         let (right, left) = (Int(mixed[index * ToneModel.SIDES]), Int(mixed[index * ToneModel.SIDES + 1]))
         let both = (left >> 1) + (right >> 1)
         let (tones_left, tones_right) = tone_levels()
         let on_left = (is_stereo ? left : both) + (tones_left << ToneModel.OUTPUT_SHIFT)
         let on_right = (is_stereo ? right : both) + (tones_right << ToneModel.OUTPUT_SHIFT)
         output[index * ToneModel.SIDES] = Int16(clamping: on_left)
         output[index * ToneModel.SIDES + 1] = Int16(clamping: on_right)
      }
   }

   /// A sum as it leaves the console: the output has ten bits, of which it keeps eight.
   private static func level(_ sum: Int) -> Int16
   {
      let level = min(max(sum + BIAS, 0), OUTPUT_MAX) & ~OUTPUT_CUT
      return Int16(truncatingIfNeeded: (level - BIAS) << OUTPUT_SHIFT)
   }

   /// Runs the channels up to a sample of the frame. Gives the frame's cycles so far.
   private mutating func run(to sample: Int, of samples: Int, _ done: Int) -> Int
   {
      let until = (sample + 1) * ToneModel.FRAME_CYCLES / samples
      run(cycles: until - done)
      return until
   }

   private func frequency(_ channel: Int) -> Int
   {
      let place = ToneModel.PLACES[channel]
      let high = registers[place.control] & ToneModel.FREQUENCY_HIGH_MASK
      return registers[place.pitch] | (high << ToneModel.BYTE_BITS)
   }

   private mutating func start(_ channel: Int)
   {
      let envelope = registers[ToneModel.PLACES[channel].volume]
      let is_wave = channel == ToneModel.WAVE_CHANNEL
      tones[channel].is_on = is_wave ? registers[ToneModel.NR30] & ToneModel.WAVE_ON != 0
         : envelope & ToneModel.VOLUME_MASK != 0
      tones[channel].frequency = frequency(channel)
      tones[channel].timer = period(channel)

      if tones[channel].length == 0
      {
         tones[channel].length = is_wave ? ToneModel.WAVE_LENGTH_RANGE : ToneModel.LENGTH_RANGE
      }

      if is_wave
      {
         tones[channel].position = 0
         return
      }

      tones[channel].level = envelope >> ToneModel.VOLUME_SHIFT
      tones[channel].envelope_timer = envelope & ToneModel.ENVELOPE_PERIOD
      noise = channel == ToneModel.NOISE_CHANNEL ? ToneModel.NOISE_START : noise

      if channel == 0
      {
         let time = sweep_time
         sweep_frequency = tones[0].frequency
         sweep_timer = time != 0 ? time : ToneModel.SWEEP_TIME_ZERO
         is_sweeping = time != 0 || has_sweep
         tones[0].is_on = tones[0].is_on && (!has_sweep || swept < ToneModel.FREQUENCY_RANGE)
      }
   }

   private var sweep_time: Int
   {
      return (registers[ToneModel.NR10] >> ToneModel.SWEEP_TIME_SHIFT) & ToneModel.SWEEP_TIME_MASK
   }

   private var has_sweep: Bool { registers[ToneModel.NR10] & ToneModel.SWEEP_SHIFT_MASK != 0 }

   /// The frequency after the next step of the sweep.
   private var swept: Int
   {
      let change = sweep_frequency >> (registers[ToneModel.NR10] & ToneModel.SWEEP_SHIFT_MASK)
      return sweep_frequency + (registers[ToneModel.NR10] & ToneModel.SWEEP_DOWN != 0 ? -change : change)
   }

   /// Cycles between two places of a channel.
   private func period(_ channel: Int) -> Int
   {
      if channel == ToneModel.NOISE_CHANNEL
      {
         let register = registers[ToneModel.NR43]
         let divisor = register & ToneModel.NOISE_DIVISOR_MASK
         let cycles = divisor == 0 ? ToneModel.NOISE_HALF_CYCLES : divisor * ToneModel.NOISE_CYCLES
         return cycles << (register >> ToneModel.NOISE_SHIFT_SHIFT)
      }

      let cycles = channel == ToneModel.WAVE_CHANNEL ? ToneModel.WAVE_CYCLES : ToneModel.SQUARE_CYCLES
      return (ToneModel.FREQUENCY_RANGE - tones[channel].frequency) * cycles
   }

   private mutating func run(cycles: Int)
   {
      var left = cycles

      while left > 0
      {
         // Up to the next step of the sequencer, so that the channels change just then.
         let part = min(left, ToneModel.SEQUENCER_CYCLES - sequencer_cycles)

         for channel in 0..<ToneModel.NOISE_CHANNEL where tones[channel].is_on
         {
            tones[channel].timer -= part

            if tones[channel].timer <= 0
            {
               let period = period(channel)
               let steps = 1 - tones[channel].timer / period
               let places = channel == ToneModel.WAVE_CHANNEL ? ToneModel.WAVE_LEVELS : ToneModel.DUTY_STEPS
               tones[channel].timer += steps * period
               tones[channel].position = (tones[channel].position + steps) % places
            }
         }

         run_noise(part)
         left -= part
         sequencer_cycles += part

         if sequencer_cycles == ToneModel.SEQUENCER_CYCLES
         {
            sequencer_cycles = 0
            step_sequencer()
         }
      }
   }

   private mutating func run_noise(_ cycles: Int)
   {
      let register = registers[ToneModel.NR43]

      guard tones[ToneModel.NOISE_CHANNEL].is_on,
            register >> ToneModel.NOISE_SHIFT_SHIFT < ToneModel.NOISE_SHIFT_STOP else
      {
         return
      }

      var timer = tones[ToneModel.NOISE_CHANNEL].timer - cycles

      while timer <= 0
      {
         timer += period(ToneModel.NOISE_CHANNEL)
         let bit = (noise ^ (noise >> 1)) & 1
         noise = (noise >> 1) | (bit << ToneModel.NOISE_TOP_BIT)

         if register & ToneModel.NOISE_NARROW != 0
         {
            noise = noise & ~(1 << ToneModel.NOISE_NARROW_BIT) | (bit << ToneModel.NOISE_NARROW_BIT)
         }
      }

      tones[ToneModel.NOISE_CHANNEL].timer = timer
   }

   /// One of the 512 steps a second that count lengths, sweeps and envelopes.
   private mutating func step_sequencer()
   {
      let step = sequencer_step
      sequencer_step = (step + 1) % ToneModel.SEQUENCER_STEPS

      if step % ToneModel.LENGTH_STEPS == 0
      {
         step_lengths()
      }

      if step == ToneModel.SWEEP_STEP_FIRST || step == ToneModel.SWEEP_STEP_SECOND
      {
         step_sweep()
      }

      if step == ToneModel.ENVELOPE_STEP
      {
         step_envelopes()
      }
   }

   private mutating func step_lengths()
   {
      for (channel, place) in ToneModel.PLACES.enumerated()
         where registers[place.control] & ToneModel.LENGTH_ENABLE != 0 && tones[channel].length > 0
      {
         tones[channel].length -= 1
         tones[channel].is_on = tones[channel].is_on && tones[channel].length != 0
      }
   }

   private mutating func step_envelopes()
   {
      for (channel, place) in ToneModel.PLACES.enumerated() where channel != ToneModel.WAVE_CHANNEL
      {
         let envelope = registers[place.volume]
         let period = envelope & ToneModel.ENVELOPE_PERIOD

         if period == 0
         {
            continue
         }

         tones[channel].envelope_timer = max(tones[channel].envelope_timer - 1, 0)

         if tones[channel].envelope_timer == 0
         {
            let change = envelope & ToneModel.ENVELOPE_UP != 0 ? 1 : -1
            tones[channel].envelope_timer = period
            tones[channel].level = min(max(tones[channel].level + change, 0), ToneModel.LEVEL_MAX)
         }
      }
   }

   private mutating func step_sweep()
   {
      sweep_timer = max(sweep_timer - 1, 0)

      if sweep_timer > 0
      {
         return
      }

      let time = sweep_time
      sweep_timer = time != 0 ? time : ToneModel.SWEEP_TIME_ZERO

      if !is_sweeping || time == 0
      {
         return
      }

      if swept < ToneModel.FREQUENCY_RANGE && has_sweep
      {
         sweep_frequency = swept
         tones[0].frequency = sweep_frequency
      }

      tones[0].is_on = tones[0].is_on && swept < ToneModel.FREQUENCY_RANGE
   }

   /// What the tones add to each side, on the scale of the ten-bit output.
   private func tone_levels() -> (left: Int, right: Int)
   {
      let routing = registers[ToneModel.NR51]
      var (left, right) = (0, 0)

      for channel in 0..<ToneModel.CHANNELS where tones[channel].is_on
      {
         let level = level(of: channel)
         left += (routing >> (channel + ToneModel.LEFT_SHIFT)) & 1 != 0 ? level : 0
         right += (routing >> channel) & 1 != 0 ? level : 0
      }

      let volumes = registers[ToneModel.NR50]
      let left_volume = (volumes >> ToneModel.LEFT_SHIFT) & ToneModel.SIDE_VOLUME_MASK + 1
      let right_volume = volumes & ToneModel.SIDE_VOLUME_MASK + 1
      return (left * ToneModel.TONE_GAIN * left_volume, right * ToneModel.TONE_GAIN * right_volume)
   }

   private func level(of channel: Int) -> Int
   {
      let tone = tones[channel]

      if channel == ToneModel.NOISE_CHANNEL
      {
         return noise & 1 == 0 ? tone.level : 0
      }

      if channel != ToneModel.WAVE_CHANNEL
      {
         let duty = ToneModel.DUTIES[registers[ToneModel.PLACES[channel].length] >> ToneModel.DUTY_SHIFT]
         return (duty >> (ToneModel.DUTY_STEPS - 1 - tone.position)) & 1 != 0 ? tone.level : 0
      }

      let bank = (registers[ToneModel.NR30] >> ToneModel.WAVE_BANK_SHIFT) & 1
      let level = waves[bank * ToneModel.WAVE_LEVELS + tone.position]
      let volume = registers[ToneModel.NR32]

      if volume & ToneModel.WAVE_LOUD != 0
      {
         return (level * ToneModel.WAVE_LOUD_FACTOR) >> ToneModel.WAVE_LOUD_SHIFT
      }

      let code = (volume >> ToneModel.WAVE_VOLUME_SHIFT) & ToneModel.WAVE_VOLUME_MASK
      return code == 0 ? 0 : level >> (code - 1)
   }
}
