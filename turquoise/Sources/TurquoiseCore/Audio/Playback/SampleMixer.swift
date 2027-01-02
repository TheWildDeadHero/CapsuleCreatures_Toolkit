/// The channels for samples: their envelopes, and the mix into a ring that plays one frame later. Its buffers are made
/// once; mixing a frame allocates nothing.
final class SampleMixer
{
   /// How many times the samples the fine mix has.
   static let FINE_FACTOR = 4

   /// The output's sides.
   static let SIDES = 2

   private static let RING_BYTES = 1584
   private static let CPU_CLOCK = 16_777_216
   private static let FRAME_RATE_SCALED = 597_275
   private static let RATE_HALF = 5000
   private static let RATE_DIVISOR = 10000
   private static let FRACTION_BITS = 23
   private static let FRACTION_MASK: UInt32 = 1 << FRACTION_BITS - 1
   private static let STEP_ONE: UInt32 = 1 << FRACTION_BITS

   /// What the core takes away from a fraction after a step: seven bits, so a very high one stays.
   private static let FRACTION_CLEAR: UInt32 = 0x3F80_0000

   private static let FINE_FRACTION_BITS = FRACTION_BITS + 2
   private static let FINE_FRACTION_MASK: UInt32 = 1 << FINE_FRACTION_BITS - 1
   private static let REVERB_SHIFT = 9
   private static let REVERB_ROUND = 0x80
   private static let MASTER_SHIFT = 4
   private static let BYTE_BITS = 8

   private static let SAMPLES_PER_FRAME = [96, 132, 176, 224, 264, 304, 352, 448, 528, 608, 672, 704]

   /// Where a channel is in its sample.
   private struct Place
   {
      var position: Int
      var count: Int
      let direction: Int

      /// The length of its loop, or 0.
      let loop: Int
      let loop_start: Int

      init(_ channel: SoundCore.Channel, _ sample: PlayedSample)
      {
         let is_looped = channel.status & SoundCore.CHANNEL_LOOP != 0 && !channel.voice.is_reversed
         position = channel.position
         count = channel.count
         direction = channel.voice.is_reversed ? -1 : 1
         loop = is_looped ? sample.length - sample.loop_start : 0
         loop_start = sample.loop_start
      }

      /// Goes on in the sample. False when it ends there.
      @inline(__always)
      mutating func advance(_ steps: Int) -> Bool
      {
         count -= steps

         if count > 0
         {
            position += direction * steps
            return true
         }

         if loop == 0
         {
            return false
         }

         let over = -count % loop
         count = loop - over
         position = loop_start + over
         return true
      }
   }

   /// The strength of the reverb.
   var reverb = 0

   /// Samples of one frame and side in the output.
   let output_samples: Int

   /// Samples a second in the output.
   let output_rate: Int

   private let is_fine: Bool
   private let loudness: Int
   private let frame_samples: Int

   /// Frames the ring holds.
   private let segments: Int
   private let divider: UInt32
   private var segments_left = 0
   private var read_position = 0
   private let ring_right: UnsafeMutablePointer<Int8>
   private let ring_left: UnsafeMutablePointer<Int8>

   /// The fine mix of the frame.
   private let fine_right: UnsafeMutablePointer<Int>
   private let fine_left: UnsafeMutablePointer<Int>

   /// The fine mix of each segment, right and left in turn, for the reverb.
   private let history: UnsafeMutablePointer<Int16>

   init(rate_index: Int, master_volume: Int, is_fine: Bool)
   {
      let factor = is_fine ? SampleMixer.FINE_FACTOR : 1
      frame_samples = SampleMixer.SAMPLES_PER_FRAME[rate_index]
      segments = SampleMixer.RING_BYTES / frame_samples
      let rate = (SampleMixer.FRAME_RATE_SCALED * frame_samples + SampleMixer.RATE_HALF) / SampleMixer.RATE_DIVISOR
      divider = UInt32((SampleMixer.CPU_CLOCK / rate + 1) >> 1)
      output_samples = frame_samples * factor
      output_rate = rate * factor
      loudness = master_volume + 1
      self.is_fine = is_fine
      ring_right = .allocate(capacity: SampleMixer.RING_BYTES)
      ring_left = .allocate(capacity: SampleMixer.RING_BYTES)
      fine_right = .allocate(capacity: output_samples)
      fine_left = .allocate(capacity: output_samples)
      history = .allocate(capacity: segments * output_samples * SampleMixer.SIDES)
      ring_right.initialize(repeating: 0, count: SampleMixer.RING_BYTES)
      ring_left.initialize(repeating: 0, count: SampleMixer.RING_BYTES)
      fine_right.initialize(repeating: 0, count: output_samples)
      fine_left.initialize(repeating: 0, count: output_samples)
      history.initialize(repeating: 0, count: segments * output_samples * SampleMixer.SIDES)
   }

