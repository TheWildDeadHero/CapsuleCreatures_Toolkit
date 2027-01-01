/// The settings of a scripts manifest.
public struct ScriptSettings
{
   public static let SCHEMA = "capsule.scripts/1"

   /// A box that shows a variable beside the messages.
   public struct Counter
   {
      public let name: String
      public let variable: String
      public let label: String
   }

   /// A statistic: kept in a variable, or by the engine.
   public struct Stat
   {
      public let name: String
      public let variable: String?
   }

   /// The switches of the script machine: each one's values with the engine's bits, the engine's own behavior first.
   public static let MACHINE_SWITCHES: [(name: String, values: [(name: String, bit: Int)])] =
      [("resume", [("same_frame", 0), ("next_frame", 1)]), ("random", [("scaled", 0), ("modulo", 2)]),
       ("vars", [("saturate", 0), ("wrap", 4)])]

   /// The highest number the numbering of map objects may start from.
   public static let MAX_OBJECT_BASE = 1

   private static let KEYS: Set =
      ["schema", "sources", "game", "games", "stack_depth", "assets", "world", "placeholders", "terms", "battle",
       "save_history", "object_base", "warn_unused", "glitches", "vm", "name_kinds", "counters", "stats", "stats_port",
       "bestiary", "record_layout"]
   private static let DEFAULT_GAME = "base"
   private static let DEFAULT_STACK_DEPTH = 20

   public let sources: [String]
   public let game: Json
   public let games: [Json]?
   public let stack_depth: Int
   public let object_base: Int
   public let name_kinds: [String]
   public let counters: [Counter]
   public let stats: [Stat]
   public let machine_flags: Int
   public let warns_unused: Bool
   public let glitches: [String: Bool]

   /// Reads a manifest.
   public init(_ manifest: JsonObject, _ machine: ScriptMachine) throws
   {
      if let unknown = manifest.keys.first(where: { $0 != "editor" && !ScriptSettings.KEYS.contains($0) })
      {
         throw ScriptError("unknown manifest key \(JsonText.repr(unknown))")
      }

      guard manifest.text("schema") == ScriptSettings.SCHEMA else
      {
         throw ScriptError("schema must be '\(ScriptSettings.SCHEMA)'")
      }

      guard let sources = manifest.get("sources", missing: []).array, sources.texts.count == sources.count else
      {
         throw ScriptError("sources must be a list of file paths")
      }

      self.sources = sources.texts
      game = manifest.get("game", missing: .string(ScriptSettings.DEFAULT_GAME))
      games = manifest.array("games")?.items

      guard manifest["games"].is_null || games?.contains(game) == true else
      {
         throw ScriptError("game \(JsonText.repr(game)) is not in games")
      }

      let deepest = machine.constant("kMaxStack")

      let given_depth = manifest.get("stack_depth", missing: .int(ScriptSettings.DEFAULT_STACK_DEPTH))

      // The engine takes true for 1 here.
      guard let depth = given_depth.integer ?? (given_depth.flag == true ? 1 : nil), depth >= 1,
            depth <= deepest else
      {
         throw ScriptError("stack_depth must be 1-\(deepest)")
      }

      stack_depth = depth

      guard let base = manifest.get("object_base", missing: 0).integer,
            (0...ScriptSettings.MAX_OBJECT_BASE).contains(base) else
      {
         throw ScriptError("object_base must be 0-\(ScriptSettings.MAX_OBJECT_BASE)")
      }

      object_base = base
      name_kinds = try ScriptSettings.name_kinds(manifest.get("name_kinds", missing: []), machine)
      let nothing = Json.object(JsonObject())
      counters = try ScriptSettings.counters(manifest.get("counters", missing: nothing), machine)
      stats = try ScriptSettings.stats(manifest.get("stats", missing: nothing),
                                       port: manifest.get("stats_port", missing: false), machine)
      machine_flags = try ScriptSettings.machine_flags(manifest.get("vm", missing: nothing))

      guard let warns = manifest.get("warn_unused", missing: true).flag else
      {
         throw ScriptError("warn_unused must be true or false")
      }

      warns_unused = warns
      let glitches = manifest.get("glitches", missing: nothing).object

      guard let glitches, glitches.entries.allSatisfy({ $1.flag != nil }) else
      {
         throw ScriptError("glitches must map each glitch id to true (on) or false (off)")
      }

      self.glitches = Dictionary(glitches.entries.map { ($0, $1.flag == true) }, uniquingKeysWith: { _, last in last })
   }

