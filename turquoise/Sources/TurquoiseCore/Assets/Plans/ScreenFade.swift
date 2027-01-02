/// How a fade moves from call to call.
struct FadeStyle: Equatable
{
   /// Blend levels a step moves.
   var step: Int

   /// Calls after the last step until it counts as over.
   var finish_calls: Int

   /// Whether backgrounds and sprites take turns.
   var alternate: Bool

   /// How a blended color is rounded: a word of the engine's list.
   var rounding: String

   init(step: Int, finish_calls: Int, alternate: Bool, rounding: String)
   {
      (self.step, self.finish_calls, self.alternate, self.rounding) = (step, finish_calls, alternate, rounding)
   }

   /// A style from the values of a C++ initializer.
   init?(_ values: [String])
   {
      guard values.count == 4, let step = Int(values[0]), let finish = Int(values[1]) else
      {
         return nil
      }

      self.init(step: step, finish_calls: finish, alternate: values[2] == "true",
                rounding: PlanRules.snake(PlanRules.last_name(values[3])))
   }

   /// A style with what a plan changes of it.
   func with(_ changes: JsonObject?) -> FadeStyle
   {
      return FadeStyle(step: changes?.integer("step") ?? step,
                       finish_calls: changes?.integer("finish_calls") ?? finish_calls,
                       alternate: changes?["alternate"].flag ?? alternate,
                       rounding: changes?.get("rounding", missing: .string(rounding)).words ?? rounding)
   }
}

/// A fade of palettes toward a color, as the engine runs it at the start and the end of a screen.
struct ScreenFade
{
   /// How far the loaded colors have moved toward the fade's: not at all, and fully.
   static let CLEAR = 0
   static let FULL = 16

   private static let ALL_BANKS = 0xFFFF_FFFF
   private static let MASKS: [(word: String, mask: Int)] = [("all", ALL_BANKS), ("bg", 0xFFFF), ("obj", 0xFFFF_0000)]
   private static let DELAY = -0x80...0x7F
   private static let KEYS: Set = ["mask", "delay", "from", "to", "color"]
   private static let BLACK = "#000000"
   private static let WHITE = "#f8f8f8"
   private static let NONE = "none"
   private static let ROUNDS_DOWN = "floor"

   /// Fades that have a word of their own.
   private static let PRESETS: [(word: String, from: Int, to: Int, color: String)] =
      [("to_black", CLEAR, FULL, BLACK), ("from_black", FULL, CLEAR, BLACK), ("to_white", CLEAR, FULL, WHITE),
       ("from_white", FULL, CLEAR, WHITE)]

   /// The words a transition can be, "none" for no fade first.
   static let WORDS = [NONE] + PRESETS.map(\.word)

   /// Most calls looked at; every fade ends long before.
   private static let MOST_CALLS = 4096

   /// Palette banks it changes: a bit for each, the backgrounds' first.
   let mask: Int

   /// Calls between steps; below 0: larger steps.
   let delay: Int
   let from: Int
   let to: Int

   /// The color, BGR555.
   let color: Int

   /// The blend levels after a call.
   struct Level: Equatable
   {
      var background: Int
      var sprites: Int
   }

   /// Reads a transition: a word or an object. Nil: no fade.
   static func read(_ value: Json) throws -> ScreenFade?
   {
      if let word = value.text
      {
         guard WORDS.contains(word) else
         {
            throw DocumentError("transition \(JsonText.repr(value)): one of \(WORDS.joined(separator: ", ")) or a " +
                                "fade object")
         }

         return try PRESETS.first { $0.word == word }.map {
            ScreenFade(mask: ALL_BANKS, delay: 0, from: $0.from, to: $0.to,
                       color: try ScreenGraphics.color(.string($0.color)))
         }
      }

      guard let given = value.object else
      {
         throw DocumentError("a transition is a preset word or a fade object")
      }

      let unknown = Set(given.keys).subtracting(KEYS).sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("a fade has no \(unknown.joined(separator: ", "))")
      }

      let mask = try read_mask(given.get("mask", missing: "all"))

      guard let delay = AssetValues.loose(given.get("delay", missing: 0), DELAY) else
      {
         throw DocumentError("delay: \(DELAY.lowerBound)-\(DELAY.upperBound)")
      }

      func level(_ key: String, _ missing: Int) throws -> Int
      {
         guard let level = AssetValues.strict(given.get(key, missing: .int(missing)), CLEAR...FULL) else
         {
            throw DocumentError("\(key): \(CLEAR)-\(FULL)")
         }

         return level
      }

      let (from, to) = (try level("from", CLEAR), try level("to", FULL))
      return ScreenFade(mask: mask, delay: delay, from: from, to: to,
                        color: try ScreenGraphics.color(given.get("color", missing: .string(BLACK))))
   }

   private static func read_mask(_ value: Json) throws -> Int
   {
      if let word = value.text
      {
         guard let mask = MASKS.first(where: { $0.word == word })?.mask else
         {
            throw DocumentError("mask: one of \(MASKS.map(\.word).joined(separator: ", ")) or a number")
         }

         return mask
      }

      guard let mask = AssetValues.strict(value, 0...ALL_BANKS) else
      {
         throw DocumentError("mask: a 32-bit bank mask (bits 0-15 BG, 16-31 OBJ)")
      }

      return mask
   }

   /// The levels after each call of the fade, as the engine steps it. The call that starts it is the first.
   func levels(_ style: FadeStyle) -> [Level]
   {
      let delay = max(0, self.delay)
      let step = style.step - min(0, self.delay)
      var next = from
      var waited = delay
      var (is_sprites_turn, is_finishing, finished) = (false, false, 0)
      var level = Level(background: from, sprites: from)
      var levels: [Level] = []

      func advance()
      {
         is_finishing = next == to
         next = next < to ? min(next + step, to) : max(next - step, to)
      }

      while levels.count < ScreenFade.MOST_CALLS
      {
         if is_finishing
         {
            levels.append(level)

            if finished == style.finish_calls
            {
               break
            }

            finished += 1
            continue
         }

         if !is_sprites_turn
         {
            if waited < delay
            {
               waited += 1
               levels.append(level)
               continue
            }

            waited = 0
         }

         if !style.alternate
         {
            level = Level(background: next, sprites: next)
            advance()
         }
         else if is_sprites_turn
         {
            level.sprites = next
            is_sprites_turn = false
            advance()
         }
         else
         {
            level.background = next
            is_sprites_turn = true
         }

         levels.append(level)
      }

      return levels
   }

   /// A color moved toward the fade's.
   private func blend(_ entry: Int, _ level: Int, _ style: FadeStyle) -> Int
   {
      let (have, want) = (AssetValues.color(entry).channels, AssetValues.color(color).channels)
      let channels = zip(have, want).map { have, want -> Int in
         let moved = (want - have) * level
         let is_down = moved < 0 && style.rounding == ScreenFade.ROUNDS_DOWN
         return have + (is_down ? -((-moved + ScreenFade.FULL - 1) / ScreenFade.FULL) : moved / ScreenFade.FULL)
      }
      return Color5(channels[0], channels[1], channels[2]).bgr555
   }

   /// The colors of palette memory at a level.
   func faded(_ colors: [Int], _ level: Level, _ style: FadeStyle, are_sprites: Bool) -> [Int]
   {
      let first = are_sprites ? PlanField.BANKS : 0

      return colors.enumerated().map { i, color in
         let bank = first + i / ScreenGraphics.BANK_COLORS
         let is_changed = mask >> bank & 1 == 1
         return is_changed ? blend(color, are_sprites ? level.sprites : level.background, style) : color
      }
   }
}
