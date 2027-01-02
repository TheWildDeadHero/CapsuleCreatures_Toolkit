/// Turns a song text into bytes, line by line.
struct SongAssembler
{
   private static let COMMENT_STARTS: Set<Unicode.Scalar> = ["#", ";"]

   /// What starts the arguments of a note: its key, velocity and further length.
   private static let NOTE_MARKS: [Unicode.Scalar?] = [nil, "v", "+"]

   /// How far each letter is above c.
   private static let KEY_LETTERS: [Character: Int] = ["c": 0, "d": 2, "e": 4, "f": 5, "g": 7, "a": 9, "b": 11]

   private static let SIGNED = Int(Int8.min)...Int(Int8.max)
   private static let BYTE = 0...AudioFormat.BYTE_MAX
   private static let BYTE_BITS = 8

   /// A place still to be filled in.
   private struct Target
   {
      let at: Int
      let label: String

      /// The line that names it.
      let line: String
   }

   private let name: String
   private var output: [UInt8] = []
   private var tracks: [Int] = []
   private var labels: [String: Int] = [:]
   private var targets: [Target] = []

   /// The command that arguments alone would repeat, or 0.
   private var running = 0

   /// The line being read, as messages call it.
   private var line = ""

   /// - Parameter name: What messages call the text.
   init(name: String)
   {
      self.name = name
   }

   mutating func run(_ text: String) throws -> SongBytes
   {
      for (index, content) in SongText.lines(text).enumerated()
      {
         line = "\(name):\(index + 1)"
         let words = SongText.words(content.prefix { !SongAssembler.COMMENT_STARTS.contains($0) })

         if !words.isEmpty
         {
            try add_line(words)
         }
      }

      for target in targets
      {
         guard let place = labels[target.label] else
         {
            throw AudioFormatError("\(target.line): unknown label @\(target.label)")
         }

         output.put_u16(place, at: target.at)
      }

      if tracks.isEmpty && !output.isEmpty
      {
         tracks.append(0)
      }

      if tracks.count > SongCommands.TRACKS_MAX
      {
         throw AudioFormatError("\(name): \(tracks.count) tracks (at most \(SongCommands.TRACKS_MAX))")
      }

      if output.count > UInt16.max
      {
         throw AudioFormatError("\(name): \(output.count) bytes (targets are u16)")
      }

      return SongBytes(output, tracks: tracks)
   }

   private func refusal(_ message: String) -> AudioFormatError { AudioFormatError("\(line): \(message)") }

   private mutating func add_line(_ words: [String]) throws
   {
      let whole = words.joined(separator: " ")

      if whole.unicodeScalars.first == "@" && whole.unicodeScalars.last == ":"
      {
         let label = String(whole.unicodeScalars.dropFirst().dropLast())

         if labels.updateValue(output.count, forKey: label) != nil
         {
            throw refusal("label @\(label) defined twice")
         }

         return
      }

      let operation = words[0].uppercased()
      let arguments = Array(words.dropFirst())

      switch operation
      {
         case "TRACK":
            tracks.append(output.count)
            running = 0

         case "NOTE":
            guard let length = arguments.first else
            {
               throw refusal("NOTE <ticks> [key [vVEL [+EXTRA]]]")
            }

            running = SongCommands.NOTE + (try length_index(length))
            output.append(UInt8(running))
            try add_note_arguments(arguments.dropFirst())

         case "WAIT":
            guard arguments.count == 1 else
            {
               throw refusal("WAIT <ticks>")
            }

            output.append(UInt8(SongCommands.WAIT + (try length_index(arguments[0]))))

         case "RUN":
            try add_repeated(arguments)

         case "BYTES":
            try arguments.forEach { try add_number($0, SongAssembler.BYTE) }

         case "NOTE_OFF":
            output.append(UInt8(SongCommands.NOTE_OFF))
            try arguments.first.map { try add_key($0) }
            running = SongCommands.NOTE_OFF

         case "VAR":
            try add_variable(arguments)

         default:
            try add_command(operation, written: words[0], arguments)
      }
   }

