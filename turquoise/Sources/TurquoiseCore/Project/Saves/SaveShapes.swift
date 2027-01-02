/// How a game's saves hold its flags, variables and names, and the history of the shapes its releases had.
///
/// The build moves an older save's values to their new places when the history has the shape the save was made with.
/// So a release's shapes are recorded before flags or variables change.
struct SaveShapes
{
   /// A group of values with one lifetime, in the order saves hold them.
   struct Bank
   {
      let name: String

      /// 0: it is empty.
      let hash: UInt32
      let bytes: Json
      let entries: [Json]
   }

   /// A bank of the game as it is now.
   struct Row: Equatable
   {
      let bank: String
      let hash: UInt32
      let bytes: Int
      let entries: Int

      /// Whether the history has this shape, or it is empty.
      let is_recorded: Bool
   }

   /// An older shape, and how many of its values the game still has.
   struct Older: Equatable
   {
      let bank: String
      let hash: UInt32
      let kept: Int
      let dropped: Int
   }

   static let KEY = "save_history"
   private static let FILE = "save_history.json"
   private static let FORMAT = "capsule.save_history/1"
   private static let (FLAGS, NAMES) = ("flags", "names")
   static let VARIABLES = "vars"
   private static let LIFETIMES = ["permanent", "daily", "area", "map"]
   private static let LAYOUT = JsonLayout.python(indent: 1, is_ascii: true)

   /// A variable's name, place, size and sign; then its range, when it is not the usual one of its size.
   private static let VARIABLE_FIELDS = [4, 6]

   /// The numbers of a variable without a range of its own.
   static let USUAL_FIELDS = 3

   static let USUAL_RANGES = [1: 0...0xFF, 2: 0...0xFFFF, 4: 0...0x7FFFFFFF]

   private static let BANKS = LIFETIMES.map { "\(FLAGS).\($0)" } + LIFETIMES.map { "\(VARIABLES).\($0)" } + [NAMES]

   /// The history's file.
   let path: String
   private let bank: ScriptBank
   private let history: [Bank]

   /// The game's banks as they are now, in the order saves hold them.
   let current: [Bank]

   /// Reads the shapes of a game's scripts.
   /// - Parameter manifest: the scripts manifest's file.
   init(_ manifest: String, engine: String) throws
   {
      let project = try ScriptProject.open(manifest)
      let named = project.manifest.has(SaveShapes.KEY) ? project.manifest[SaveShapes.KEY].words : SaveShapes.FILE
      path = Files.join(Files.folder(of: manifest), named)

      do
      {
         history = try SaveShapes.read(path)
      }
      catch
      {
         throw DocumentError("\(manifest): the scripts do not compile (\(words(for: error)))")
      }

      let surroundings = try ScriptSurroundings(project.manifest, at: manifest, engine: engine)
      let check = surroundings.check(project.manifest, project.texts)

      guard let bank = check.bank else
      {
         let reason = check.diagnostics.first(where: \.is_error)?.reason ?? ""
         throw DocumentError("\(manifest): the scripts do not compile (\(reason))")
      }

      self.bank = bank
      current = SaveShapes.shapes(bank)
   }

   private static func made(_ name: String, _ bytes: Json, _ entries: [Json]) -> Bank
   {
      let kind = name.split(separator: ".").first.map(String.init) ?? name
      let texts = [kind]
         + entries.map { entry in entry.array?.items.map(\.words).joined(separator: ":") ?? entry.words }
      let hash = entries.isEmpty ? 0 : SaveChecksum(texts.joined(separator: "\n").utf8).value
      return Bank(name: name, hash: hash, bytes: bytes, entries: entries)
   }

   private static func entry(_ variable: ScriptBank.Variable) -> Json
   {
      let (lowest, highest) = (variable.lowest, variable.highest)
      let is_usual = USUAL_RANGES[variable.bytes].map { $0.lowerBound == lowest && $0.upperBound == highest } == true
      let fields: [Json] = [.string(variable.name), .int(variable.offset), .int(variable.bytes),
                            .int(lowest < 0 ? 1 : 0)]
      return .array(JsonArray(fields + (is_usual ? [] : [.int(lowest), .int(highest)])))
   }

