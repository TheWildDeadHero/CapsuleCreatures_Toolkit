/// The engine's compressed samples (the engine's tools/audio/dpcm.py). A block of 64 samples takes 33 bytes: the first
/// sample as it is, then a nibble for each step to the next one. The low nibble of byte 1 is the step to sample 1;
/// every later byte holds two steps, the high nibble first.
public enum DpcmCode
{
   /// Samples in a block.
   public static let BLOCK_SAMPLES = 64

   /// Bytes of a whole block.
   public static let BLOCK_BYTES = 33

   /// The lowest and the highest level.
   public static let LEVEL_MIN = -128
   public static let LEVEL_MAX = 127

   /// How many samples the search may look ahead.
   public static let LOOKAHEADS = 1...8

   /// The samples it looks ahead when nothing is said.
   public static let LOOKAHEAD_DEFAULT = 3

   private static let LEVELS = LEVEL_MAX - LEVEL_MIN + 1

   /// A value of 1 is this level, before rounding down.
   private static let SCALE = 128.0

   private static let NIBBLE_BITS = 4
   private static let NIBBLE_MASK: UInt8 = 0xF
   private static let STEPS_PER_BYTE = 2

   /// More than any sum of squared errors.
   private static let NO_ERROR = 1 << 62

   /// The step of each nibble.
   private static let STEPS = [0, 1, 4, 9, 16, 25, 36, 49, -64, -49, -36, -25, -16, -9, -4, -1]

   /// The nibble for every pair of a level and the next sample, for a search one sample deep.
   private static let single_choices: [UInt8] = STEPS.withUnsafeBufferPointer { steps in
      (LEVEL_MIN...LEVEL_MAX).flatMap { previous in
         (LEVEL_MIN...LEVEL_MAX).map { sample in
            withUnsafePointer(to: sample) {
               UInt8(search(UnsafeBufferPointer(start: $0, count: 1), from: previous, steps).nibble)
            }
         }
      }
   }

   /// A value from -1 to 1 as a level.
   public static func quantize(_ value: Double) throws -> Int
   {
      if value.isNaN
      {
         throw AudioFormatError("a sample is not a number")
      }

      let level = (value * SCALE).rounded(.down)
      return Int(min(max(level, Double(LEVEL_MIN)), Double(LEVEL_MAX)))
   }

   /// Compresses levels.
   /// - Parameters:
   ///   - levels: The samples, -128 to 127.
   ///   - lookahead: How many samples the search looks at, 1 to 8.
   ///   - is_padded: Whether the last block is filled up with silence.
   public static func encode(_ levels: [Int], lookahead: Int = LOOKAHEAD_DEFAULT, is_padded: Bool = true) -> [UInt8]
   {
      let depth = min(max(lookahead, LOOKAHEADS.lowerBound), LOOKAHEADS.upperBound)
      var bytes: [UInt8] = []

      for start in stride(from: 0, to: levels.count, by: BLOCK_SAMPLES)
      {
         // Silence follows the end; the search reads it too.
         let present = levels[start..<min(start + BLOCK_SAMPLES, levels.count)]
         let block = present + Array(repeating: 0, count: BLOCK_SAMPLES - present.count)
         encode_block(Array(block), limit: is_padded ? BLOCK_SAMPLES : present.count, depth: depth, &bytes)
      }

      return bytes
   }

   /// The levels of compressed samples.
   /// - Parameters:
   ///   - data: The bytes, from the start of a block.
   ///   - count: How many samples to read.
   public static func decode(_ data: [UInt8], count: Int) throws -> [Int]
   {
      var levels: [Int] = []
      levels.reserveCapacity(min(max(count, 0), data.count * STEPS_PER_BYTE))
      var level: Int8 = 0

      for index in 0..<max(count, 0)
      {
         let position = index % BLOCK_SAMPLES
         let at = index / BLOCK_SAMPLES * BLOCK_BYTES + (position == 0 ? 0 : 1 + position / STEPS_PER_BYTE)

         guard at < data.count else
         {
            throw AudioFormatError("DPCM data ends before sample \(index)")
         }

         if position == 0
         {
            level = Int8(bitPattern: data[at])
         }
         else
         {
            let nibble = position % STEPS_PER_BYTE == 0 ? data[at] >> NIBBLE_BITS : data[at] & NIBBLE_MASK

            // The sum wraps around in 8 bits, as in the engine.
            level = level &+ Int8(STEPS[Int(nibble)])
         }

         levels.append(Int(level))
      }

      return levels
   }

   private static func encode_block(_ block: [Int], limit: Int, depth: Int, _ bytes: inout [UInt8])
   {
      var level = block[0]
      var position = 1
      var high: UInt8 = 0
      bytes.append(UInt8(truncatingIfNeeded: level))

      block.withUnsafeBufferPointer { block in
         STEPS.withUnsafeBufferPointer { steps in

            // Takes the step to the next sample.
            func next() -> UInt8
            {
               let count = min(depth, BLOCK_SAMPLES - position)
               let window = UnsafeBufferPointer(rebasing: block[position..<position + count])
               let nibble = depth == 1 ? Int(single_choices[choice_place(level, block[position])])
                  : search(window, from: level, steps).nibble
               level += steps[nibble]
               position += 1
               return UInt8(nibble)
            }

            while position < limit
            {
               // A low nibble completes the byte; a high one waits for it, and is dropped when nothing follows.
               bytes.append(high | next())

               if position < limit
               {
                  high = next() << NIBBLE_BITS
               }
            }
         }
      }
   }

   private static func choice_place(_ level: Int, _ sample: Int) -> Int
   {
      return (level - LEVEL_MIN) * LEVELS + sample - LEVEL_MIN
   }

   /// The step whose squared error, with the best of what follows it, is smallest; the first one of equals. A step out
   /// of the range of levels is never taken.
   private static func search(_ window: UnsafeBufferPointer<Int>, from previous: Int,
                              _ steps: UnsafeBufferPointer<Int>) -> (error: Int, nibble: Int)
   {
      guard let wanted = window.first else
      {
         return (0, 0)
      }

      let rest = UnsafeBufferPointer(rebasing: window.dropFirst())
      var best = NO_ERROR
      var chosen = steps.count

      for nibble in steps.indices
      {
         let level = previous + steps[nibble]
         let error = (wanted - level) * (wanted - level)

         // The rest of the window can only add to the error.
         if error >= best
         {
            continue
         }

         let total = error + search(rest, from: level, steps).error

         if total < best && level >= LEVEL_MIN && level <= LEVEL_MAX
         {
            best = total
            chosen = nibble
         }
      }

      return (best, chosen)
   }
}