   /// Whether a text is a name in small letters.
   private static func is_small_name(_ text: String) -> Bool { TextFormat.is_name(text, allows_part: false) }

   private static func name_kinds(_ value: Json, _ machine: ScriptMachine) throws -> [String]
   {
      guard let listed = value.array, listed.items.allSatisfy({ $0.text.map(is_small_name) == true }) else
      {
         throw ScriptError("name_kinds must be a list of lower-case names")
      }

      let names = listed.texts
      let own = machine.words("NameKind")
      let most = machine.constant("kMaxGameNameKinds")

      guard Set(names).count == names.count, Set(names).isDisjoint(with: own) else
      {
         throw ScriptError("name_kinds: each kind once, none of the engine's (\(own.joined(separator: ", ")))")
      }

      guard names.count <= most else
      {
         throw ScriptError("name_kinds: at most \(most)")
      }

      return names
   }

   private static func counters(_ value: Json, _ machine: ScriptMachine) throws -> [Counter]
   {
      guard let given = value.object else
      {
         throw ScriptError("counters must be an object of name -> {\"var\": ..., \"label\": ...}")
      }

      let counters = try given.entries.map { name, value in
         guard is_small_name(name), let fields = value.object, let variable = fields.text("var"),
               let label = fields.get("label", missing: .string(name)).text,
               Set(fields.keys).isSubset(of: ["var", "label"]) else
         {
            throw ScriptError("counters: \(JsonText.repr(name)) needs a lower-case name and {\"var\": NAME} " +
                              "(and an optional label)")
         }

         return Counter(name: name, variable: variable, label: label)
      }

      let most = machine.constant("kMaxCounters")

      guard counters.count <= most else
      {
         throw ScriptError("counters: at most \(most)")
      }

      return counters
   }

   private static func stats(_ value: Json, port: Json, _ machine: ScriptMachine) throws -> [Stat]
   {
      guard let given = value.object else
      {
         throw ScriptError("stats must be an object of name -> {\"var\": ...}, {\"max\": ...} or {}")
      }

      guard port.flag != nil else
      {
         throw ScriptError("stats_port must be true or false")
      }

      let highest = Int(UInt32.max)

      let stats = try given.entries.map { name, value in
         guard is_small_name(name), let fields = value.object, Set(fields.keys).isSubset(of: ["var", "max"]),
               fields.get("var", missing: "").text != nil else
         {
            throw ScriptError("stats: \(JsonText.repr(name)) needs a lower-case name and {\"var\": NAME}, " +
                              "{\"max\": N} or {}")
         }

         let has_valid_most = fields.integer("max").map { (1...highest).contains($0) } == true && !fields.has("var")

         guard !fields.has("max") || has_valid_most else
         {
            throw ScriptError("stats: \(JsonText.repr(name))'s max must be 1 to \(highest) on a stat without a variable " +
                              "(a variable keeps its own range)")
         }

         return Stat(name: name, variable: fields.text("var"))
      }

      let most = machine.constant("kMaxStats")

      guard stats.count <= most else
      {
         throw ScriptError("stats: at most \(most)")
      }

      return stats
   }

   /// The bits of a manifest's machine switches.
   public static func machine_flags(_ value: Json) throws -> Int
   {
      let known = MACHINE_SWITCHES.map(\.name).joined(separator: ", ")

      guard let given = value.object else
      {
         throw ScriptError("vm must be an object (\(known))")
      }

      return try given.entries.reduce(0) { bits, entry in
         let (key, value) = entry

         guard let values = MACHINE_SWITCHES.first(where: { $0.name == key })?.values else
         {
            throw ScriptError("unknown vm key \(JsonText.repr(key)) (\(known))")
         }

         guard let bit = values.first(where: { $0.name == value.text })?.bit else
         {
            throw ScriptError("vm \(key) must be \(values.map(\.name).joined(separator: " or "))")
         }

         return bits | bit
      }
   }
}
