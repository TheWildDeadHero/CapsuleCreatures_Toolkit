import Foundation

/// The engine's numbers for turning and scaling sprites, read from its headers, and the sums it does with them.
struct AffineNumbers
{
   private static let AFFINE_HEADER = "capsule/screen/affine.h"
   private static let TRIG_HEADER = "capsule/core/trig.h"
   private static let TABLE = "kQuarterSineQ14\\[\\d+\\]\\s*=\\s*\\{([^}]*)\\}"

   /// The angles of a quarter turn in the sine table, and how a turn's 256 steps are divided into quarters.
   private static let QUARTER_STEPS = 64
   private static let QUADRANT_SHIFT = 6
   private static let QUARTER_STEP_MASK = 63
   private static let NEGATIVE_QUADRANT = 2

   /// 65536 is a full turn; a rotation in a command is its upper byte.
   static let TURN_MASK = 0xFFFF
   static let ROTATION_SHIFT = 8
   private static let QUARTER_TURN = 0x4000

   /// A scale of 1, squared: divided by a scale it gives the inverse one.
   private static let ONE_SQUARED = 0x10000

   /// What the first number of a command is when it isn't a frame.
   let loop: Int
   let jump: Int
   let end: Int

   /// A scale of 1.
   let scale_one: Int

   /// The binary places of a sine.
   private let sine_shift: Int
   private let quarter_sine: [Int]

   init(_ engine: String) throws
   {
      let path = Files.join(engine, "include/\(AffineNumbers.TRIG_HEADER)")
      let trig = (try? Files.read(path)).map { String(decoding: $0, as: UTF8.self) } ?? ""

      guard let found = trig.range(of: AffineNumbers.TABLE, options: .regularExpression),
            let start = trig[found].firstIndex(of: "{") else
      {
         throw DocumentError("the engine's sine table (include/\(AffineNumbers.TRIG_HEADER)) cannot be read")
      }

      quarter_sine = trig[found][start...].split { !$0.isNumber && $0 != "-" }.compactMap { Int($0) }

      guard quarter_sine.count == AffineNumbers.QUARTER_STEPS + 1 else
      {
         throw DocumentError("the engine's sine table has \(quarter_sine.count) entries, not " +
                             "\(AffineNumbers.QUARTER_STEPS + 1)")
      }

      func constant(_ name: String, _ missing: Int) -> Int
      {
         return EngineHeaders.constant(engine, AffineNumbers.AFFINE_HEADER, name, missing: missing)
      }

      loop = constant("kTypeLoop", 0x7FFD)
      jump = constant("kTypeJump", 0x7FFE)
      end = constant("kTypeEnd", 0x7FFF)
      scale_one = constant("kScaleOne", 0x100)
      sine_shift = EngineHeaders.constant(in: trig, "kQ14Shift") ?? 14
   }

   /// The sine of an angle, as the engine looks it up.
   func sine(_ angle: Int) -> Int
   {
      let step = (angle & AffineNumbers.TURN_MASK) >> AffineNumbers.ROTATION_SHIFT
      let quadrant = step >> AffineNumbers.QUADRANT_SHIFT
      let i = step & AffineNumbers.QUARTER_STEP_MASK
      let value = quarter_sine[quadrant.isMultiple(of: 2) ? i : AffineNumbers.QUARTER_STEPS - i]
      return quadrant >= AffineNumbers.NEGATIVE_QUADRANT ? -value : value
   }

   private func cosine(_ angle: Int) -> Int { sine(angle + AffineNumbers.QUARTER_TURN) }

   /// A number cut to 16 bits with a sign.
   static func word(_ number: Int) -> Int { Int(Int16(truncatingIfNeeded: number)) }

   private static func inverse(_ scale: Int) -> Int { scale == 0 ? 0 : word(ONE_SQUARED / scale) }

   /// The matrix the display gets for scales and a rotation.
   func matrix(_ x_scale: Int, _ y_scale: Int, _ rotation: Int) -> AffineMatrix
   {
      let (x, y) = (AffineNumbers.inverse(x_scale), AffineNumbers.inverse(y_scale))
      let (sine, cosine) = (sine(rotation), cosine(rotation))

      return AffineMatrix(pa: AffineNumbers.word((x * cosine) >> sine_shift),
                          pb: AffineNumbers.word((-x * sine) >> sine_shift),
                          pc: AffineNumbers.word((y * sine) >> sine_shift),
                          pd: AffineNumbers.word((y * cosine) >> sine_shift))
   }
}

/// Where a sprite's picture is read for each step on the screen, in 256ths of a pixel.
struct AffineMatrix: Equatable
{
   /// The step in the picture's x for a pixel to the right and for one down.
   let pa: Int
   let pb: Int

   /// The step in its y for them.
   let pc: Int
   let pd: Int
}