   private static func shapes(_ bank: ScriptBank) -> [Bank]
   {
      let lifetimes = LIFETIMES.indices
      let flags = lifetimes.map { life in
         made(BANKS[life], .int(bank.flag_bytes[life]),
              bank.flags[bank.first_flags[life]..<bank.first_flags[life + 1]].map(Json.string))
      }
      let variables = lifetimes.map { life in
         made(BANKS[LIFETIMES.count + life], .int(bank.variable_bytes[life]),
              bank.variables.filter { $0.lifetime == life }.sorted { $0.offset < $1.offset }.map(entry))
      }
      let names = bank.placeholders.filter { $0.kind == 0 }.map { slot -> Json in
         [.string(slot.name), .int(slot.text), .int(slot.slot)]
      }
      return flags + variables + [made(NAMES, .int(bank.name_bytes), names)]
   }

   private static func read(_ path: String) throws -> [Bank]
   {
      guard Files.exists(path) else
      {
         return []
      }

      let data: Json

      do
      {
         data = try JsonText.parse(Files.text(path))
      }
      catch
      {
         throw DocumentError("\(path): \(words(for: error))")
      }

      guard data.object?.text("format") == FORMAT, let shapes = data.object?.array("shapes") else
      {
         throw DocumentError("\(path): not a \(FORMAT) file")
      }

      return try shapes.items.enumerated().map { index, value in
         guard let name = value.object?.text("bank"), BANKS.contains(name),
               let entries = value.object?.array("entries")?.items else
         {
            throw DocumentError("\(path): shapes[\(index)]: a bank (\(BANKS.joined(separator: ", "))) and its entries")
         }

         guard !name.hasPrefix(VARIABLES) || entries.allSatisfy({ VARIABLE_FIELDS.contains($0.array?.count ?? 0) }) else
         {
            throw DocumentError("\(path): shapes[\(index)]: variables are " +
                                "[name, offset, width, signed] or [..., lo, hi]")
         }

         return made(name, value.object?.get("bytes", missing: 0) ?? 0, entries)
      }
   }

   // -- what they say ------------------------------------------------------------------------------------------------

   private func has(_ shape: Bank) -> Bool { history.contains { $0.name == shape.name && $0.hash == shape.hash } }

   var rows: [Row]
   {
      return current.map { shape in
         Row(bank: shape.name, hash: shape.hash, bytes: shape.bytes.integer ?? 0, entries: shape.entries.count,
             is_recorded: shape.hash == 0 || has(shape))
      }
   }

   /// The shapes saves of older releases may have.
   var older: [Older]
   {
      var seen: Set<String> = []

      return history.filter { shape in
         let is_current = current.contains { $0.name == shape.name && $0.hash == shape.hash }
         return shape.hash != 0 && !is_current && seen.insert("\(shape.name) \(shape.hash)").inserted
      }.map { shape in
         let names = shape.entries.map { ($0.array?.items.first ?? $0).words }
         let kept = names.count(where: known_names(shape.name).contains)
         return Older(bank: shape.name, hash: shape.hash, kept: kept, dropped: names.count - kept)
      }
   }

   private func known_names(_ name: String) -> Set<String>
   {
      if name == SaveShapes.NAMES
      {
         return Set(bank.placeholders.filter { $0.kind == 0 }.map(\.name))
      }

      return Set(name.hasPrefix(SaveShapes.FLAGS) ? bank.flags : bank.variables.map(\.name))
   }

   static func shown(_ hash: UInt32) -> String
   {
      let digits = String(hash, radix: 16, uppercase: true)
      return "0x" + String(repeating: "0", count: UInt32.bitWidth / 4 - digits.count) + digits
   }

   /// Adds the game's shapes the history does not have, and writes it.
   /// - Returns: how many were added.
   func record() throws -> Int
   {
      let new = current.filter { $0.hash != 0 && !has($0) }

      guard !new.isEmpty else
      {
         return 0
      }

      let shapes = (history + new).map { shape -> Json in
         ["bank": .string(shape.name), "bytes": shape.bytes, "entries": .array(JsonArray(shape.entries))]
      }
      let data: Json = ["format": .string(SaveShapes.FORMAT), "shapes": .array(JsonArray(shapes))]
      try Files.write(path, Array(SaveShapes.LAYOUT.file(data).utf8))
      return new.count
   }
}
