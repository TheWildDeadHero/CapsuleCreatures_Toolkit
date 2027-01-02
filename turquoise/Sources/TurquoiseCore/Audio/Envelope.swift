/// How loud a voice is in each frame of a note, to draw it.
public struct Envelope: Equatable
{
   /// Frames shown after a note ends, at most.
   public static let TAIL = 240

   private static let SAMPLE_FULL = 255
   private static let SAMPLE_SHIFT = 8
   private static let TONE_FULL = 15
   private static let TONE_SHIFT = 4

   private enum Phase
   {
      case attack
      case decay
      case sustain
      case release
   }

   /// The level in each frame.
   public let levels: [Int]

   /// The highest level there can be.
   public let full: Int

   /// A voice's envelope.
   /// - Parameters:
   ///   - voice: A sample or a tone.
   ///   - held: Frames until the note ends.
   ///
   /// The sound engine keeps each value in a byte, so a wrong one of a manifest counts as the nearest that fits.
   public init(_ voice: JsonObject, held: Int)
   {
      func value(_ field: String) -> Int
      {
         var number = voice[field].counted ?? 0

         if case .double(let fraction) = voice[field]
         {
            number = Int(exactly: fraction.rounded(.towardZero)) ?? 0
         }

         return min(max(number, 0), AudioFormat.BYTE_MAX)
      }

      let is_tone = voice.text("kind").map(AudioFormat.TONE_KINDS.contains) ?? false
      let levels = is_tone ? Envelope.tone : Envelope.sample
      self.levels = levels(value("attack"), value("decay"), value("sustain"), value("release"), held)
      full = is_tone ? Envelope.TONE_FULL : Envelope.SAMPLE_FULL
   }

   /// Of a sample: the attack is added in each frame, decay and release are factors in 256ths.
   public static func sample(_ attack: Int, _ decay: Int, _ sustain: Int, _ release: Int, held: Int) -> [Int]
   {
      var level = min(attack, SAMPLE_FULL)
      var phase = attack >= SAMPLE_FULL ? Phase.decay : .attack
      var levels = [level]

      for frame in 1..<max(held + TAIL, 1)
      {
         if frame >= held
         {
            level = (level * release) >> SAMPLE_SHIFT
         }
         else if phase == .attack
         {
            level = min(level + attack, SAMPLE_FULL)
            phase = level >= SAMPLE_FULL ? .decay : phase
         }
         else if phase == .decay
         {
            level = (level * decay) >> SAMPLE_SHIFT

            if level <= sustain
            {
               (level, phase) = (sustain, .sustain)
            }
         }

         levels.append(level)

         if level == 0
         {
            break
         }
      }

      return levels
   }

   /// Of a tone: one level up or down each time as many frames have passed as the value says.
   public static func tone(_ attack: Int, _ decay: Int, _ sustain: Int, _ release: Int, held: Int) -> [Int]
   {
      let kept = (TONE_FULL * sustain + TONE_FULL) >> TONE_SHIFT
      var level = attack > 0 ? 0 : TONE_FULL
      var phase = attack > 0 ? Phase.attack : .decay
      var counter = attack

      if phase == .decay && decay == 0
      {
         (level, phase) = (kept, .sustain)
      }

      var levels = [level]

      for frame in 1..<max(held + TAIL, 1)
      {
         if frame >= held
         {
            counter = phase == .release ? counter - 1 : release - 1
            phase = .release

            if release == 0
            {
               level = 0
            }
            else if counter <= 0
            {
               (level, counter) = (max(level - 1, 0), release)
            }

            levels.append(level)

            if level == 0
            {
               break
            }

            continue
         }

         if phase == .attack || phase == .decay
         {
            counter -= 1

            if counter <= 0
            {
               step(&level, &phase, &counter, kept: kept, attack: attack, decay: decay)
            }
         }

         levels.append(level)
      }

      return levels
   }

   /// Goes one level up or down.
   private static func step(_ level: inout Int, _ phase: inout Phase, _ counter: inout Int, kept: Int, attack: Int,
                            decay: Int)
   {
      if phase == .attack
      {
         level += 1
         counter = attack

         if level >= TONE_FULL
         {
            counter = decay
            (level, phase) = decay == 0 ? (kept, .sustain) : (TONE_FULL, .decay)
         }
      }
      else
      {
         level -= 1
         counter = decay

         if level <= kept
         {
            (level, phase) = (kept, .sustain)
         }
      }
   }
}
