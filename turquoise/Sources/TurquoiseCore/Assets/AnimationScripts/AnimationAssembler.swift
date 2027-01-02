import Foundation

/// Assembles animation scripts written as text into a bank.
struct AnimationAssembler
{
   private static let COMMENT: Character = "#"
   private static let INDEXED = ".indexed"

   private var writer = AnimationBankWriter()

   /// The folder the manifests a text names lie in.
   private let folder: String

   private init(folder: String)
   {
      self.folder = folder
   }

   /// The bank's bytes.
   static func assemble(_ text: String, folder: String) throws -> [UInt8]
   {
      var assembler = AnimationAssembler(folder: folder)
      var is_indexed = false

      for (i, raw) in text.split(omittingEmptySubsequences: false, whereSeparator: \.isNewline).enumerated()
      {
         let line = String(raw.prefix { $0 != COMMENT }).trimmed

         if line == INDEXED
         {
            is_indexed = true
         }
         else if !line.isEmpty
         {
            do
            {
               try assembler.read(line)
            }
            catch
            {
               throw ManifestError("line \(i + 1): \(words(for: error))")
            }
         }
      }

      return try assembler.writer.build(is_indexed: is_indexed)
   }

   /// The parts of a line: a list in brackets and a text in quotes are one each.
   private static func parts(_ line: String) -> [String]
   {
      let pairs: [Character: Character] = ["[": "]", "\"": "\""]
      var parts: [String] = []
      var rest = Substring(line)

      while let first = rest.first
      {
         if first.isWhitespace
         {
            rest = rest.dropFirst()
            continue
         }

         let last = pairs[first].flatMap { rest.dropFirst().firstIndex(of: $0) }
         let end = last.map { rest.index(after: $0) } ?? rest.firstIndex(where: \.isWhitespace) ?? rest.endIndex
         parts.append(String(rest[..<end]))
         rest = rest[end...]
      }

      return parts
   }

   private static func number(_ text: String) throws -> Int
   {
      guard let number = PythonNumber.parse(text) else
      {
         throw ManifestError("\(JsonText.repr(text)) is no number")
      }

      return number
   }

   private static func unquoted(_ text: String) -> String
   {
      return text.trimmingCharacters(in: CharacterSet(charactersIn: "\""))
   }

   private mutating func read(_ line: String) throws
   {
      if line.hasSuffix(":"), !line.contains(" ")
      {
         return try writer.label(String(line.dropLast()))
      }

      let parts = AnimationAssembler.parts(line)
      let (head, rest) = (parts[0], Array(parts.dropFirst()))

      switch head
      {
         case ".manifest":
            let paths = rest.map { Files.join(folder, AnimationAssembler.unquoted($0)) }

            for found in ExtensionManifest.animation_signatures(try ExtensionManifest.load_all(paths))
            {
               try writer.declare(found.id, AnimationOperation(name: found.name, signature: found.signature))
            }

         case ".opcode":
            try need(rest, 2...Int.max, "a number, a name and a signature")
            let signature = rest.count > 2 ? AnimationAssembler.unquoted(rest[2]) : ""
            try writer.declare(AnimationAssembler.number(rest[0]),
                               AnimationOperation(name: rest[1], signature: signature))

         case ".symbol":
            try need(rest, 2...Int.max, "a kind and a name")

            guard let kind = AnimationOperation.KINDS.firstIndex(of: rest[0]) else
            {
               throw ManifestError("a symbol's kind is one of \(AnimationOperation.KINDS.joined(separator: ", "))")
            }

            try writer.symbol(kind, rest[1], index: rest.count > 2 ? AnimationAssembler.number(rest[2]) : nil)

         case ".script":
            try need(rest, 1...Int.max, "a name")
            try writer.script(rest[0])

         case ".entry":
            try need(rest, 2...2, "a name and a label")
            try writer.script(AnimationAssembler.unquoted(rest[0]), at: rest[1])

         default:
            try read_command(head, rest)
      }
   }

   private func need(_ values: [String], _ count: ClosedRange<Int>, _ what: String) throws
   {
      guard count.contains(values.count) else
      {
         throw ManifestError("the line needs \(what)")
      }
   }

   private mutating func read_command(_ name: String, _ values: [String]) throws
   {
      let command = try writer.command(name)
      let operands = try zip(command.signature, values).map(AnimationAssembler.operand)

      guard values.count == command.signature.count else
      {
         throw ManifestError("\(name) takes \(command.signature.count) operands, got \(values.count)")
      }

      try writer.write(command, operands)
   }

   private static func operand(_ letter: Character, _ text: String) throws -> AnimationBankWriter.Operand
   {
      if letter == AnimationOperation.ARGUMENTS
      {
         let inner = text.trimmingCharacters(in: CharacterSet(charactersIn: "[]")).trimmed
         let values = inner.isEmpty ? [] : inner.components(separatedBy: ",")
         return .list(try values.map { try number($0.trimmed) })
      }

      if letter == AnimationOperation.ADDRESS
      {
         return is_number(text) ? .number(try number(text)) : .label(text)
      }

      guard AnimationOperation.KIND_LETTERS.contains(letter) else
      {
         return .number(try number(text))
      }

      let prefix = "\(letter):"

      guard text.hasPrefix(prefix), text.count > prefix.count else
      {
         throw ManifestError("operand \(JsonText.repr(text)) must be \(prefix)name")
      }

      return .symbol(String(text.dropFirst(prefix.count)))
   }

   /// Whether a text is a number and not a label.
   private static func is_number(_ text: String) -> Bool
   {
      let digits = text.hasPrefix("-") ? text.dropFirst() : Substring(text)

      if digits.lowercased().hasPrefix("0x")
      {
         let rest = digits.dropFirst(2)
         return !rest.isEmpty && rest.allSatisfy { $0.isASCII && $0.isHexDigit }
      }

      return !digits.isEmpty && digits.allSatisfy { $0.isASCII && $0.isNumber }
   }
}
