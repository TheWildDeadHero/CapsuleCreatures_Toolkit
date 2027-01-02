/// Compiles the world's encounter methods, conditions and tables (the engine's tools/encounter_compiler.py).
public struct EncounterCompiler
{
   /// Schema of encounter files.
   public static let SCHEMA = "capsule.encounters/1"

   /// How encounters start, in the engine's order.
   public static let TRIGGERS = [STEP, SCRIPT]

   static let STEP = "step"
   static let SCRIPT = "script"
   static let MAX_SLOTS = 16
   static let MAX_METHODS = 16
   static let MAX_CONDITIONS = 32
   static let MAX_ENTRIES = 64
   static let MAX_MODIFIERS = 8
   static let MAX_WEIGHT = 65535
   private static let WEIGHT_SUM_LIMIT = 1 << 32
   private static let MAX_RATE = 65535
   private static let MAX_TABLES = 0xFFFE
   private static let MAX_TOTAL_ENTRIES = 0xFFFF

   /// Multipliers are fixed point numbers with eight binary places.
   private static let ONE = 256
   static let FIXED_SHIFT = 8
   private static let MAX_FIXED = 0x7FFF
   private static let MAX_FIXED_TEXT = "128.00"

   private static let METHOD_KEYS: Set = ["name", "trigger", "vehicles"]
   private static let FILE_KEYS: Set = ["schema", "id", "tables"]
   private static let MAP_TABLE_KEYS: Set = ["slot", "method", "rate", "entries", "table"]
   private static let SHARED_TABLE_KEYS: Set = ["name", "rate", "entries"]
   private static let ENTRY_KEYS: Set = ["species", "levels", "weight", "requires", "excludes", "modifiers"]
   private static let MODIFIER_KEYS: Set = ["when", "multiply"]

   /// A way encounters start.
   public struct Method: Equatable
   {
      public let name: String

      /// Its place in `TRIGGERS`.
      public let trigger: Int

      /// A bit per vehicle class it works for; none for script methods.
      public let vehicles: Int
   }

   /// A multiplier of an entry's weight while a condition holds.
   public struct Modifier: Hashable
   {
      /// The condition's number.
      public let condition: Int

      /// The multiplier; 256 is 1.
      public let factor: Int
   }

   /// What a table may give.
   public struct Entry: Hashable
   {
      public let species: Int
      public let lowest: Int
      public let highest: Int
      public let weight: Int

      /// A bit per condition that must hold.
      public let requires: Int

      /// A bit per condition that must not.
      public let excludes: Int

      public let modifiers: [Modifier]

      /// The largest weight it can reach.
      var most_weight: Int
      {
         return modifiers.filter { $0.factor > ONE }.reduce(weight) { ($0 * $1.factor) >> FIXED_SHIFT }
      }
   }

   /// A table with its odds.
   public struct Table: Hashable
   {
      /// The odds, `rate_n` in `rate_m`.
      public let rate_n: Int
      public let rate_m: Int
      public let entries: [Entry]
   }

   /// A map's use of a table.
   public struct Use: Equatable
   {
      /// The encounter number painted on cells.
      public let slot: Int

      /// The method's number.
      public let method: Int

      /// The table's index.
      public let table: Int
   }

   /// What a world's encounters compile to.
   public struct Encounters
   {
      public internal(set) var methods: [Method] = []
      public internal(set) var conditions: [String] = []

      /// The distinct tables.
      public internal(set) var tables: [Table] = []

      /// The tables each map uses.
      public internal(set) var uses: [String: [Use]] = [:]

      /// The species' names, by number; empty when no table needed them.
      public internal(set) var species: [String] = []

      /// The shared tables' names.
      public internal(set) var shared: [String] = []
   }

   private let world: JsonObject
   private let world_folder: String
   private let sources: ManifestSources
   private var known_species: Species?
   private var result = Encounters()
   private var shared: [String: Table] = [:]
   private var table_index: [Table: Int] = [:]

   // -- the world ----------------------------------------------------------------------------------------------------