   private mutating func add_note_arguments(_ arguments: ArraySlice<String>) throws
   {
      for (text, index) in zip(arguments, 0...)
      {
         guard index < SongCommands.NOTE_ARGUMENTS else
         {
            throw refusal("at most key, velocity and gate extra")
         }

         if index == 0
         {
            try add_key(text)
            continue
         }

         let is_marked = text.unicodeScalars.first == SongAssembler.NOTE_MARKS[index]
         try add_number(is_marked ? String(text.unicodeScalars.dropFirst()) : text, 0...SongCommands.ARGUMENT_MAX)
      }
   }

   private mutating func add_repeated(_ arguments: [String]) throws
   {
      if running == 0
      {
         throw refusal("RUN with no running command before it")
      }

      if arguments.isEmpty
      {
         throw refusal("RUN needs arguments")
      }

      if SongCommands.is_note(running)
      {
         try add_note_arguments(arguments[...])
      }
      else if running == SongCommands.NOTE_OFF
      {
         try add_key(arguments[0])
      }
      else
      {
         try arguments.forEach { try add_number($0, 0...SongCommands.ARGUMENT_MAX) }
      }
   }

   private mutating func add_variable(_ arguments: [String]) throws
   {
      let has_target = arguments.count == SongCommands.VAR_ARGUMENTS + 1

      guard has_target || arguments.count == SongCommands.VAR_ARGUMENTS else
      {
         throw refusal("VAR op addr data [@target]")
      }

      let operation = try number(arguments[0], 0...SongCommands.VAR_OPERATIONS - 1)
      output.append(UInt8(SongCommands.VAR))
      output.append(UInt8(operation))
      try add_number(arguments[1], 0...SongCommands.VAR_BYTES - 1)
      try add_number(arguments[2], SongAssembler.BYTE)

      if (operation >= SongCommands.VAR_FIRST_JUMP) != has_target
      {
         throw refusal("VAR ops \(SongCommands.VAR_FIRST_JUMP)-\(SongCommands.VAR_OPERATIONS - 1) (and only they) "
                       + "take a target")
      }

      if has_target
      {
         try add_target(arguments[SongCommands.VAR_ARGUMENTS])
      }
   }

   private mutating func add_command(_ operation: String, written: String, _ arguments: [String]) throws
   {
      if let further = SongCommands.FURTHER.firstIndex(where: { $0.name == operation })
      {
         guard arguments.count == 1 else
         {
            throw refusal("\(operation) <value>")
         }

         let bits = SongCommands.FURTHER[further].argument.size * SongAssembler.BYTE_BITS
         let value = try number(arguments[0], 0...(1 << bits) - 1)
         output += [UInt8(SongCommands.EXT), UInt8(further)]
         output += stride(from: 0, to: bits, by: SongAssembler.BYTE_BITS).map { UInt8(truncatingIfNeeded: value >> $0) }
         running = SongCommands.EXT
         return
      }

      guard let (command, known) = SongCommands.FIXED.first(where: { $0.value.name == operation }) else
      {
         throw refusal("unknown command \(JsonText.repr(written))")
      }

      guard arguments.count == known.arguments.count else
      {
         throw refusal("\(operation) takes \(known.arguments.count) argument(s)")
      }

      output.append(UInt8(command))

      for (kind, text) in zip(known.arguments, arguments)
      {
         switch kind
         {
            case .target:
               try add_target(text)

            case .signed:
               try add_number(text, SongAssembler.SIGNED)

            default:
               let is_program = command == SongCommands.PROGRAM
               try add_number(text, is_program ? 0...SongCommands.ARGUMENT_MAX : SongAssembler.BYTE)
         }
      }

      running = SongCommands.is_running(command) ? command : running
   }

   private mutating func add_target(_ text: String) throws
   {
      guard text.unicodeScalars.first == "@" else
      {
         throw refusal("a target is @label, got \(JsonText.repr(text))")
      }

      targets.append(Target(at: output.count, label: String(text.unicodeScalars.dropFirst()), line: line))
      output += [0, 0]
   }

   private mutating func add_number(_ text: String, _ range: ClosedRange<Int>) throws
   {
      output.append(UInt8(truncatingIfNeeded: try number(text, range)))
   }

