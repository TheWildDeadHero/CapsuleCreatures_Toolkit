/// Compiles move routes, of map objects and of scripts, to the engine's byte code (tools/route_compiler.py).
public enum RouteCompiler
{
   /// The step codes, in the engine's order.
   private enum Operation: UInt8
   {
      case end, move, random, toward, away, forward, backward, jump, wait, face, turn_right, turn_left, turn_around,
           turn_random, face_toward, face_away, flag, speed, frequency, option, sprite, visible, in_place,
           face_original, game

      /// Whether the step takes time: a repeating route needs one, or it would spin inside a frame.
      var takes_time: Bool
      {
         switch self
         {
            case .move, .random, .toward, .away, .forward, .backward, .jump, .wait, .in_place:
               return true

            default:
               return false
         }
      }
   }

   /// How names in a route become numbers.
   public struct Lookup
   {
      /// A flag's ID.
      public let flag: (String) throws -> Int

      /// A sprite reference's key ("sprite:NAME").
      public let sprite: (String) throws -> UInt32

      /// A game route step's ID, or nil where the game's steps are not known.
      public let step: ((String) throws -> Int)?

      public init(flag: @escaping (String) throws -> Int, sprite: @escaping (String) throws -> UInt32,
                  step: ((String) throws -> Int)? = nil)
      {
         self.flag = flag
         self.sprite = sprite
         self.step = step
      }
   }

   /// What an object may do while it walks, with the engine's bits.
   public static let OPTIONS =
      [("walk_anim", 1), ("step_anim", 2), ("direction_fix", 4), ("through", 8), ("on_top", 16)]

   /// The options an object has when it names none.
   public static let DEFAULT_OPTIONS = 1

   /// Fastest speed.
   static let MAX_SPEED = 4

   /// Highest frequency.
   static let MAX_FREQUENCY = 5

   private static let REPEAT: UInt8 = 1
   private static let SKIP: UInt8 = 2
   private static let MAX_BYTES = 4096
   private static let MAX_MOVE_COUNT = 255
   private static let MAX_JUMP_DISTANCE = 8
   private static let MAX_WAIT_FRAMES = 65535
   private static let DEFAULT_SPEED = 2
   private static let MAX_STEP_ARGUMENT = 255

   private static let SIMPLE: [String: Operation] =
      ["random": .random, "toward": .toward, "away": .away, "forward": .forward, "backward": .backward]
   private static let TURNS: [(String, Operation)] =
      [("right", .turn_right), ("left", .turn_left), ("around", .turn_around), ("random", .turn_random)]
   private static let FACES: [(String, Operation)] =
      [("toward", .face_toward), ("away", .face_away), ("original", .face_original)]

   /// A step's words from its text.
   public static func words(_ step: Json) throws -> [String]
   {
      guard let text = step.text else
      {
         throw ManifestError("a step is a string, got \(JsonText.repr(step))")
      }

      return text.split(whereSeparator: \.isWhitespace).map(String.init)
   }

   /// A route's bytes: its flags, its steps and the end.
   public static func compile(_ steps: [[String]], repeats: Bool, skips: Bool, _ lookup: Lookup) throws -> [UInt8]
   {
      var code = [(repeats ? REPEAT : 0) | (skips ? SKIP : 0)]
      var moves = false

      for (i, words) in steps.enumerated()
      {
         do
         {
            let (operation, arguments) = try step(words, lookup)
            code += [operation.rawValue] + arguments
            moves = moves || operation.takes_time
         }
         catch let error as RouteError
         {
            throw ManifestError("step \(i + 1) (\(words.joined(separator: " "))): \(error.message)")
         }
      }

      guard moves || !repeats else
      {
         throw ManifestError("a repeating route needs a step that takes time (a move, jump or wait)")
      }

      code.append(Operation.end.rawValue)

      guard code.count <= MAX_BYTES else
      {
         throw ManifestError("route is \(code.count) bytes; at most \(MAX_BYTES)")
      }

      return code
   }

   /// A rule of one step was broken: the message gets the step's number. Errors of the names looked up keep theirs.
   struct RouteError: Error
   {
      let message: String

      init(_ message: String) { self.message = message }
   }

   private static func number(_ word: String, _ lowest: Int, _ highest: Int, _ what: String) throws -> Int
   {
      guard let value = PythonNumber.parse(word) else
      {
         throw RouteError("\(what) must be a number, got \(JsonText.repr(word))")
      }

      guard (lowest...highest).contains(value) else
      {
         throw RouteError("\(what) must be \(lowest)-\(highest), got \(value)")
      }

      return value
   }