   /// Compiles every map's tables.
   /// - Parameters:
   ///   - world: the stripped world manifest.
   ///   - world_path: its file, which the paths in it start from.
   ///   - classes: the vehicle class names.
   ///   - maps: the maps' names and files, in the world's order.
   ///   - only: the maps to compile, or nil for all.
   public static func compile(_ world: JsonObject, world_path: String, classes: [String],
                              maps: [(name: String, path: String)], only: Set<String>? = nil,
                              _ sources: ManifestSources) throws -> Encounters
   {
      var compiler = EncounterCompiler(world: world, world_folder: Files.folder(of: world_path), sources: sources)
      try compiler.read_world(classes)
      try compiler.read_shared()

      for (name, path) in maps where only?.contains(name) != false
      {
         compiler.result.uses[name] = try compiler.read_map(name, path)
      }

      let (tables, entries) = (compiler.result.tables.count, compiler.result.tables.reduce(0) { $0 + $1.entries.count })

      guard tables <= MAX_TABLES else
      {
         throw ManifestError("world: \(tables) distinct encounter tables; at most \(MAX_TABLES)")
      }

      guard entries <= MAX_TOTAL_ENTRIES else
      {
         throw ManifestError("world: \(entries) encounter entries; at most \(MAX_TOTAL_ENTRIES)")
      }

      compiler.result.species = compiler.known_species?.names ?? []
      return compiler.result
   }

   private init(world: JsonObject, world_folder: String, sources: ManifestSources)
   {
      self.world = world
      self.world_folder = world_folder
      self.sources = sources
   }

   /// The battle manifest's species, read when a table first needs them.
   private mutating func species(_ where_: String) throws -> Species
   {
      if let known_species
      {
         return known_species
      }

      guard let battle = world.text("battle") else
      {
         throw ManifestError("\(where_): encounters name species, so the world needs \"battle\" (its " +
                             "\(BattleManifest.SCHEMA) manifest)")
      }

      let found = try Species(battle: Files.join(world_folder, battle), sources)
      known_species = found
      return found
   }

   private mutating func read_world(_ classes: [String]) throws
   {
      result.methods = try EncounterCompiler.methods(world["encounter_methods"], classes)
      result.conditions = try EncounterCompiler.conditions(world["encounter_conditions"])

      guard !world["battle"].is_null else
      {
         return
      }

      guard world.text("battle") != nil else
      {
         throw ManifestError("world battle: expected a file name")
      }

      // The battle data names the world's methods and map kinds by their order here.
      let context = try species("world").context
      let methods = world["encounter_methods"].is_null ? nil : result.methods.map(\.name)

      for (key, names) in [("encounter_methods", methods), ("map_kinds", world.array("map_kinds")?.texts)]
      {
         let given = context.texts(key)

         if let names, !given.isEmpty, given != names
         {
            throw ManifestError("world battle: the battle structure's battle_context.\(key) " +
                                "(\(given.joined(separator: ", "))) must be the world's \(key) in its order " +
                                "(\(names.isEmpty ? "none" : names.joined(separator: ", ")))")
         }
      }
   }

   private mutating func read_shared() throws
   {
      guard !world["encounter_tables"].is_null else
      {
         return
      }

      guard let file = world.text("encounter_tables") else
      {
         throw ManifestError("world encounter_tables: expected a file name")
      }

      let where_ = "shared encounter tables \(file)"

      for (i, value) in try load_tables(Files.join(world_folder, file), where_).items.enumerated()
      {
         let at = "\(where_) table \(i)"
         let given = try Manifests.check_keys(value, EncounterCompiler.SHARED_TABLE_KEYS, at)

         guard let name = given.text("name"), !name.is_blank, shared[name] == nil else
         {
            throw ManifestError("\(at): needs a unique name")
         }

         shared[name] = try table(given, "\(where_) table \(JsonText.repr(name))")
         result.shared.append(name)
      }
   }

   private func load_tables(_ path: String, _ where_: String) throws -> JsonArray
   {
      let file = try Manifests.check_keys(try sources.load(path, where_), EncounterCompiler.FILE_KEYS, where_)

      guard file.text("schema") == EncounterCompiler.SCHEMA else
      {
         throw ManifestError("\(where_): schema must be '\(EncounterCompiler.SCHEMA)'")
      }

      return try Manifests.list(file, "tables", "\(where_): tables must be a list")
   }

