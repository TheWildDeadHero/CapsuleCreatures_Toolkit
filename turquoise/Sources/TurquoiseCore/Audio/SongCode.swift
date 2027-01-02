/// A song's bytes and where each track starts in them.
public struct SongBytes: Equatable
{
   /// The commands of all tracks.
   public var data: [UInt8]

   /// Where each track starts.
   public var tracks: [Int]

   public init(_ data: [UInt8], tracks: [Int])
   {
      self.data = data
      self.tracks = tracks
   }
}

/// One command found while reading a song from its start to its end.
public struct DecodedCommand: Equatable
{
   /// Where it is.
   public let at: Int

   /// Its bytes.
   public let size: Int

   /// Its line of text, without the target.
   public let text: String

   /// Where it jumps to, or nil.
   public let target: Int?

   /// What is wrong with it, or nil.
   public let problem: String?
}

/// A song's commands as text, one per line, and as bytes (the engine's tools/audio/format.py describes the text).
public enum SongCode
{
   /// The bytes of a song text.
   /// - Parameters:
   ///   - text: The text.
   ///   - name: What messages call it.
   public static func assemble(_ text: String, name: String = "song") throws -> SongBytes
   {
      var assembler = SongAssembler(name: name)
      return try assembler.run(text)
   }

   /// Reads a song's bytes one command after the other, as the engine does.
   public static func decode(_ data: [UInt8]) -> [DecodedCommand]
   {
      var decoder = SongDecoder(data: data)
      return decoder.run()
   }

   /// The text of a song; `assemble` makes the same bytes of it.
   public static func disassemble(_ song: SongBytes) -> String
   {
      let commands = decode(song.data)
      let targets = Set(commands.compactMap(\.target))
      let starts = Set(song.tracks)
      var lines: [String] = []

      for command in commands
      {
         if starts.contains(command.at)
         {
            lines.append("TRACK")
         }

         if targets.contains(command.at)
         {
            lines.append("@l\(command.at):")
         }

         lines.append(command.target.map { "\(command.text) @l\($0)" } ?? command.text)
      }

      return lines.joined(separator: "\n") + "\n"
   }

   /// What is wrong with a song's bytes.
   /// - Parameters:
   ///   - song: The song.
   ///   - place: What messages call it.
   public static func problems(_ song: SongBytes, at place: String) -> [String]
   {
      var found: [String] = []
      let size = song.data.count

      if song.tracks.count > SongCommands.TRACKS_MAX
      {
         found.append("\(place): \(song.tracks.count) tracks (0-\(SongCommands.TRACKS_MAX))")
      }

      for track in song.tracks
      {
         if !song.data.indices.contains(track)
         {
            found.append("\(place): track offset \(track) outside the \(size) bytes")
         }
         else if song.data[track] < SongCommands.COMMAND_FIRST
         {
            found.append("\(place): track at \(track) starts with an argument byte")
         }
      }

      for command in decode(song.data)
      {
         if let problem = command.problem
         {
            found.append("\(place): at \(command.at): \(problem)")
         }

         if let target = command.target, target >= size
         {
            found.append("\(place): at \(command.at): target \(target) outside the data")
         }
      }

      return found
   }
}

/// Reads a song's bytes into commands.
private struct SongDecoder
{
   /// What is put before each argument of a note: its key, velocity and further length.
   private static let NOTE_MARKS = ["", "v", "+"]

   let data: [UInt8]

   private var position = 0

   /// The command an argument byte repeats, or 0.
   private var running = 0

   private var target: Int?
   private var problem: String?

   init(data: [UInt8])
   {
      self.data = data
   }

   /// Whether an argument byte comes next.
   private var has_argument: Bool { position < data.count && data[position] < SongCommands.COMMAND_FIRST }

   mutating func run() -> [DecodedCommand]
   {
      var commands: [DecodedCommand] = []

      while position < data.count
      {
         commands.append(next())
      }

      return commands
   }

