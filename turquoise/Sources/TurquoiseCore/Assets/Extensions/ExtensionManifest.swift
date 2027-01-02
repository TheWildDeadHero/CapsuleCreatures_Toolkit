import Foundation

/// An operand of an operation.
struct ExtensionOperand
{
   /// Its name: a text, unless the manifest is odd.
   let name: Json
   let type: String

   /// Its place after the operation's byte, or nil behind a list of arguments.
   let at: Int?

   var kind: ExtensionWords.OperandType? { ExtensionWords.OPERANDS[type] }
}

/// An operation a game adds to one of the engine's machines.
struct ExtensionOperation
{
   let id: Int
   let name: String
   let kind: ExtensionWords.Kind
   let operands: [ExtensionOperand]

   /// Bytes of the command, or nil when they vary.
   let size: Int?

   /// The entry in the manifest.
   let source: JsonObject

   let owner: String
   let tier: Int
   let waits: Bool

   /// The ids of the glitches it reproduces.
   let glitches: [String]

   /// Whether it replaces one of the machine's own operations.
   let replaces_own: Bool

   /// A native's C++ function and why it has to be one; empty for others.
   var symbol = ""
   var reason = ""

   /// Whether the game has the native; a stand-in answers for those it lacks.
   var is_implemented = true

   /// An alias's steps, or those of the alias a native may become. They are objects once the manifest is checked.
   var steps: [Json] = []

   /// How sure it is that a native could be its alias; empty without one.
   var parity = ""

   /// Its number as lists show it.
   var number: String { HexText.of(id, digits: HexText.BYTE) }
}

/// A manifest of the operations a game adds to a machine.
struct ExtensionManifest
{
   let path: String
   let machine: String
   let table: String
   let name: String

   /// The numbers it claims.
   let space: ClosedRange<Int>
   let source: JsonObject
   let dispatch: JsonObject

   /// The names of its references.
   let references: Set<String>

   /// Its operations in the file's order, and those chosen by an operand of one of them.
   private(set) var operations: [ExtensionOperation] = []
   private(set) var inner_operations: [ExtensionOperation] = []

   private static let FIRST_GAME_ANIMATION = 0x40
   private static let STEPS = "expands"
   private static let NAME = try! NSRegularExpression(pattern: "^[A-Za-z_][A-Za-z0-9_:]*$")

   /// The name of its table.
   var key: String { ExtensionWords.table_key(machine, table) }

   var file_name: String { Files.name(of: path) }

   /// Whether it lists the script machine's native functions.
   var has_script_natives: Bool { machine == ExtensionWords.SCRIPT && table == ExtensionWords.NATIVE_TABLE }

   /// Reads and checks a manifest.
   init(_ path: String) throws
   {
      try self.init(JsonText.load(path), path)
   }

   init(_ source: JsonObject, _ path: String) throws
   {
      let where_ = Files.name(of: path)

      guard source["schema"] == .string(ExtensionWords.SCHEMA) else
      {
         throw ManifestError("\(where_): schema must be \(ExtensionWords.SCHEMA)")
      }

      guard let machine = source.text("vm"), ExtensionWords.MACHINES.contains(machine) else
      {
         throw ManifestError("\(where_): vm must be one of \(ExtensionWords.MACHINES.joined(separator: ", "))")
      }

      let table = source.get("table", missing: .string(ExtensionWords.MAIN_TABLE)).words
      let most = ExtensionWords.most(machine, table)
      let space = try ManifestValues.child(source, "space", where_)
      let (first_value, last_value) = (space.get("first", missing: 0), space.get("last", missing: .int(most)))

      guard let first = ManifestValues.whole(first_value), let last = ManifestValues.whole(last_value), first >= 0,
            first <= last, last <= most else
      {
         throw ManifestError("\(where_): opcode space \(first_value.words)-\(last_value.words) out of range")
      }

      let references = try ManifestValues.child(source, "refs", where_)

      for (name, value) in references.entries
      {
         if let fields = value.object
         {
            try MachineReference.check(fields, "\(where_): \(name)")
         }
         else
         {
            _ = try ManifestValues.number(value, "\(where_): \(name)")
         }
      }

      let stem = where_.hasSuffix(".json") ? String(where_.dropLast(".json".count)) : where_
      (self.path, self.source, self.machine, self.table) = (path, source, machine, table)
      name = source.get("name", missing: .string(stem)).words
      self.space = first...last
      let is_empty = source["dispatch"].array?.count == 0 || source["dispatch"].text?.isEmpty == true
      dispatch = is_empty ? JsonObject() : try ManifestValues.child(source, "dispatch", where_)
      self.references = Set(references.keys)

      for entry in try ManifestValues.items(source, "ops", where_)
      {
         try add(ManifestValues.object(entry, where_), where_)
      }

      for operation in operations where operation.kind == .alias || !operation.steps.isEmpty
      {
         try check_steps(operation, "\(where_): op \(operation.name)")
      }
   }