   /// A world's encounter methods, checked; a world without any has steps.
   public static func methods(_ value: Json, _ classes: [String]) throws -> [Method]
   {
      let given: Json = value.is_null ? [.object(JsonObject([("name", .string(STEP)), ("trigger", .string(STEP))]))]
                                      : value

      guard let listed = given.array, (1...MAX_METHODS).contains(listed.count) else
      {
         throw ManifestError("world encounter_methods: 1-\(MAX_METHODS) methods")
      }

      var methods: [Method] = []

      for (i, value) in listed.items.enumerated()
      {
         let at = "world encounter_methods \(i)"
         let fields = try Manifests.check_keys(value, METHOD_KEYS, at)

         guard let name = fields.text("name"), !name.is_blank, !methods.contains(where: { $0.name == name }) else
         {
            throw ManifestError("\(at): needs a unique name")
         }

         guard let trigger = fields.get("trigger", missing: .string(STEP)).text.flatMap(TRIGGERS.firstIndex) else
         {
            throw ManifestError("\(at) (\(name)): trigger must be one of \(TRIGGERS.joined(separator: ", "))")
         }

         guard let vehicles = NameMask.read(fields.get("vehicles", missing: .strings(classes)), classes) else
         {
            throw ManifestError("\(at) (\(name)): vehicles lists vehicle classes (\(classes.joined(separator: ", ")))")
         }

         let is_step = TRIGGERS[trigger] == STEP

         guard is_step || !fields.has("vehicles") else
         {
            throw ManifestError("\(at) (\(name)): vehicles apply to step methods only")
         }

         methods.append(Method(name: name, trigger: trigger, vehicles: is_step ? vehicles : 0))
      }

      return methods
   }

   /// A world's encounter conditions, checked.
   public static func conditions(_ value: Json) throws -> [String]
   {
      guard let listed = (value.is_null ? [] : value).array, listed.count <= MAX_CONDITIONS else
      {
         throw ManifestError("world encounter_conditions: up to \(MAX_CONDITIONS) names")
      }

      if let i = listed.items.firstIndex(where: { $0.text?.is_blank != false })
      {
         throw ManifestError("world encounter_conditions \(i): needs a name")
      }

      guard listed.texts.distinct().count == listed.count else
      {
         throw ManifestError("world encounter_conditions: names must be unique")
      }

      return listed.texts
   }

   // -- maps ---------------------------------------------------------------------------------------------------------

   private mutating func read_map(_ name: String, _ path: String) throws -> [Use]
   {
      let place = "map \(JsonText.repr(name))"
      let given = try sources.load(path, place).object?["encounters"] ?? .null

      guard !given.is_null else
      {
         return []
      }

      guard let file = given.text else
      {
         throw ManifestError("\(place) encounters: expected a file name")
      }

      let where_ = "\(place) encounters \(file)"
      let methods = result.methods.map(\.name)
      var uses: [(use: Use, at: Int)] = []

      for (i, value) in try load_tables(Files.join(Files.folder(of: path), file), where_).items.enumerated()
      {
         let at = "\(where_) table \(i)"
         let fields = try Manifests.check_keys(value, EncounterCompiler.MAP_TABLE_KEYS, at)
         let slot = try Manifests.integer(fields["slot"], 0, EncounterCompiler.MAX_SLOTS - 1, "\(at) slot")
         let wanted = fields.get("method", missing: .string(methods[0]))

         guard let method = wanted.text.flatMap(methods.firstIndex) else
         {
            throw ManifestError("\(at): unknown method \(JsonText.repr(wanted)) (the world's: " +
                                "\(methods.joined(separator: ", ")))")
         }

         if let other = uses.first(where: { $0.use.slot == slot && $0.use.method == method })
         {
            throw ManifestError("\(at): slot \(slot) already has a \(JsonText.repr(wanted)) table (table \(other.at))")
         }

         let table = try map_table(fields, "\(at) (slot \(slot), \(methods[method]))")
         uses.append((Use(slot: slot, method: method, table: add(table)), i))
      }

      return uses.map(\.use).sorted { ($0.slot, $0.method) < ($1.slot, $1.method) }
   }

