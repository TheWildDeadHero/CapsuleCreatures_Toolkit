import Foundation

/// A bank of animation scripts: the scripts, what they name and their code.
struct AnimationBank
{
   /// What an operand names: a sprite's template, a task and so on.
   struct Symbol: Equatable
   {
      let kind: Int

      /// Its place in the game's table, or `UNBOUND`.
      let index: Int
      let name: String
   }

   struct Script: Equatable
   {
      let name: String

      /// Where it starts in the code.
      let address: Int
   }

   /// An operand's value.
   enum Operand: Equatable
   {
      case number(Int)
      case list([Int])

      var number: Int
      {
         if case .number(let value) = self { return value }
         return 0
      }

      var list: [Int]
      {
         if case .list(let values) = self { return values }
         return []
      }
   }

   /// A command of the code.
   struct Command: Equatable
   {
      let address: Int
      let number: Int
      let name: String
      let signature: String
      let operands: [Operand]
      let size: Int

      /// The address behind it.
      var end: Int { address + size }
   }

   /// The layout of the file.
   enum Layout
   {
      static let MAGIC = 0x4D4E4143
      static let VERSION = 1
      static let HEADER_BYTES = 44
      static let FLAG_INDEXED = 1
      static let ALIGNMENT = 4
      static let SCRIPT_BYTES = 8
      static let SYMBOL_BYTES = 8
      static let OPERATION_BYTES = 12
      static let NO_NAME = 0xFFFFFFFF
      static let UNBOUND = 0xFFFF
   }

   let is_indexed: Bool
   let scripts: [Script]
   let symbols: [Symbol]

   /// The game's own commands, by number.
   let operations: [Int: AnimationOperation]
   let code: [UInt8]

   /// The ending of scripts written as text.
   private static let TEXT_ENDING = ".canim"

   /// Reads a bank; a text is assembled first.
   static func open(_ path: String) throws -> AnimationBank
   {
      do
      {
         let bytes = try Files.read(path)

         guard path.lowercased().hasSuffix(TEXT_ENDING) else
         {
            return try AnimationBank(bytes)
         }

         guard let text = String(bytes: bytes, encoding: .utf8) else
         {
            throw ManifestError("the text is no UTF-8")
         }

         return try AnimationBank(AnimationAssembler.assemble(text, folder: Files.folder(of: path)))
      }
      catch
      {
         throw DocumentError("\(Files.name(of: path)): \(words(for: error))")
      }
   }

   /// Reads numbers one after another.
   private struct Reader
   {
      let bytes: [UInt8]
      var at: Int

      mutating func take(_ storage: AnimationOperation.Storage) -> Int
      {
         let value = (0..<storage.bytes).reduce(0) { $0 | Int(bytes[at + $1]) << ($1 * UInt8.bitWidth) }
         at += storage.bytes
         return value > storage.range.upperBound ? value - (1 << (storage.bytes * UInt8.bitWidth)) : value
      }

      mutating func half() -> Int { take(.HALF) }
      mutating func word() -> Int { take(.WORD) }
   }

   init(_ bytes: [UInt8]) throws
   {
      guard bytes.count >= Layout.HEADER_BYTES else
      {
         throw ManifestError("shorter than the header")
      }

      var header = Reader(bytes: bytes, at: 0)

      guard header.word() == Layout.MAGIC else
      {
         throw ManifestError("not an animation bank (magic)")
      }

      let version = header.half()

      guard version == Layout.VERSION else
      {
         throw ManifestError("version \(version), this tool reads \(Layout.VERSION)")
      }

      is_indexed = header.half() & Layout.FLAG_INDEXED != 0
      let counts = (scripts: header.half(), symbols: header.half(), operations: header.half())
      _ = header.half()
      let (scripts_at, symbols_at, operations_at) = (header.word(), header.word(), header.word())
      let (code_at, code_size, strings_at, strings_size) = (header.word(), header.word(), header.word(), header.word())

      let sections = [(scripts_at, counts.scripts * Layout.SCRIPT_BYTES),
                      (symbols_at, counts.symbols * Layout.SYMBOL_BYTES),
                      (operations_at, counts.operations * Layout.OPERATION_BYTES), (code_at, code_size),
                      (strings_at, strings_size)]

      for (at, size) in sections where at % Layout.ALIGNMENT != 0 || at + size > bytes.count
      {
         throw ManifestError("section at \(at) (\(size) bytes) misaligned or past the bank")
      }

      let strings = bytes[strings_at..<strings_at + strings_size]

      func string(_ offset: Int) throws -> String
      {
         guard offset != Layout.NO_NAME else
         {
            return ""
         }

         guard offset < strings.count, let end = strings[(strings_at + offset)...].firstIndex(of: 0) else
         {
            throw ManifestError("string offset \(offset) past the strings")
         }

         let text = strings[(strings_at + offset)..<end]

         guard text.allSatisfy({ $0 <= UInt8(ascii: "\u{7F}") }) else
         {
            throw ManifestError("a name isn't plain ASCII text")
         }

         return String(decoding: text, as: UTF8.self)
      }

      var reader = Reader(bytes: bytes, at: scripts_at)
      scripts = try (0..<counts.scripts).map { _ in
         let address = reader.word()
         return Script(name: try string(reader.word()), address: address)
      }

      reader.at = symbols_at
      symbols = try (0..<counts.symbols).map { _ in
         let kind = reader.take(.BYTE)
         _ = reader.take(.BYTE)
         let index = reader.half()
         return Symbol(kind: kind, index: index, name: try string(reader.word()))
      }

      reader.at = operations_at
      var found: [Int: AnimationOperation] = [:]

      for _ in 0..<counts.operations
      {
         // The number is followed by three unused bytes.
         let number = reader.word() & AnimationOperation.LAST
         let name = try string(reader.word())
         found[number] = AnimationOperation(name: name, signature: try string(reader.word()))
      }

      operations = found
      code = Array(bytes[code_at..<code_at + code_size])
   }