   /// Reads manifests that are used together: no two may claim the same numbers.
   static func load_all(_ paths: [String]) throws -> [ExtensionManifest]
   {
      let manifests = try paths.map { try ExtensionManifest($0) }

      for (i, a) in manifests.enumerated()
      {
         for b in manifests[(i + 1)...] where a.key == b.key
         {
            let names = "\(a.file_name) and \(b.file_name) both"

            if a.space.overlaps(b.space)
            {
               let shared = a.space.clamped(to: b.space)
               let (first, last) = (HexText.of(shared.lowerBound, digits: HexText.BYTE),
                                    HexText.of(shared.upperBound, digits: HexText.BYTE))
               throw ManifestError("\(names) claim \(a.machine) opcodes \(first)-\(last)")
            }

            if let clash = Set(a.operations.map(\.id)).intersection(b.operations.map(\.id)).min()
            {
               throw ManifestError("\(names) declare \(a.machine) opcode \(HexText.of(clash, digits: HexText.BYTE))")
            }
         }
      }

      return manifests
   }

   /// The names and signatures of the operations manifests add to animation scripts, by number.
   static func animation_signatures(_ manifests: [ExtensionManifest]) -> [(id: Int, name: String, signature: String)]
   {
      let found = manifests.filter { $0.key == ExtensionWords.ANIMATION }.flatMap(\.operations)

      return found.filter { $0.id >= FIRST_GAME_ANIMATION }.sorted { $0.id < $1.id }.map { operation in
         (operation.id, operation.name, operation.operands.map { $0.kind?.letter ?? "" }.joined())
      }
   }

   // -- operations ---------------------------------------------------------------------------------------------------

   private mutating func add(_ entry: JsonObject, _ where_: String) throws
   {
      let operation = try read_operation(entry, where_)
      let label = "\(where_): op \(operation.name) (\(operation.number))"

      guard !operations.contains(where: { $0.id == operation.id || $0.name == operation.name }) else
      {
         throw ManifestError("\(label) is a duplicate id or name")
      }

      let is_own = machine == ExtensionWords.ANIMATION && operation.id < ExtensionManifest.FIRST_GAME_ANIMATION

      guard !is_own || operation.replaces_own else
      {
         throw ManifestError("\(label) is a generic opcode: mark it override")
      }

      guard is_own || space.contains(operation.id) else
      {
         let (first, last) = (HexText.of(space.lowerBound, digits: HexText.BYTE),
                              HexText.of(space.upperBound, digits: HexText.BYTE))
         throw ManifestError("\(label) lies outside the space \(first)-\(last)")
      }

      operations.append(operation)

      if !entry["sub_ops"].is_null
      {
         try add_inner(ManifestValues.object(entry["sub_ops"], label), of: operation, where_)
      }
   }

   /// Reads the operations an operand of another one chooses from.
   private mutating func add_inner(_ table: JsonObject, of parent: ExtensionOperation, _ where_: String) throws
   {
      guard parent.operands.contains(where: { $0.name == table["selector"] }) else
      {
         throw ManifestError("\(where_): op \(parent.name): sub_ops selector \(JsonText.repr(table["selector"])) is " +
                             "not " +
                             "one of its operands")
      }

      var taken: Set<Int> = []

      for entry in try ManifestValues.items(table, "ops", where_)
      {
         let label = "\(where_): \(parent.name)"
         let operation = try read_operation(ManifestValues.object(entry, label), label)

         guard taken.insert(operation.id).inserted else
         {
            throw ManifestError("\(label): sub-op id \(operation.id) twice")
         }

         inner_operations.append(operation)
      }
   }