   private mutating func add(_ table: Table) -> Int
   {
      if let known = table_index[table]
      {
         return known
      }

      table_index[table] = result.tables.count
      result.tables.append(table)
      return result.tables.count - 1
   }

   /// A map's table: its own entries, or a shared table's, whose odds it may replace.
   private mutating func map_table(_ fields: JsonObject, _ where_: String) throws -> Table
   {
      guard !fields["table"].is_null else
      {
         return try table(fields, where_)
      }

      guard fields["entries"].is_null else
      {
         throw ManifestError("\(where_): give entries or a shared table, not both")
      }

      guard let found = fields.text("table").flatMap({ shared[$0] }) else
      {
         let has_file = world.text("encounter_tables")?.isEmpty == false
         throw ManifestError("\(where_): unknown shared table \(JsonText.repr(fields["table"]))" +
                             (has_file ? "" : " (the world names no encounter_tables file)"))
      }

      guard !fields["rate"].is_null else
      {
         return found
      }

      let (n, m) = try EncounterCompiler.rate(fields["rate"], where_)
      return Table(rate_n: n, rate_m: m, entries: found.entries)
   }

   private mutating func table(_ fields: JsonObject, _ where_: String) throws -> Table
   {
      let (n, m) = try EncounterCompiler.rate(fields["rate"], where_)
      let entries = try EncounterCompiler.entries(fields["entries"], try species(where_), result.conditions, where_)
      return Table(rate_n: n, rate_m: m, entries: entries)
   }

   // -- entries ------------------------------------------------------------------------------------------------------

   /// A table's entries, checked.
   public static func entries(_ value: Json, _ species: Species, _ conditions: [String],
                              _ where_: String) throws -> [Entry]
   {
      guard let listed = value.array, listed.count <= MAX_ENTRIES else
      {
         throw ManifestError("\(where_): entries lists up to \(MAX_ENTRIES) entries (an empty table rolls nothing)")
      }

      let entries = try listed.items.enumerated().map { i, value in
         try entry(value, species, conditions, "\(where_) entry \(i)")
      }
      let worst = entries.reduce(0) { $0 + $1.most_weight }

      guard worst < WEIGHT_SUM_LIMIT else
      {
         throw ManifestError("\(where_): weights times multipliers can reach \(worst); at most " +
                             "\(WEIGHT_SUM_LIMIT - 1) (P-18)")
      }

      return entries
   }

   private static func entry(_ value: Json, _ species: Species, _ conditions: [String],
                             _ where_: String) throws -> Entry
   {
      let fields = try Manifests.check_keys(value, ENTRY_KEYS, where_)
      let number = try species.number(of: fields["species"], where_)
      let given = fields["levels"]

      guard let levels = given.integer.map({ [.int($0), .int($0)] }) ?? given.array?.items, levels.count == 2 else
      {
         throw ManifestError("\(where_): levels is a level or [lowest, highest]")
      }

      let lowest = try Manifests.integer(levels[0], 1, species.level_max, "\(where_) levels")
      let highest = try Manifests.integer(levels[1], lowest, species.level_max, "\(where_) levels")
      let weight = try Manifests.integer(fields["weight"], 1, MAX_WEIGHT, "\(where_) weight")
      let requires = try condition_bits(fields["requires"], conditions, "\(where_) requires")
      let excludes = try condition_bits(fields["excludes"], conditions, "\(where_) excludes")

      guard requires & excludes == 0 else
      {
         throw ManifestError("\(where_): a condition is both required and excluded")
      }

      guard let listed = fields.get("modifiers", missing: []).array, listed.count <= MAX_MODIFIERS else
      {
         throw ManifestError("\(where_): modifiers lists up to \(MAX_MODIFIERS) modifiers")
      }

      let modifiers = try listed.items.enumerated().map { j, value in
         let at = "\(where_) modifier \(j)"
         let given = try Manifests.check_keys(value, MODIFIER_KEYS, at)

         guard let condition = given.text("when").flatMap(conditions.firstIndex) else
         {
            throw ManifestError("\(at): unknown condition \(JsonText.repr(given["when"]))")
         }

         return Modifier(condition: condition, factor: try multiplier(given["multiply"], "\(at) multiply"))
      }

      return Entry(species: number, lowest: lowest, highest: highest, weight: weight, requires: requires,
                   excludes: excludes, modifiers: modifiers)
   }