   private mutating func add_key(_ text: String) throws { output.append(UInt8(try key(text))) }

   private func length_index(_ text: String) throws -> Int
   {
      let ticks = try number(text)

      guard let value = ticks.value, let index = SongCommands.LENGTHS.firstIndex(of: value) else
      {
         let lengths = SongCommands.LENGTHS.map(String.init).joined(separator: ", ")
         throw refusal("\(ticks.digits) ticks is not a length (\(lengths))")
      }

      return index
   }

   private func number(_ text: String, _ range: ClosedRange<Int>) throws -> Int
   {
      let found = try number(text)

      guard let value = found.value, range.contains(value) else
      {
         throw refusal("\(found.digits) out of \(range.lowerBound)-\(range.upperBound)")
      }

      return value
   }

   /// A number, decimal or with a prefix such as 0x, with its decimal digits. It has no value when it is too large.
   private func number(_ text: String) throws -> (value: Int?, digits: String)
   {
      guard let digits = PythonNumber.digits(text) else
      {
         throw refusal("\(JsonText.repr(text)) is not a number")
      }

      return (Int(digits), digits)
   }

   /// A key: a number, or a name such as "c4" or "f#2".
   private func key(_ text: String) throws -> Int
   {
      let found = try SongAssembler.named_key(text) ?? number(text).value ?? -1

      guard 0...SongCommands.KEY_MAX ~= found else
      {
         throw refusal("key \(JsonText.repr(text)) out of 0-\(SongCommands.KEY_MAX)")
      }

      return found
   }

   /// A key given by its name; -1 when its octave is out of range, nil when the text is no name.
   private static func named_key(_ text: String) -> Int?
   {
      var rest = Substring(text)

      guard let letter = rest.popFirst(), letter.isASCII,
            let note = KEY_LETTERS[Character(letter.lowercased())] else
      {
         return nil
      }

      let is_sharp = rest.first == "s" || rest.first == "#"
      rest = rest.dropFirst(is_sharp ? 1 : 0)
      let digits = rest.first == "-" ? rest.dropFirst() : rest

      guard !digits.isEmpty, digits.utf8.allSatisfy({ UInt8(ascii: "0")...UInt8(ascii: "9") ~= $0 }) else
      {
         return nil
      }

      guard let octave = Int(rest), abs(octave) <= SongCommands.KEY_MAX else
      {
         return -1
      }

      return (octave + 1) * SongCommands.KEYS_PER_OCTAVE + note + (is_sharp ? 1 : 0)
   }
}

/// Splits text into lines and words exactly as the engine's tools do.
enum SongText
{
   /// Everything that ends a line; the pair of "\r" and "\n" ends one line.
   private static let LINE_ENDS: Set<Unicode.Scalar> = [
      "\n", "\r", "\u{B}", "\u{C}", "\u{1C}", "\u{1D}", "\u{1E}", "\u{85}", "\u{2028}", "\u{2029}"]

   /// Separators of ASCII that count as space for the engine's tools, but not for Unicode.
   private static let SEPARATORS: ClosedRange<Unicode.Scalar> = "\u{1C}"..."\u{1F}"

   /// The lines of a text, without what ends them.
   static func lines(_ text: String) -> [Substring.UnicodeScalarView]
   {
      var lines: [Substring.UnicodeScalarView] = []
      var rest = Substring(text).unicodeScalars

      while let end = rest.firstIndex(where: LINE_ENDS.contains)
      {
         lines.append(rest[..<end])
         let next = rest.index(after: end)
         let is_pair = rest[end] == "\r" && next < rest.endIndex && rest[next] == "\n"
         rest = rest[(is_pair ? rest.index(after: next) : next)...]
      }

      return rest.isEmpty ? lines : lines + [rest]
   }

   /// The words of a line: what stands between spaces, tabs and the like.
   static func words(_ line: Substring.UnicodeScalarView) -> [String]
   {
      return line.split { $0.properties.isWhitespace || SEPARATORS ~= $0 }.map { String(Substring($0)) }
   }

   /// The words of a text.
   static func words(_ text: String) -> [String] { words(Substring(text).unicodeScalars) }
}