   private mutating func next() -> DecodedCommand
   {
      let start = position
      let first = Int(data[position])
      let is_repeated = first < SongCommands.COMMAND_FIRST
      let command = is_repeated ? running : first
      target = nil
      problem = nil

      if is_repeated && running == 0
      {
         position += 1
         return DecodedCommand(at: start, size: 1, text: "BYTES \(first)", target: nil,
                               problem: "argument byte with no running command")
      }

      if !is_repeated
      {
         position += 1
         running = SongCommands.is_running(command) ? command : running
      }

      let text = words(of: command, is_repeated: is_repeated)

      if position > data.count
      {
         problem = problem ?? "the command runs past the data's end"
      }

      return DecodedCommand(at: start, size: min(position, data.count) - start, text: text, target: target,
                            problem: problem)
   }

   private mutating func words(of command: Int, is_repeated: Bool) -> String
   {
      func line(_ name: String, _ arguments: [String]) -> String
      {
         return ([is_repeated ? "RUN" : name] + arguments).joined(separator: " ")
      }

      if SongCommands.is_note(command)
      {
         return line("NOTE \(SongCommands.LENGTHS[command - SongCommands.NOTE])", note_arguments())
      }

      if SongCommands.is_wait(command)
      {
         return "WAIT \(SongCommands.LENGTHS[command - SongCommands.WAIT])"
      }

      switch command
      {
         case SongCommands.NOTE_OFF:
            return line("NOTE_OFF", has_argument ? [SongCommands.key_name(take(1))] : [])

         case SongCommands.EXT:
            return further_command(is_repeated: is_repeated)

         case SongCommands.VAR:
            return variable_command()

         default:
            guard let known = SongCommands.FIXED[command] else
            {
               problem = "reserved command byte \(SongCommands.hex(command))"
               return "BYTES \(command)"
            }

            return line(known.name, fixed_arguments(known).map(String.init))
      }
   }

   /// A number of some bytes; reading goes on behind it.
   private mutating func take(_ bytes: Int) -> Int
   {
      defer { position += bytes }
      return data.number(at: position, bytes: bytes)
   }

   private mutating func note_arguments() -> [String]
   {
      var shown: [String] = []

      while shown.count < SongCommands.NOTE_ARGUMENTS && has_argument
      {
         let value = take(1)
         shown.append(shown.isEmpty ? SongCommands.key_name(value) : "\(SongDecoder.NOTE_MARKS[shown.count])\(value)")
      }

      return shown
   }

   private mutating func further_command(is_repeated: Bool) -> String
   {
      let number = position < data.count ? Int(data[position]) : nil
      position += 1

      guard let number, number < SongCommands.FURTHER.count else
      {
         let shown = number.map(String.init) ?? "None"
         problem = "unknown EXT sub-command \(shown)"
         return "BYTES \(SongCommands.EXT) \(shown)"
      }

      let known = SongCommands.FURTHER[number]

      if is_repeated
      {
         problem = "EXT by running status is not written by the assembler"
      }

      return "\(known.name) \(take(known.argument.size))"
   }

   private mutating func variable_command() -> String
   {
      let (operation, address, value) = (take(1), take(1), take(1))

      if operation >= SongCommands.VAR_OPERATIONS
      {
         problem = "VAR operation \(operation) (0-\(SongCommands.VAR_OPERATIONS - 1))"
      }
      else if address >= SongCommands.VAR_BYTES
      {
         problem = "VAR address \(address) (0-\(SongCommands.VAR_BYTES - 1))"
      }
      else if operation >= SongCommands.VAR_FIRST_JUMP
      {
         target = take(ArgumentKind.target.size)
      }

      return "VAR \(operation) \(address) \(value)"
   }

   /// A command's numbers; a target is kept apart.
   private mutating func fixed_arguments(_ command: SongCommands.Known) -> [Int]
   {
      var values: [Int] = []

      for kind in command.arguments
      {
         let value = take(kind.size)

         switch kind
         {
            case .target:
               target = value

            case .signed:
               values.append(Int(Int8(truncatingIfNeeded: value)))

            default:
               values.append(value)
         }
      }

      if command.name == "PROGRAM", values[0] > SongCommands.ARGUMENT_MAX
      {
         problem = "PROGRAM \(values[0]) (0-\(SongCommands.ARGUMENT_MAX))"
      }

      return values
   }
}