   private static func condition_bits(_ value: Json, _ conditions: [String], _ where_: String) throws -> Int
   {
      guard !value.is_null else
      {
         return 0
      }

      guard let listed = value.array else
      {
         throw ManifestError("\(where_): expected a list of condition names")
      }

      return try listed.items.reduce(0) { mask, value in
         guard let bit = value.text.flatMap(conditions.firstIndex) else
         {
            throw ManifestError("\(where_): unknown condition \(JsonText.repr(value))" +
                                (conditions.isEmpty ? " (the world lists no encounter_conditions)"
                                                    : " (the world's: \(conditions.joined(separator: ", ")))"))
         }

         return mask | 1 << bit
      }
   }

   // -- numbers ------------------------------------------------------------------------------------------------------

   static func fraction(_ value: Json, _ where_: String) throws -> Fraction
   {
      let found: Fraction?

      switch value
      {
         case .bool:
            throw ManifestError("\(where_): expected a number")

         case .int(let number):
            found = Fraction(number, 1)

         case .double(let number):
            found = Fraction(number, limit: MAX_RATE)

         case .string(let text):
            guard let read = Fraction(text) else
            {
               throw ManifestError("\(where_): expected a number like 3, 0.5, \"1/2\" or \"50%\", got " +
                                   JsonText.repr(value))
            }

            found = read

         default:
            found = nil
      }

      guard let found else
      {
         throw ManifestError("\(where_): expected a number, got \(JsonText.repr(value))")
      }

      guard found.n >= 0 else
      {
         throw ManifestError("\(where_): must not be negative")
      }

      return found
   }

   /// The odds a trigger starts an encounter, n in m, from "1/144", "12.5%", [n, m], 0.5 or 1.
   public static func rate(_ value: Json, _ where_: String) throws -> (n: Int, m: Int)
   {
      guard !value.is_null else
      {
         throw ManifestError("\(where_): needs a rate (the odds a trigger starts an encounter, e.g. \"1/10\")")
      }

      let odds: (n: Int, m: Int)

      if let pair = value.array
      {
         guard pair.count == 2 else
         {
            throw ManifestError("\(where_): rate [n, m] has two numbers")
         }

         odds = (try Manifests.integer(pair[0], 0, MAX_RATE, "\(where_) rate"),
                 try Manifests.integer(pair[1], 1, MAX_RATE, "\(where_) rate"))
      }
      else
      {
         let found = try fraction(value, "\(where_) rate").limited(to: MAX_RATE)
         odds = (found.n, found.d)
      }

      guard odds.n <= odds.m else
      {
         throw ManifestError("\(where_): rate \(JsonText.repr(value)) is above 1")
      }

      return odds
   }

   /// A multiplier as a fixed point number, rounded to the nearest.
   public static func multiplier(_ value: Json, _ where_: String) throws -> Int
   {
      let found = try fraction(value, where_)

      // Doubling, adding one and halving again rounds; numbers far too large are refused before they overflow.
      guard found.n / found.d <= MAX_FIXED / ONE, found.n <= Int.max / (4 * ONE),
            case let rounded = (2 * ONE * found.n + found.d) / (2 * found.d), rounded <= MAX_FIXED else
      {
         throw ManifestError("\(where_): multiplier \(JsonText.repr(value)) is above \(MAX_FIXED_TEXT)")
      }

      return rounded
   }
}

/// Lists of names as bits.
enum NameMask
{
   /// A bit per name of a list, by its place among the known ones, or nil when it is no list or names another.
   static func read(_ value: Json, _ known: [String]) -> Int?
   {
      guard let listed = value.array else
      {
         return nil
      }

      let bits = listed.items.compactMap { $0.text.flatMap(known.firstIndex) }

      // A repeated name adds its bit again, as the engine's tools do.
      return bits.count == listed.count ? bits.reduce(0) { $0 + (1 << $1) } : nil
   }
}