   private func read_operation(_ entry: JsonObject, _ where_: String) throws -> ExtensionOperation
   {
      let most = ExtensionWords.most(machine, table)

      guard let name = entry.text("name"), !name.isEmpty, let id = ManifestValues.whole(entry["id"]),
            (0...most).contains(id) else
      {
         throw ManifestError("\(where_): an op needs a name and an id 0-\(most) (\(JsonText.repr(.object(entry))))")
      }

      let label = "\(where_): op \(name) (\(HexText.of(id, digits: HexText.BYTE)))"

      guard let kind = entry.text("kind").flatMap(ExtensionWords.Kind.init) else
      {
         throw ManifestError("\(label): kind must be one of \(ExtensionWords.Kind.LISTED)")
      }

      let (operands, size) = try read_operands(entry, label)
      let tier = entry.get("tier", missing: source.get("tier", missing: 0))
      var operation = ExtensionOperation(
         id: id, name: name, kind: kind, operands: operands, size: size, source: entry,
         owner: entry.get("owner", missing: source.get("owner", missing: "")).words,
         tier: try ManifestValues.number(tier, "\(label): tier"), waits: entry["waits"].is_truthy,
         glitches: try ManifestValues.items(entry, "glitch", label).map(\.words),
         replaces_own: entry["override"].is_truthy)

      switch kind
      {
         case .generic:
            guard machine == ExtensionWords.SCRIPT else
            {
               throw ManifestError("\(label): only the \(ExtensionWords.SCRIPT) VM's manifests declare generic ops")
            }

         case .native:
            try read_native(entry, &operation, label)

         case .alias:
            operation.steps = try ManifestValues.items(entry, ExtensionManifest.STEPS, label)

            guard !operation.steps.isEmpty else
            {
               throw ManifestError("\(label): an alias needs its steps (expands)")
            }

            guard size != nil else
            {
               throw ManifestError("\(label): an alias needs a fixed operand layout (no args list)")
            }
      }

      return operation
   }

   private func read_operands(_ entry: JsonObject, _ where_: String) throws -> ([ExtensionOperand], size: Int?)
   {
      var operands: [ExtensionOperand] = []
      var at: Int? = 1

      for (i, value) in try ManifestValues.items(entry, "operands", where_).enumerated()
      {
         let own_name = Json.string("op\(i + 1)")
         let fields = value.text == nil ? try ManifestValues.object(value, where_) : nil
         let name = fields?.get("name", missing: own_name) ?? own_name
         let type = fields?["type"] ?? value

         guard let word = type.text, let kind = ExtensionWords.OPERANDS[word] else
         {
            throw ManifestError("\(where_): operand \(JsonText.repr(name)) has an unknown type \(JsonText.repr(type))")
         }

         guard !operands.contains(where: { $0.name == name }) else
         {
            throw ManifestError("\(where_): two operands are named \(JsonText.repr(name))")
         }

         operands.append(ExtensionOperand(name: name, type: word, at: at))
         at = word == ExtensionWords.ARGUMENT_LIST ? nil : at.map { $0 + kind.bytes }
      }

      return (operands, at)
   }

   private func read_native(_ entry: JsonObject, _ operation: inout ExtensionOperation, _ label: String) throws
   {
      // A script native is found in the game's sources by its own name unless it gives another.
      let symbol = entry.get("symbol", missing: has_script_natives ? .string(operation.name) : .null).text ?? ""

      guard ExtensionManifest.NAME.firstMatch(in: symbol, range: NSRange(symbol.startIndex..., in: symbol)) != nil else
      {
         throw ManifestError("\(label): a native needs its C++ symbol")
      }

      operation.symbol = symbol
      operation.reason = entry.get("reason", missing: "").words.trimmed
      operation.is_implemented = entry.get("implemented", missing: true).is_truthy

      guard !operation.reason.isEmpty else
      {
         throw ManifestError("\(label): a native needs a reason (why no generic op or alias works)")
      }

      if !entry["candidate"].is_null
      {
         let candidate = try ManifestValues.object(entry["candidate"], label)
         operation.steps = try ManifestValues.items(candidate, ExtensionManifest.STEPS, label)
         operation.parity = candidate.get("parity", missing: .string(ExtensionWords.PENDING)).text ?? ""

         guard ExtensionWords.PARITIES.contains(operation.parity) else
         {
            let parities = ExtensionWords.PARITIES.joined(separator: ", ")
            throw ManifestError("\(label): candidate parity must be one of \(parities)")
         }
      }
   }