   deinit
   {
      ring_right.deallocate()
      ring_left.deallocate()
      fine_right.deallocate()
      fine_left.deallocate()
      history.deallocate()
   }

   /// Goes to the next part of the ring. The output starts over at its beginning each time it has played every one.
   func next_segment()
   {
      segments_left -= 1

      if segments_left <= 0
      {
         segments_left = segments
         read_position = 0
      }
   }

   /// Mixes a frame of the channels.
   func mix(_ channels: ArraySlice<SoundCore.Channel>)
   {
      let next = segment + 1 == segments ? 0 : segment + 1
      let (right, left) = (ring_right + segment * frame_samples, ring_left + segment * frame_samples)
      begin(right, left, later: next * frame_samples)

      if is_fine
      {
         begin_fine(next)
      }

      for channel in channels where channel.is_on
      {
         guard let sample = channel.voice.sample, run_envelope(channel, sample) else
         {
            continue
         }

         if channel.voice.is_reversed || sample.is_compressed
         {
            channel.status |= SoundCore.CHANNEL_DECODER
         }

         sample.levels.withUnsafeBufferPointer { levels in
            // The levels start one after the byte that comes before them.
            let levels = levels.baseAddress! + 1

            if is_fine
            {
               mix_fine(channel, sample, levels)
            }

            mix(channel, sample, levels, right, left)
         }
      }

      if is_fine
      {
         end_fine()
      }
   }

   /// Plays one frame: the tones with the ring, or with the fine mix.
   func play_out(_ tones: inout ToneModel, _ output: UnsafeMutableBufferPointer<Int16>)
   {
      if is_fine
      {
         tones.run_fine(history + segment * output_samples * SampleMixer.SIDES, output: output)
      }
      else
      {
         tones.run(right: ring_right + read_position, left: ring_left + read_position, output: output)
      }

      read_position += frame_samples
   }

   /// The part of the ring that is mixed now.
   private var segment: Int { segments_left <= 1 ? 0 : segments - (segments_left - 1) }

   /// Starts the frame with the reverb of what the ring still holds.
   private func begin(_ right: UnsafeMutablePointer<Int8>, _ left: UnsafeMutablePointer<Int8>, later: Int)
   {
      for index in 0..<frame_samples
      {
         let sum = Int(right[index]) + Int(left[index]) + Int(ring_right[later + index]) + Int(ring_left[later + index])
         var echo = (sum * reverb) >> SampleMixer.REVERB_SHIFT
         echo += echo & SampleMixer.REVERB_ROUND != 0 ? 1 : 0
         right[index] = Int8(truncatingIfNeeded: echo)
         left[index] = right[index]
      }
   }

   /// One frame of a sample's envelope. False when it is over.
   private func run_envelope(_ channel: SoundCore.Channel, _ sample: PlayedSample) -> Bool
   {
      let phase = channel.status & SoundCore.CHANNEL_PHASE
      var level = channel.envelope

      if channel.status & SoundCore.CHANNEL_START != 0
      {
         if channel.status & SoundCore.CHANNEL_STOP != 0 || channel.count >= sample.length
         {
            channel.status = 0
            return false
         }

         let offset = channel.count
         channel.position = channel.voice.is_reversed ? sample.length - offset - 1 : offset
         channel.count = sample.length - offset
         channel.fraction = 0
         channel.status = SoundCore.PHASE_ATTACK | (sample.is_looped ? SoundCore.CHANNEL_LOOP : 0)
         level = SampleMixer.attack(channel, 0)
      }
      else if channel.status & SoundCore.CHANNEL_ECHO != 0
      {
         let is_over = channel.echo_length <= 1
         channel.echo_length = (channel.echo_length - 1) & SoundCore.BYTE_MASK
         channel.status = is_over ? 0 : channel.status
      }
      else if channel.status & SoundCore.CHANNEL_STOP != 0
      {
         level = (level * channel.release) >> SampleMixer.BYTE_BITS

         if level <= channel.echo_volume
         {
            level = SampleMixer.start_echo(channel)
         }
      }
      else if phase == SoundCore.PHASE_DECAY
      {
         level = (level * channel.decay) >> SampleMixer.BYTE_BITS

         if level <= channel.sustain && channel.sustain != 0
         {
            level = channel.sustain
            channel.status -= 1
         }
         else if level <= channel.sustain
         {
            level = SampleMixer.start_echo(channel)
         }
      }
      else if phase == SoundCore.PHASE_ATTACK
      {
         level = SampleMixer.attack(channel, level)
      }

      if channel.status == 0
      {
         return false
      }

      channel.envelope = level
      let loudness = (loudness * level) >> SampleMixer.MASTER_SHIFT
      channel.envelope_right = (channel.right * loudness) >> SampleMixer.BYTE_BITS
      channel.envelope_left = (channel.left * loudness) >> SampleMixer.BYTE_BITS
      return true
   }

