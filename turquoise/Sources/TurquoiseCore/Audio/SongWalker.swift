/// A command a track runs.
public struct SongStep: Equatable
{
   /// When.
   public let tick: Int

   /// Where it is in the song.
   public let at: Int

   /// Its byte, also where it is left out.
   public let command: Int

   /// Its arguments; a place or a longer number is one value.
   public let arguments: [Int]

   /// The ticks of a note.
   public var length: Int { SongCommands.LENGTHS[command - SongCommands.NOTE] }

   /// Whether it is a note.
   public var is_note: Bool { SongCommands.is_note(command) }

   /// The command as text.
   public var text: String
   {
      let name = is_note ? "NOTE \(length)"
         : SongCommands.is_wait(command) ? "WAIT \(SongCommands.LENGTHS[command - SongCommands.WAIT])"
         : SongCommands.name(of: command)
      return ([name] + arguments.map(String.init)).joined(separator: " ")
   }
}

/// What a track does when it plays alone.
public struct TrackRun
{
   /// The commands it runs, up to its end or its loop.
   public var steps: [SongStep]

   /// When it ends, or nil.
   public var end_tick: Int?

   /// When it jumps back, or nil.
   public var loop_tick: Int?

   /// Where it jumps back to, or nil.
   public var loop_to: Int?

   /// The most calls inside each other.
   public var depth: Int
}

/// Runs a song's tracks as the engine does, without sound: its waits, jumps, calls and variables.
public struct SongWalker
{
   /// Ticks after which a track counts as one that never ends.
   public static let TICK_LIMIT = 1 << 20

   /// Commands after which a track counts as one that never ends, though no time passes.
   private static let STEP_LIMIT = 1 << 22

   private static let CALLS_MAX = 3

   /// The engine plays a tick each time it has counted to this, adding the tempo in every frame.
   static let TICK_THRESHOLD = 150

   /// The tempo before a song sets one, and the factor of the tempo command's value.
   static let START_TEMPO = 150
   static let TEMPO_FACTOR = 2

   // Operations on variables: three that change one, the same with another variable, then six comparisons and the
   // same with another variable.
   private static let CHANGES = 3
   private static let COMPARISONS = 6

   private let data: [UInt8]
   private var steps: [SongStep] = []
   private var calls: [Int] = []
   private var variables = Array(repeating: 0, count: SongCommands.VAR_BYTES)
   private var position: Int
   private var running = 0
   private var repeats = 0
   private var depth = 0

   private init(_ data: [UInt8], start: Int)
   {
      self.data = data
      position = start
   }

   /// Runs one track.
   /// - Parameters:
   ///   - data: The song's bytes.
   ///   - start: Where the track starts.
   ///   - tick_limit: When to give up.
   public static func walk(_ data: [UInt8], start: Int, tick_limit: Int = TICK_LIMIT) throws -> TrackRun
   {
      guard data.indices.contains(start) else
      {
         throw AudioFormatError("a track runs past the song data")
      }

      var walker = SongWalker(data, start: start)
      return try walker.run(tick_limit)
   }

   /// Runs every track.
   public static func walk(_ song: SongBytes, tick_limit: Int = TICK_LIMIT) throws -> [TrackRun]
   {
      return try song.tracks.map { try walk(song.data, start: $0, tick_limit: tick_limit) }
   }

   /// The frames until the last track ends, or nil when one never does.
   public static func frames_to_end(_ runs: [TrackRun]) -> Int?
   {
      let ends = runs.compactMap(\.end_tick)

      guard ends.count == runs.count else
      {
         return nil
      }

      guard let end = ends.max() else
      {
         return 1
      }

      // In a tick, the tracks run one after the other.
      let changes = runs.flatMap(\.steps).filter { $0.command == SongCommands.TEMPO }.sorted(by_key: \.tick)
      var next_change = 0
      var tempo = START_TEMPO
      var counter = 0
      var tick = 0

      for frame in 1...
      {
         counter += tempo

         while counter >= TICK_THRESHOLD
         {
            counter -= TICK_THRESHOLD

            while next_change < changes.count && changes[next_change].tick <= tick
            {
               tempo = (changes[next_change].arguments.last ?? 0) * TEMPO_FACTOR
               next_change += 1
            }

            if tick >= end
            {
               return frame
            }

            tick += 1
         }

         if tempo == 0
         {
            return nil
         }
      }

      return nil
   }

