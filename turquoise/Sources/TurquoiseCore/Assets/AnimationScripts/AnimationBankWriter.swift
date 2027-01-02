/// Builds a bank of animation scripts and writes it as the engine reads it.
struct AnimationBankWriter
{
   private typealias Layout = AnimationBank.Layout

   private struct Symbol
   {
      let kind: Int
      let name: String
      var index: Int?
   }

   /// A label an address waits for.
   private struct Address
   {
      let place: Int
      let label: String
   }

   private static let RESERVED: UInt8 = 0

   private var symbols: [Symbol] = []
   private var operations: [Int: AnimationOperation] = [:]
   private var numbers: [String: Int] = [:]
   private var scripts: [(name: String, label: String)] = []
   private var labels: [String: Int] = [:]
   private var addresses: [Address] = []
   private var code: [UInt8] = []

   private static func bytes(_ value: Int, _ storage: AnimationOperation.Storage) throws -> [UInt8]
   {
      guard storage.range.contains(value) else
      {
         throw ManifestError("value \(value) outside \(storage.range.lowerBound)..\(storage.range.upperBound)")
      }

      return (0..<storage.bytes).map { UInt8(truncatingIfNeeded: value >> ($0 * UInt8.bitWidth)) }
   }

   // -- declaring ----------------------------------------------------------------------------------------------------

   /// Adds a symbol unless there is one of the name, and gives its place.
   /// - Parameter index: its place in the game's table; nil: not known yet.
   @discardableResult
   mutating func symbol(_ kind: Int, _ name: String, index: Int? = nil) throws -> Int
   {
      guard let place = symbols.firstIndex(where: { $0.kind == kind && $0.name == name }) else
      {
         guard symbols.count <= UInt16.max else
         {
            throw ManifestError("too many symbols")
         }

         symbols.append(Symbol(kind: kind, name: name, index: index))
         return symbols.count - 1
      }

      if let index
      {
         if let known = symbols[place].index, known != index
         {
            throw ManifestError("symbol \(JsonText.repr(name)) given two indices (\(known), \(index))")
         }

         symbols[place].index = index
      }

      return place
   }

   /// Declares a command of the game.
   mutating func declare(_ number: Int, _ operation: AnimationOperation) throws
   {
      let shown = HexText.of(number, digits: 1)
      let (first, last) = (AnimationOperation.FIRST_GAME, AnimationOperation.LAST)

      guard (first...last).contains(number) else
      {
         throw ManifestError("game opcode \(shown) outside " +
                             "\(HexText.of(first, digits: 1))-\(HexText.of(last, digits: 1))")
      }

      guard !AnimationOperation.GENERIC.contains(where: { $0.name == operation.name }) else
      {
         throw ManifestError("game opcode name \(JsonText.repr(operation.name)) is a generic command's")
      }

      if let letter = operation.signature.first(where: {
         $0 != AnimationOperation.ARGUMENTS && AnimationOperation.storage($0) == nil
      })
      {
         throw ManifestError("unknown operand letter \(JsonText.repr(String(letter))) in signature " +
                             JsonText.repr(operation.signature))
      }

      guard operations[number].map({ $0 == operation }) != false else
      {
         throw ManifestError("opcode \(shown) declared twice")
      }

      operations[number] = operation
      numbers[operation.name] = number
   }

   /// Names the address of the next command.
   mutating func label(_ name: String) throws
   {
      guard labels[name] == nil else
      {
         throw ManifestError("label \(JsonText.repr(name)) defined twice")
      }

      labels[name] = code.count
   }

   /// Starts a script at a label; nil: at the next command.
   mutating func script(_ name: String, at label: String? = nil) throws
   {
      if label == nil, labels[name] == nil
      {
         try self.label(name)
      }

      guard scripts.count < UInt16.max else
      {
         throw ManifestError("too many scripts")
      }

      scripts.append((name, label ?? name))
   }

   // -- commands -----------------------------------------------------------------------------------------------------

   /// An operand as it is written.
   enum Operand
   {
      case number(Int)
      case list([Int])
      case label(String)
      case symbol(String)
   }

   /// The number and the signature of a command.
   func command(_ name: String) throws -> (number: Int, signature: String)
   {
      if let number = AnimationOperation.GENERIC.firstIndex(where: { $0.name == name })
      {
         return (number, AnimationOperation.GENERIC[number].signature)
      }

      guard let number = numbers[name], let operation = operations[number] else
      {
         throw ManifestError("unknown command \(JsonText.repr(name))")
      }

      return (number, operation.signature)
   }

