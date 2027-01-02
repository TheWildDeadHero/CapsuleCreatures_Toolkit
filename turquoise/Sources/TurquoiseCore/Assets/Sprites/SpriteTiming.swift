/// The display's clock: animations count in display frames, about 59.73 a second.
enum DisplayClock
{
   /// Cycles a second, and those of one display frame.
   private static let CLOCK = 16_777_216
   private static let FRAME_CYCLES = 280_896
   private static let MS_PER_SECOND = 1000

   /// Seconds a display frame takes.
   static let FRAME_SECONDS = Double(FRAME_CYCLES) / Double(CLOCK)

   /// A number of display frames in milliseconds, rounded.
   static func milliseconds(_ frames: Int) -> Int
   {
      return (frames * MS_PER_SECOND * FRAME_CYCLES + CLOCK / 2) / CLOCK
   }

   /// The display frames that have passed after some seconds.
   static func frames(after seconds: Double) -> Int { Int(seconds / FRAME_SECONDS) }
}