   private mutating func run(_ tick_limit: Int) throws -> TrackRun
   {
      var tick = 0

      while tick <= tick_limit && steps.count < SongWalker.STEP_LIMIT
      {
         let at = position
         let command = try read_command()

         if SongCommands.is_wait(command)
         {
            steps.append(SongStep(tick: tick, at: at, command: command, arguments: []))
            tick += SongCommands.LENGTHS[command - SongCommands.WAIT]
            continue
         }

         let arguments = try read_arguments(of: command)
         steps.append(SongStep(tick: tick, at: at, command: command, arguments: arguments))
         let is_deep = command == SongCommands.CALL && calls.count >= SongWalker.CALLS_MAX

         if command == SongCommands.END || command >= SongCommands.RESERVED || is_deep
         {
            return TrackRun(steps: steps, end_tick: tick, depth: depth)
         }

         if command == SongCommands.JUMP && arguments[0] <= at
         {
            return TrackRun(steps: steps, loop_tick: tick, loop_to: arguments[0], depth: depth)
         }

         go_on(command, arguments)
      }

      return TrackRun(steps: steps, depth: depth)
   }

   private mutating func read_number(_ bytes: Int) throws -> Int
   {
      guard position + bytes <= data.count else
      {
         throw AudioFormatError("a track runs past the song data")
      }

      defer { position += bytes }
      return data.number(at: position, bytes: bytes)
   }

   private mutating func read_command() throws -> Int
   {
      let at = position
      let command = try read_number(1)

      if command < SongCommands.COMMAND_FIRST
      {
         // The byte belongs to the last command, which runs again.
         position = at

         guard running != 0 else
         {
            throw AudioFormatError("offset \(at): an argument without a running command")
         }

         return running
      }

      running = SongCommands.is_running(command) ? command : running
      return command
   }

   private mutating func read_arguments(of command: Int) throws -> [Int]
   {
      var arguments: [Int] = []

      if SongCommands.is_note(command) || command == SongCommands.NOTE_OFF
      {
         let most = command == SongCommands.NOTE_OFF ? 1 : SongCommands.NOTE_ARGUMENTS

         while arguments.count < most && position < data.count && data[position] < SongCommands.COMMAND_FIRST
         {
            arguments.append(try read_number(1))
         }
      }
      else if command == SongCommands.VAR
      {
         arguments = [try read_number(1), try read_number(1), try read_number(1)]

         if arguments[0] >= SongCommands.VAR_FIRST_JUMP
         {
            arguments.append(try read_number(ArgumentKind.target.size))
         }
      }
      else if command == SongCommands.EXT
      {
         let number = try read_number(1)
         let kind: ArgumentKind = number == SongCommands.EXT_HOLD ? .word
            : number == SongCommands.EXT_START ? .long : .byte
         arguments = [number, try read_number(kind.size)]
      }
      else if let known = SongCommands.FIXED[command]
      {
         arguments = try known.arguments.map { try read_number($0.size) }
      }

      return arguments
   }

   private mutating func go_on(_ command: Int, _ arguments: [Int])
   {
      switch command
      {
         case SongCommands.JUMP:
            position = arguments[0]

         case SongCommands.CALL:
            calls.append(position)
            depth = max(depth, calls.count)
            position = arguments[0]

         case SongCommands.RETURN:
            position = calls.popLast() ?? position

         case SongCommands.REPEAT:
            repeats += 1

            // 0 repeats for ever.
            if arguments[0] == 0 || repeats < arguments[0]
            {
               position = arguments[1]
            }
            else
            {
               repeats = 0
            }

         case SongCommands.VAR:
            change_variable(operation: arguments[0], address: arguments[1], value: arguments[2], arguments.last ?? 0)

         default:
            break
      }
   }

   private func variable(_ index: Int) -> Int { variables.indices.contains(index) ? variables[index] : 0 }

   private mutating func change_variable(operation: Int, address: Int, value: Int, _ target: Int)
   {
      guard operation < SongCommands.VAR_OPERATIONS else
      {
         return
      }

      let first_jump = SongCommands.VAR_FIRST_JUMP
      let is_jump = operation >= first_jump
      let is_with_variable = operation >= (is_jump ? first_jump + SongWalker.COMPARISONS : SongWalker.CHANGES)
      let operand = is_with_variable ? variable(value) : value
      let left = variable(address)

      if !is_jump
      {
         let result = [operand, left + operand, left - operand][operation % SongWalker.CHANGES]

         if variables.indices.contains(address)
         {
            variables[address] = result & AudioFormat.BYTE_MAX
         }

         return
      }

      // The comparisons, in the engine's order.
      let results = [left == operand, left != operand, left > operand, left >= operand, left <= operand,
                     left < operand]

      if results[(operation - first_jump) % SongWalker.COMPARISONS]
      {
         position = target
      }
   }
}

extension Sequence
{
   /// The elements in the order of a value they have; equal ones keep their order.
   func sorted<Key: Comparable>(by_key key: (Element) -> Key) -> [Element]
   {
      let keyed: [(key: Key, index: Int, element: Element)] = enumerated().map { (key($1), $0, $1) }
      return keyed.sorted { $0.key == $1.key ? $0.index < $1.index : $0.key < $1.key }.map(\.element)
   }
}