   // -- the code -----------------------------------------------------------------------------------------------------

   /// The command of a number, or nil.
   func operation(_ number: Int) -> AnimationOperation?
   {
      let generic = AnimationOperation.GENERIC
      return generic.indices.contains(number) ? generic[number] : operations[number]
   }

   /// The command at an address.
   func command(at address: Int) throws -> Command
   {
      guard address < code.count else
      {
         throw ManifestError("address \(address) past the code")
      }

      let number = Int(code[address])
      let shown = HexText.of(number, digits: 1)

      guard let operation = operation(number) else
      {
         throw ManifestError("unknown opcode \(shown) at \(address)")
      }

      var reader = Reader(bytes: code, at: address + 1)

      let operands = try operation.signature.map { letter -> Operand in
         if letter == AnimationOperation.ARGUMENTS
         {
            return .list(try AnimationBank.arguments(&reader, address))
         }

         guard let storage = AnimationOperation.storage(letter) else
         {
            throw ManifestError("opcode \(shown) has unknown operand letter \(JsonText.repr(String(letter)))")
         }

         guard reader.at + storage.bytes <= code.count else
         {
            throw ManifestError("command at \(address) runs past the code")
         }

         return .number(reader.take(storage))
      }

      return Command(address: address, number: number, name: operation.name, signature: operation.signature,
                     operands: operands, size: reader.at - address)
   }

   private static func arguments(_ reader: inout Reader, _ address: Int) throws -> [Int]
   {
      guard reader.at < reader.bytes.count else
      {
         throw ManifestError("argument list past the code at \(address)")
      }

      let count = reader.take(.BYTE)
      let storage = AnimationOperation.Storage.SIGNED_HALF

      guard count <= AnimationOperation.MAX_ARGUMENTS, reader.at + count * storage.bytes <= reader.bytes.count else
      {
         throw ManifestError("bad argument list at \(address)")
      }

      return (0..<count).map { _ in reader.take(storage) }
   }

   /// Every command, in order.
   func commands() throws -> [Command]
   {
      var commands: [Command] = []

      while commands.last?.end ?? 0 < code.count
      {
         commands.append(try command(at: commands.last?.end ?? 0))
      }

      return commands
   }

   /// What is wrong with the bank: addresses inside a command, unknown or wrong symbols.
   func problems() -> [String]
   {
      let commands: [Command]

      do
      {
         commands = try self.commands()
      }
      catch
      {
         return [words(for: error)]
      }

      let starts = Set(commands.map(\.address))
      let from_scripts = scripts.filter { !starts.contains($0.address) }.map {
         "script \(JsonText.repr($0.name)) starts at \($0.address), not on a command"
      }

      let from_commands = commands.flatMap { command in
         zip(command.signature, command.operands).compactMap { letter, operand in
            operand_problem(letter, operand.number, starts).map { "\(command.name) at \(command.address): \($0)" }
         }
      }

      let unbound = symbols.enumerated().filter { is_indexed && $1.index == Layout.UNBOUND }.map { i, symbol in
         "indexed bank: symbol \(i) (\(AnimationBank.kind_name(symbol.kind)) \(JsonText.repr(symbol.name))) has no " +
         "index"
      }

      return from_scripts + from_commands + unbound
   }

   private func operand_problem(_ letter: Character, _ value: Int, _ starts: Set<Int>) -> String?
   {
      if letter == AnimationOperation.ADDRESS
      {
         return starts.contains(value) ? nil : "address \(value) is not on a command"
      }

      guard let kind = AnimationOperation.KIND_LETTERS.firstIndex(of: letter) else
      {
         return nil
      }

      guard symbols.indices.contains(value) else
      {
         return "symbol \(value) past the symbol table"
      }

      return symbols[value].kind == kind ? nil : "symbol \(value) is not a \(AnimationBank.kind_name(kind))"
   }

   private static func kind_name(_ kind: Int) -> String
   {
      return AnimationOperation.KINDS.indices.contains(kind) ? AnimationOperation.KINDS[kind] : "kind \(kind)"
   }

   /// A command's operands in words: symbols by name, addresses in hexadecimal.
   func operand_words(_ command: Command) -> String
   {
      return zip(command.signature, command.operands).map { letter, operand in
         switch letter
         {
            case AnimationOperation.ARGUMENTS:
               return "[" + operand.list.map(String.init).joined(separator: ", ") + "]"

            case AnimationOperation.ADDRESS:
               return "@" + HexText.of(operand.number)

            default:
               let is_symbol = AnimationOperation.KIND_LETTERS.contains(letter) &&
                               symbols.indices.contains(operand.number)
               return is_symbol ? "\(letter):\(symbols[operand.number].name)" : "\(operand.number)"
         }
      }.joined(separator: " ")
   }
}
