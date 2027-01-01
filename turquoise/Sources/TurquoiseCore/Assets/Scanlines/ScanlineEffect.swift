/// The screen and the sine an effect on the screen's lines works with, as the engine's headers have them.
struct ScanlineRules
{
   private static let HEADER = "capsule/hal/video.h"

   /// The engine's sample turns its sines into 256ths.
   private static let SINE_SHIFT = 6

   let width: Int
   let height: Int
   let most_weight: Int

   /// How far the left edge of a window and the second weight are moved up in an entry.
   let upper_shift: Int

   /// A turn in 256 steps.
   let sine: [Int]

   init(_ engine: String) throws
   {
      func constant(_ name: String, _ missing: Int) -> Int
      {
         return EngineHeaders.constant(engine, ScanlineRules.HEADER, name, missing: missing)
      }

      width = constant("kScreenWidth", 240)
      height = constant("kScreenHeight", 160)
      most_weight = constant("kBlendMax", 16)
      upper_shift = constant("kWindowLineShift", 8)

      let numbers = try AffineNumbers(engine)
      sine = (0..<ScanlineEffect.SAMPLES).map {
         numbers.sine($0 << AffineNumbers.ROTATION_SHIFT) >> ScanlineRules.SINE_SHIFT
      }
   }

   /// The entries of a table: a line more than the screen has.
   var entry_count: Int { height + 1 }
}

/// An effect that gives a display register another value on each line of the screen, from a table that changes from
/// frame to frame.
struct ScanlineEffect
{
   /// What a table changes.
   enum Register: String, CaseIterable
   {
      case x_scroll = "bg_x"
      case y_scroll = "bg_y"
      case window = "win0_h"
      case blend

      var title: String
      {
         switch self
         {
            case .x_scroll: return "Layer A x scroll (BGnHOFS)"
            case .y_scroll: return "Layer A y scroll (BGnVOFS)"
            case .window: return "Window 0 edges (WIN0H: left << 8 | right)"
            case .blend: return "Blend weights (BLDALPHA: eva | evb << 8)"
         }
      }

      var is_scroll: Bool { self == .x_scroll || self == .y_scroll }

      /// The table that is mostly used for it.
      var usual_source: Source
      {
         switch self
         {
            case .x_scroll, .y_scroll: return .wave
            case .window: return .diamond
            case .blend: return .ramp
         }
      }
   }

   /// How a table is made.
   enum Source: String, CaseIterable
   {
      case wave, ramp, diamond

      var title: String
      {
         switch self
         {
            case .wave: return "Wave (the engine's start_wave)"
            case .ramp: return "Weight ramp"
            case .diamond: return "Growing diamond"
         }
      }
   }

   /// The samples of a wave; a sample is a sine times the amplitude, divided by as much.
   static let SAMPLES = 256
   static let BYTE = 0xFF
   private static let WORD = 0xFFFF

   var register = Register.x_scroll
   var source = Source.wave

   // Of a wave: its lines, the steps of its turn from line to line, its size, the frames between its moves less one,
   // and what is added to it.
   var start_line = 0
   var end_line: Int
   var frequency = 4
   var amplitude = 6
   var delay = 1
   var base = 0

   // Of a ramp: the lines until it starts again, and how many it moves in a frame.
   var period = 17
   var speed = 1

   // Of a diamond: its first radius, and how much it grows in a frame.
   var radius = 20
   var growth = 1

   init(_ rules: ScanlineRules) { end_line = rules.height }

   /// What the engine would refuse, or what makes no table.
   func problems(_ rules: ScanlineRules) -> [String]
   {
      switch source
      {
         case .wave:
            let are_lines_right = 0 <= start_line && start_line <= end_line && end_line <= rules.entry_count
            return (frequency < 1 ? ["the wave's frequency is 1 or more"] : []) +
                   (are_lines_right ? [] : ["the wave's lines must keep 0 <= start <= end <= \(rules.entry_count)"])

         case .ramp:
            return period < 1 ? ["the ramp's period is 1 or more"] : []

         case .diamond:
            return []
      }
   }

   /// The table each frame shows.
   func tables(_ frames: Int, _ rules: ScanlineRules) -> [[Int]]
   {
      switch source
      {
         case .wave:
            return waves(frames, rules)

         case .ramp:
            return (0..<frames).map { frame in
               (0..<rules.entry_count).map { line in
                  let place = (line + frame * speed) % period
                  let weight = min(place < 0 ? place + period : place, rules.most_weight)
                  return weight | (rules.most_weight - weight) << rules.upper_shift
               }
            }

         case .diamond:
            let (x, y) = (rules.width / 2, rules.height / 2)

            return (0..<frames).map { frame in
               (0..<rules.entry_count).map { line in
                  let half = max(0, radius + frame * growth - abs(line - y))
                  return half == 0 ? 0 : (x - half) << rules.upper_shift | (x + half)
               }
            }
      }
   }

   private func waves(_ frames: Int, _ rules: ScanlineRules) -> [[Int]]
   {
      let samples = (0..<ScanlineEffect.SAMPLES).map {
         rules.sine[$0 * frequency % ScanlineEffect.SAMPLES] * amplitude / ScanlineEffect.SAMPLES
      }

      let length = ScanlineEffect.SAMPLES / frequency

      return (0..<frames).map { frame in
         let offset = frame / (delay + 1) % length
         var table = Array(repeating: 0, count: rules.entry_count)

         for line in start_line..<end_line
         {
            // Past the samples the engine reads nothing useful: counted as 0.
            let i = offset + line - start_line
            table[line] = ((samples.indices.contains(i) ? samples[i] : 0) + base) & ScanlineEffect.WORD
         }

         return table
      }
   }

   /// What an entry of a table does.
   func meaning(_ entry: Int, _ rules: ScanlineRules) -> String
   {
      let (upper, lower) = (entry >> rules.upper_shift, entry & ScanlineEffect.BYTE)

      switch register
      {
         case .x_scroll, .y_scroll: return "scroll \(AffineNumbers.word(entry))"
         case .window: return lower > upper ? "x \(upper) to \(lower)" : "closed"
         case .blend: return "eva \(lower), evb \(upper)"
      }
   }

   /// An entry as a number a plot can show.
   func plotted(_ entry: Int) -> Int { register.is_scroll ? AffineNumbers.word(entry) : entry & ScanlineEffect.BYTE }
}