   /// Writes a command with an operand for each letter of its signature.
   mutating func write(_ command: (number: Int, signature: String), _ operands: [Operand]) throws
   {
      var written = [UInt8(command.number)]

      for (letter, operand) in zip(command.signature, operands)
      {
         switch operand
         {
            case .number(let value):
               written += try AnimationBankWriter.bytes(value, AnimationOperation.storage(letter) ?? .WORD)

            case .list(let values):
               guard values.count <= AnimationOperation.MAX_ARGUMENTS else
               {
                  throw ManifestError("argument list must be a list of at most \(AnimationOperation.MAX_ARGUMENTS) " +
                                      "values, got \(JsonText.repr(.integers(values)))")
               }

               written.append(UInt8(values.count))
               written += try values.flatMap { try AnimationBankWriter.bytes($0, .SIGNED_HALF) }

            case .label(let name):
               addresses.append(Address(place: code.count + written.count, label: name))
               written += try AnimationBankWriter.bytes(0, .WORD)

            case .symbol(let name):
               let kind = AnimationOperation.KIND_LETTERS.firstIndex(of: letter) ?? 0
               written += try AnimationBankWriter.bytes(symbol(kind, name), .HALF)
         }
      }

      code += written
   }

   // -- the file -----------------------------------------------------------------------------------------------------

   private static func align(_ size: Int) -> Int
   {
      return (size + Layout.ALIGNMENT - 1) / Layout.ALIGNMENT * Layout.ALIGNMENT
   }

   /// Gives every symbol without one the first free place in its game's table.
   private mutating func number_symbols()
   {
      for kind in AnimationOperation.KINDS.indices
      {
         var taken = Set(symbols.filter { $0.kind == kind }.compactMap(\.index))
         var next = 0

         for i in symbols.indices where symbols[i].kind == kind && symbols[i].index == nil
         {
            while !taken.insert(next).inserted
            {
               next += 1
            }

            symbols[i].index = next
         }
      }
   }

   /// The bank's bytes.
   mutating func build(is_indexed: Bool) throws -> [UInt8]
   {
      for address in addresses
      {
         guard let target = labels[address.label] else
         {
            throw ManifestError("undefined label \(JsonText.repr(address.label))")
         }

         let bytes = try AnimationBankWriter.bytes(target, .WORD)
         code.replaceSubrange(address.place..<address.place + bytes.count, with: bytes)
      }

      if is_indexed
      {
         number_symbols()
      }

      var strings: [UInt8] = []
      var offsets: [String: Int] = [:]

      func string(_ text: String) throws -> [UInt8]
      {
         if offsets[text] == nil
         {
            guard text.utf8.allSatisfy({ $0 <= UInt8(ascii: "\u{7F}") }) else
            {
               throw ManifestError("the name \(JsonText.repr(text)) isn't plain ASCII text")
            }

            offsets[text] = strings.count
            strings += Array(text.utf8) + [0]
         }

         return try AnimationBankWriter.bytes(offsets[text] ?? 0, .WORD)
      }

      let script_bytes = try scripts.flatMap { name, label -> [UInt8] in
         guard let start = labels[label] else
         {
            throw ManifestError("script \(JsonText.repr(name)) starts at undefined label \(JsonText.repr(label))")
         }

         return try AnimationBankWriter.bytes(start, .WORD) + string(name)
      }

      let symbol_bytes = try symbols.flatMap { symbol in
         try [UInt8(symbol.kind), AnimationBankWriter.RESERVED] +
             AnimationBankWriter.bytes(symbol.index ?? Layout.UNBOUND, .HALF) + string(symbol.name)
      }

      let operation_bytes = try operations.sorted { $0.key < $1.key }.flatMap { number, operation in
         try AnimationBankWriter.bytes(number, .WORD) + string(operation.name) + string(operation.signature)
      }

      return try AnimationBankWriter.file([script_bytes, symbol_bytes, operation_bytes, code, strings],
                                          counts: [scripts.count, symbols.count, operations.count], is_indexed)
   }

   /// Puts the header before the sections, each on a boundary.
   private static func file(_ sections: [[UInt8]], counts: [Int], _ is_indexed: Bool) throws -> [UInt8]
   {
      var starts: [Int] = []

      for (i, _) in sections.enumerated()
      {
         starts.append(i == 0 ? Layout.HEADER_BYTES : align(starts[i - 1] + sections[i - 1].count))
      }

      // The header gives the sizes of the last two sections, those of the others follow from their counts.
      let halves = [Layout.VERSION, is_indexed ? Layout.FLAG_INDEXED : 0] + counts + [0]
      let words = starts.enumerated().flatMap { i, start in i < counts.count ? [start] : [start, sections[i].count] }
      var file = try bytes(Layout.MAGIC, .WORD) + halves.flatMap { try bytes($0, .HALF) } +
                 words.flatMap { try bytes($0, .WORD) }

      for (start, section) in zip(starts, sections)
      {
         file += Array(repeating: 0, count: start - file.count) + section
      }

      return file + Array(repeating: 0, count: align(file.count) - file.count)
   }
}