   // -- steps --------------------------------------------------------------------------------------------------------

   private func check_steps(_ operation: ExtensionOperation, _ label: String) throws
   {
      for value in operation.steps
      {
         let step = try ManifestValues.object(value, label)

         guard let name = step.text("op"), let rules = ExtensionWords.STEPS[name] else
         {
            throw ManifestError("\(label): unknown step \(JsonText.repr(step["op"]))")
         }

         let runs = machine == ExtensionWords.BATTLE || (machine == ExtensionWords.ANIMATION && !rules.is_battle_only)

         guard runs else
         {
            throw ManifestError("\(label): the \(machine) VM does not run step \(JsonText.repr(name))")
         }

         let given = try ManifestValues.items(step, "args", label).map(\.words)

         if let unknown = given.first(where: { !rules.parameters.contains($0) })
         {
            throw ManifestError("\(label): step \(name) has no parameter \(JsonText.repr(unknown))")
         }

         let arguments = step["args"].object ?? JsonObject()

         for parameter in rules.parameters
         {
            guard arguments.has(parameter) else
            {
               throw ManifestError("\(label): step \(name) needs \(JsonText.repr(parameter))")
            }

            try check_argument(operation, parameter, arguments[parameter], "\(label): \(parameter)")
         }

         _ = try ManifestValues.child(step, "args", label)

         let width = ManifestValues.whole(step.get("width", missing: 1))

         guard !rules.has_width || width.map(ExtensionWords.WIDTHS.contains) == true else
         {
            let widths = ExtensionWords.WIDTHS.map(String.init).joined(separator: ", ")
            throw ManifestError("\(label): step \(name): width must be one of (\(widths))")
         }

         if let mode = rules.mode, step.text(mode.key).map(mode.words.contains) != true
         {
            throw ManifestError("\(label): step \(name): \(mode.key) must be one of " +
                                "\(mode.words.joined(separator: ", "))")
         }
      }
   }

   private func check_argument(_ operation: ExtensionOperation, _ parameter: String, _ value: Json,
                               _ label: String) throws
   {
      let wants_reference = ExtensionWords.REFERENCE_PARAMETERS.contains(parameter)
      let wants_code = ExtensionWords.CODE_PARAMETERS.contains(parameter)

      if value.text != nil
      {
         let shown = JsonText.repr(value)

         guard let operand = operation.operands.first(where: { $0.name == value }) else
         {
            throw ManifestError("\(label): no operand named \(shown)")
         }

         guard let argument = operand.kind?.argument, operand.at != nil else
         {
            throw ManifestError("\(label): operand \(shown) (\(operand.type)) cannot be a step argument")
         }

         guard !wants_reference || argument == .reference else
         {
            throw ManifestError("\(label): operand \(shown) must be a ref")
         }

         guard !wants_code || argument == .code else
         {
            throw ManifestError("\(label): operand \(shown) must be code")
         }
      }
      else if let fields = value.object, fields.has("ref")
      {
         guard let name = fields.text("ref") else
         {
            return try MachineReference.check(ManifestValues.object(fields["ref"], label), label)
         }

         guard references.contains(name) else
         {
            throw ManifestError("\(label): no ref named \(JsonText.repr(name)) in the manifest's refs")
         }
      }
      else if let fields = value.object, fields.has("const")
      {
         let compare = parameter == ExtensionWords.COMPARE ? fields.text("const") : nil
         let number = compare.flatMap(ExtensionWords.COMPARES.firstIndex) ?? ManifestValues.whole(fields["const"])

         guard let number, (0...Int(UInt32.max)).contains(number) else
         {
            throw ManifestError("\(label): constant \(JsonText.repr(fields["const"])) out of range")
         }

         guard !wants_reference, !wants_code else
         {
            throw ManifestError("\(label): a constant \(parameter) must be given as a ref")
         }
      }
      else
      {
         throw ManifestError("\(label): \(JsonText.repr(value)) is neither an operand name, a const nor a ref")
      }
   }
}
