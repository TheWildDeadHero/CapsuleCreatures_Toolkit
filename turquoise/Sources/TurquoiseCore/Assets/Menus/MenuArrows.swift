import Foundation

/// The two arrows of a list that scrolls: they show where there is more, and bounce.
struct MenuArrows
{
   /// How the arrows stand in a display frame.
   struct State: Equatable
   {
      var shows_up = false
      var shows_down = false

      /// How far each is from its place, in pixels.
      var up = 0
      var down = 0
   }

   /// Steps of a whole bounce; also what 1.0 is in the engine's sines.
   private static let TURN = 256

   /// What 1.0 is in the engine's table, and how much finer it is than the sines.
   private static let TABLE_ONE = 16384.0
   private static let TABLE_FINER = 64

   private let amplitude: Int
   private let speed: Int
   private var up_step = 0
   private var down_step = 0
   private var is_started = false

   private(set) var state = State()

   init(_ style: JsonObject)
   {
      amplitude = MenuStyles.number(style, "arrow_amplitude")
      speed = MenuStyles.number(style, "arrow_speed")
   }

   /// Goes to the next display frame.
   mutating func update(scroll: Int, last: Int)
   {
      // The arrows stay hidden in the first frame.
      guard is_started else
      {
         is_started = true
         return
      }

      state = State(shows_up: scroll != 0, shows_down: scroll != last, up: bounce(up_step), down: bounce(down_step))
      up_step = (up_step + speed) % MenuArrows.TURN
      down_step = (down_step - speed % MenuArrows.TURN + MenuArrows.TURN) % MenuArrows.TURN
   }

   /// How far a bounce is at a step, with the engine's whole numbers.
   private func bounce(_ step: Int) -> Int
   {
      let angle = Double(step) * 2 * .pi / Double(MenuArrows.TURN)
      let sine = Int((sin(angle) * MenuArrows.TABLE_ONE).rounded()) / MenuArrows.TABLE_FINER
      return sine * amplitude / MenuArrows.TURN
   }
}