   private static func attack(_ channel: SoundCore.Channel, _ level: Int) -> Int
   {
      let level = level + channel.attack

      if level < SoundCore.LEVEL_MAX
      {
         return level
      }

      channel.status -= 1
      return SoundCore.LEVEL_MAX
   }

   /// The quiet rest of a note, or its end. Gives its level.
   private static func start_echo(_ channel: SoundCore.Channel) -> Int
   {
      channel.status = channel.echo_volume == 0 ? 0 : channel.status | SoundCore.CHANNEL_ECHO
      return channel.echo_volume
   }

   private func step(of channel: SoundCore.Channel) -> UInt32
   {
      return channel.voice.is_fixed_rate ? SampleMixer.STEP_ONE : divider &* channel.frequency
   }

   /// Mixes a channel's frame; between two of its levels it takes a straight line.
   private func mix(_ channel: SoundCore.Channel, _ sample: PlayedSample, _ levels: UnsafePointer<Int8>,
                    _ right: UnsafeMutablePointer<Int8>, _ left: UnsafeMutablePointer<Int8>)
   {
      let step = step(of: channel)
      let (envelope_right, envelope_left) = (Int32(channel.envelope_right), Int32(channel.envelope_left))
      var place = Place(channel, sample)
      var fraction = channel.fraction
      var level = Int32(levels[place.position])
      var change = Int32(levels[place.position + place.direction]) - level

      for index in 0..<frame_samples
      {
         let part = Int32(bitPattern: fraction &* UInt32(bitPattern: change)) >> SampleMixer.FRACTION_BITS
         let value = level + part
         right[index] &+= Int8(truncatingIfNeeded: (envelope_right &* value) >> SampleMixer.BYTE_BITS)
         left[index] &+= Int8(truncatingIfNeeded: (envelope_left &* value) >> SampleMixer.BYTE_BITS)
         fraction &+= step
         let steps = Int(fraction >> SampleMixer.FRACTION_BITS)

         if steps == 0
         {
            continue
         }

         fraction &= ~SampleMixer.FRACTION_CLEAR

         if !place.advance(steps)
         {
            channel.status = 0
            return
         }

         level = Int32(levels[place.position])
         change = Int32(levels[place.position + place.direction]) - level
      }

      channel.fraction = fraction
      channel.position = place.position
      channel.count = place.count
   }

   private func begin_fine(_ next: Int)
   {
      let now = history + segment * output_samples * SampleMixer.SIDES
      let later = history + next * output_samples * SampleMixer.SIDES

      for index in 0..<output_samples
      {
         let (right, left) = (index * SampleMixer.SIDES, index * SampleMixer.SIDES + 1)
         let sum = Int(now[right]) + Int(now[left]) + Int(later[right]) + Int(later[left])
         fine_right[index] = (sum * reverb) >> SampleMixer.REVERB_SHIFT
         fine_left[index] = fine_right[index]
      }
   }

   /// Mixes a channel's frame with four times the samples; the channel stays where it is.
   private func mix_fine(_ channel: SoundCore.Channel, _ sample: PlayedSample, _ levels: UnsafePointer<Int8>)
   {
      let step = step(of: channel)
      let fine_shift = SampleMixer.FINE_FRACTION_BITS - SampleMixer.BYTE_BITS
      let (envelope_right, envelope_left) = (channel.envelope_right, channel.envelope_left)
      var place = Place(channel, sample)
      var fraction = channel.fraction & SampleMixer.FRACTION_MASK
      fraction <<= UInt32(SampleMixer.FINE_FRACTION_BITS - SampleMixer.FRACTION_BITS)
      var level = Int(levels[place.position])
      var change = Int(levels[place.position + place.direction]) - level

      for index in 0..<output_samples
      {
         let value = level << SampleMixer.BYTE_BITS + (Int(fraction) * change) >> fine_shift
         fine_right[index] += (envelope_right * value) >> SampleMixer.BYTE_BITS
         fine_left[index] += (envelope_left * value) >> SampleMixer.BYTE_BITS
         fraction &+= step
         let steps = Int(fraction >> SampleMixer.FINE_FRACTION_BITS)

         if steps == 0
         {
            continue
         }

         fraction &= SampleMixer.FINE_FRACTION_MASK

         if !place.advance(steps)
         {
            return
         }

         level = Int(levels[place.position])
         change = Int(levels[place.position + place.direction]) - level
      }
   }

   private func end_fine()
   {
      let kept = history + segment * output_samples * SampleMixer.SIDES

      for index in 0..<output_samples
      {
         kept[index * SampleMixer.SIDES] = Int16(clamping: fine_right[index])
         kept[index * SampleMixer.SIDES + 1] = Int16(clamping: fine_left[index])
      }
   }
}