   private static func little_endian(_ value: some FixedWidthInteger) -> [UInt8]
   {
      return withUnsafeBytes(of: value.littleEndian, Array.init)
   }

   private static func step(_ words: [String], _ lookup: Lookup) throws -> (Operation, [UInt8])
   {
      guard let word = words.first else
      {
         throw RouteError("empty step")
      }

      let arguments = words.dropFirst().map { $0 }
      let first = arguments.first ?? ""

      let require = { (allowed: ClosedRange<Int>, message: String) throws in
         guard allowed.contains(arguments.count) else
         {
            throw RouteError(message)
         }
      }

      if let direction = Direction(rawValue: word)
      {
         try require(0...1, "\(word) takes at most a count")
         let count = arguments.isEmpty ? 1 : try number(first, 1, MAX_MOVE_COUNT, "\(word) count")
         return (.move, [UInt8(direction.number), UInt8(count)])
      }

      if let simple = SIMPLE[word]
      {
         try require(0...0, "\(word) takes nothing")
         return (simple, [])
      }

      if let (_, bit) = OPTIONS.first(where: { $0.0 == word })
      {
         guard arguments.count == 1, ["on", "off"].contains(first) else
         {
            throw RouteError("\(word) takes on or off")
         }

         return (.option, [UInt8(bit), first == "on" ? 1 : 0])
      }

      switch word
      {
         case "show", "hide":
            try require(0...0, "\(word) takes nothing")
            return (.visible, [word == "show" ? 1 : 0])

         case "jump":
            try require(2...2, "jump takes dx and dy")
            let limit = MAX_JUMP_DISTANCE
            let offsets = [try number(first, -limit, limit, "jump dx"),
                           try number(arguments[1], -limit, limit, "jump dy")]
            return (.jump, offsets.map { UInt8(bitPattern: Int8($0)) })

         case "wait":
            try require(1...1, "wait takes frames")
            return (.wait, little_endian(UInt16(try number(first, 1, MAX_WAIT_FRAMES, "wait frames"))))

         case "face":
            if arguments.count == 1, let direction = Direction(rawValue: first)
            {
               return (.face, [UInt8(direction.number)])
            }

            return (try choice(FACES, arguments, "face takes one of \(Direction.LISTED), " +
                                                 FACES.map(\.0).joined(separator: ", ")), [])

         case "turn":
            return (try choice(TURNS, arguments, "turn takes one of \(TURNS.map(\.0).joined(separator: ", "))"), [])

         case "set", "clear":
            try require(1...1, "\(word) takes a flag name")
            return (.flag, little_endian(UInt16(try lookup.flag(first))) + [word == "set" ? 1 : 0])

         case "speed":
            try require(1...1, "speed takes 1-4")
            return (.speed, [UInt8(try number(first, 1, MAX_SPEED, "speed"))])

         case "frequency":
            try require(1...1, "frequency takes 1-5")
            return (.frequency, [UInt8(try number(first, 1, MAX_FREQUENCY, "frequency"))])

         case "sprite":
            guard arguments.count == 1, first.hasPrefix("sprite:") else
            {
               throw RouteError("sprite takes sprite:NAME")
            }

            return (.sprite, little_endian(try lookup.sprite(first)))

         case "in_place":
            guard (1...2).contains(arguments.count), let direction = Direction(rawValue: first) else
            {
               throw RouteError("in_place takes a direction and a speed (1-4)")
            }

            let speed = arguments.count > 1 ? try number(arguments[1], 1, MAX_SPEED, "in_place speed") : DEFAULT_SPEED
            return (.in_place, [UInt8(direction.number), UInt8(speed)])

         case "step":
            try require(1...2, "step takes a game route step's name and an optional argument")

            guard let find = lookup.step else
            {
               throw RouteError("game route steps need the scripts' step declarations")
            }

            let argument = arguments.count > 1 ? try number(arguments[1], 0, MAX_STEP_ARGUMENT, "step argument") : 0
            return (.game, [UInt8(try find(first)), UInt8(argument)])

         default:
            throw RouteError("unknown step \(JsonText.repr(word))")
      }
   }

   private static func choice(_ choices: [(String, Operation)], _ arguments: [String],
                              _ message: String) throws -> Operation
   {
      guard arguments.count == 1, let found = choices.first(where: { $0.0 == arguments[0] }) else
      {
         throw RouteError(message)
      }

      return found.1
   }
}
