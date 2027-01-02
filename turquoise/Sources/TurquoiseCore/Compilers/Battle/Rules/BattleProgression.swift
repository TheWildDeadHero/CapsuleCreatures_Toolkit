/// How creatures grow: experience, moves learnt, and what a new record is filled with (the engine's
/// tools/battlec/progression.py).
public enum BattleProgression
{
   public static let DEFAULT_RANK_MAX = 1
   public static let MAX_REWARD = Int(Int32.max) / BattleTurn.MAX_PARTIES
   public static let MAX_EXPERIENCE = (1 << 24) - 1
   public static let MIN_LEVEL_MAX = 2
   public static let MAX_LEVEL_MAX = 255
   public static let DEFAULT_LEVEL_MAX = MAX_LEVEL_MAX

   /// What a creature without a free move slot does with a new move.
   public static let LEARN_ON_FULL = ["skip", "request", "replace_oldest"]

   /// The moves of a creature made without a list of them.
   public static let DEFAULT_MOVE_RULES = ["last_n_by_level", "first_n"]

   public static let EXP_SHARES = ["faced", "active", "party"]
   public static let EXP_RECEIVERS = ["human_side", "opposing_sides"]
   public static let EXP_OUTSIDERS = ["never", "owner_id"]

   /// What the sections say when a game leaves it out; the first key of each has no default.
   public static let DEFAULT_LEARN = ["on_full": LEARN_ON_FULL[0]]
   public static let DEFAULT_EXP_POLICY = ["receivers": EXP_RECEIVERS[0], "outsider": EXP_OUTSIDERS[0]]

   /// Ends of a random range: the role's highest value, or the last trait or passive.
   public static let BOUND_MAX = "max"
   public static let BOUND_LAST = "last"
   public static let LAST_ROLES = ["trait", "passive_selector"]

   /// How a role of a new record is filled, in the engine's order.
   public static let GEN_KINDS = ["random", "wide", "constant", "passive_slot", "derived", "wide_low_first"]

   /// The kind of a range of two draws, by which half is drawn first.
   public static let WIDE_ORDERS: OrderedMap<String, String> =
      OrderedMap([("high_first", "wide"), ("low_first", "wide_low_first")])
   public static let DEFAULT_WIDE_ORDER = "high_first"

   /// The kinds a role computed on reading may have.
   public static let UNSTORED_KINDS = ["derived", "constant"]

   /// Before a species field's name in an expression.
   public static let SPECIES_PREFIX = "species."

   public static let MAX_GENERATION = 32

   /// Roles the engine fills itself.
   public static let GENERATED_BY_ENGINE = ["species_key", "level", "experience", "moves"]

   static let ONE_DRAW_SPAN = 1 << 16
   private static let TWO_DRAW_SPAN = 1 << 32
   private static let HALF_BITS = 16
   private static let HALF_MASK = (1 << HALF_BITS) - 1

   /// Widest role an expression reads whole.
   private static let MAX_WHOLE_BITS = 31

   /// The input of an expression for a role with several elements.
   public static let DERIVED_ELEMENT = "element"

   static let TRAIT_COUNT = "TRAIT_COUNT"
   private static let LEARN_KEYS: Set = ["on_full", "default_moves"]
   private static let POLICY_KEYS: Set = ["share", "receivers", "outsider"]
   private static let ENTRY_KEYS: Set = ["role", "random_range", "constant", "derived", "range", "order"]

   /// Learning moves.
   public struct Learn
   {
      public let on_full: Int
      public let default_moves: Int
   }

   /// Who gains experience.
   public struct ExperiencePolicy
   {
      public let share: Int
      public let receivers: Int
      public let outsider: Int
   }

   /// An expression over a record's roles.
   public struct DerivedFormula
   {
      public let tree: ExpressionNode
      public let expr: String
      public let range: ValueRange
      public let bounds: ValueRange
      public let constants: [String: Int]

      /// The inputs it reads, sorted.
      public let used: [String]

      /// The result for the inputs, moved into the range.
      public func run(_ values: [String: Int], element: Int = 0) throws -> Int
      {
         let inputs = values.merging([DERIVED_ELEMENT: element]) { $1 }
         return range.clamp(try FormulaRunner().run(tree, inputs, constants))
      }
   }

   /// The kind of an entry whose value follows from others.
   static let DERIVED_KIND = "derived"

   /// How a role of a new record is filled.
   public struct GenerationEntry
   {
      public let role: String
      public let id: Int

      /// Elements.
      public let count: Int

      public var value = 0
      public var span = 0

      /// The number of its expression.
      public var derived = 0

      public var kind = 0
      public var formula: DerivedFormula?

      /// The kind's name.
      public var kind_name: String { GEN_KINDS[kind] }
   }

   /// A role an expression reads: which bits of it.
   struct RoleInput
   {
      let name: String
      let role: String
      let shift: Int
      let mask: Int
   }

   // -- growth and policies ------------------------------------------------------------------------------------------

   /// The names of the growth tables.
   static func growth_names(_ value: Json, _ where_: String) throws -> [String]
   {
      guard let growth = value.object, growth.count > 0 else
      {
         throw ManifestError("\(where_): growth must map names to expressions")
      }

      return growth.keys
   }

   /// The experience every level needs, a table per growth.
   static func growth(_ growth: JsonObject, _ ruleset: Ruleset, level_max: Int, _ where_: String) throws -> [[Int]]
   {
      return try growth.entries.map { name, expression in
         try refusing_ruleset_errors {
            try Ruleset.growth_table(expression, ruleset.constant_values, levels: level_max,
                                     "\(where_): growth.\(name)", range: ValueRange(0, MAX_EXPERIENCE))
         }
      }
   }

   /// Turns a ruleset's error into the manifest's.
   static func refusing_ruleset_errors<Value>(_ read: () throws -> Value) throws -> Value
   {
      do
      {
         return try read()
      }
      catch let error as RulesetError
      {
         throw ManifestError(error.message)
      }
   }

   private static func choice(_ value: Json, _ options: [String], _ where_: String) throws -> Int
   {
      guard let index = value.text.flatMap(options.firstIndex) else
      {
         throw ManifestError("\(where_): must be one of \(BattleChecks.listed(options)), got \(JsonText.repr(value))")
      }

      return index
   }

   /// A policy section with its defaults; one key has none.
   private static func policy(_ value: Json, _ allowed: Set<String>, _ defaults: [String: String],
                              needed: (key: String, options: [String]), _ where_: String) throws -> JsonObject
   {
      let given = try BattleChecks.keys(value.is_null ? .object(JsonObject()) : value, allowed, where_)

      guard given.has(needed.key) else
      {
         throw ManifestError("\(where_).\(needed.key): required (one of \(BattleChecks.listed(needed.options)); no " +
                             "default)")
      }

      return JsonObject(defaults.map { ($0, .string($1)) } + Array(given.entries))
   }

   /// Reads how moves are learnt.
   static func learn(_ value: Json, _ where_: String) throws -> Learn
   {
      let place = "\(where_): learn"
      let given = try policy(value, LEARN_KEYS, DEFAULT_LEARN, needed: ("default_moves", DEFAULT_MOVE_RULES), place)
      return Learn(on_full: try choice(given["on_full"], LEARN_ON_FULL, "\(place).on_full"),
                   default_moves: try choice(given["default_moves"], DEFAULT_MOVE_RULES, "\(place).default_moves"))
   }

   /// Reads who gains experience.
   static func experience_policy(_ value: Json, _ layout: RecordLayout, _ where_: String) throws -> ExperiencePolicy
   {
      let place = "\(where_): exp_policy"
      let given = try policy(value, POLICY_KEYS, DEFAULT_EXP_POLICY, needed: ("share", EXP_SHARES), place)
      let share = try choice(given["share"], EXP_SHARES, "\(place).share")
      let receivers = try choice(given["receivers"], EXP_RECEIVERS, "\(place).receivers")
      let outsider = try choice(given["outsider"], EXP_OUTSIDERS, "\(place).outsider")

      guard EXP_OUTSIDERS[outsider] != "owner_id" || layout.role_info("owner_id") != nil else
      {
         throw ManifestError("\(place).outsider: \"owner_id\" compares the owner_id role, which the layout does not " +
                             "hold")
      }

      return ExperiencePolicy(share: share, receivers: receivers, outsider: outsider)
   }

   // -- new records --------------------------------------------------------------------------------------------------

   private static func generation_role(_ value: Json, _ layout: RecordLayout, filled: [String],
                                       _ where_: String) throws -> GenerationEntry
   {
      guard let name = value.text else
      {
         throw ManifestError("\(where_).role: names a record role")
      }

      let engine = GENERATED_BY_ENGINE + filled

      guard !engine.contains(name) else
      {
         throw ManifestError("\(where_).role: \(JsonText.repr(name)) is set by the engine when it makes a record " +
                             "(\(BattleChecks.listed(engine)))")
      }

      if let shape = layout.role_info(name) ?? layout.unstored_info(name)
      {
         return GenerationEntry(role: name, id: shape.id, count: shape.count)
      }

      // A role the layout leaves out still draws, though nothing keeps the result.
      guard let id = RecordRoleTable.number(name), !RecordRoleTable.RETIRED_ROLES.contains(name) else
      {
         throw ManifestError("\(where_).role: \(JsonText.repr(name)) is neither an engine role nor a custom role of " +
                             "the layout")
      }

      return GenerationEntry(role: name, id: id, count: layout.counts[id])
   }

   /// The parts of the record an expression reads: every role with one element, a role of 32 bits as two halves.
   static func derived_inputs(_ layout: RecordLayout) -> [RoleInput]
   {
      let own = layout.custom.map(\.name)

      return (RecordRoleTable.ROLE_NAMES.filter { !own.contains($0) } + own).flatMap { name -> [RoleInput] in
         guard let shape = layout.role_info(name), shape.count == 1 else
         {
            return []
         }

         guard shape.width > MAX_WHOLE_BITS else
         {
            return [RoleInput(name: name, role: name, shift: 0, mask: (1 << shape.width) - 1)]
         }

         return [RoleInput(name: "\(name)_hi", role: name, shift: HALF_BITS, mask: HALF_MASK),
                 RoleInput(name: "\(name)_lo", role: name, shift: 0, mask: HALF_MASK)]
      }
   }

   /// What an expression of the generation may read, with the range of each: roles, then species fields.
   static func expression_inputs(_ layout: RecordLayout, _ fields: [SpeciesFields.Field]) -> [(String, ValueRange)]
   {
      return derived_inputs(layout).map { ($0.name, ValueRange(0, $0.mask)) } +
             fields.map { (SPECIES_PREFIX + $0.name, ValueRange(0, $0.max)) }
   }

   /// What the generation's entries share.
   private struct GenerationContext
   {
      let layout: RecordLayout
      let traits: Int
      let constants: [String: Int]
      let inputs: [(String, ValueRange)]
      let filled: [String]
   }

   /// Reads how a new record is filled, in the order of the draws.
   /// - Parameter named: the ruleset's constants, which expressions may read.
   /// - Parameter filled: roles the engine fills with full pools.
   static func generation(_ value: Json, _ layout: RecordLayout, constants named: [String: Int], stat_cap: Int,
                          level_max: Int, traits: Int, _ where_: String, filled: [String],
                          fields: [SpeciesFields.Field]) throws -> [GenerationEntry]
   {
      let place = "\(where_): generation"

      guard let entries = value.is_null ? JsonArray() : value.array, entries.count <= MAX_GENERATION else
      {
         throw ManifestError("\(place): a list of at most \(MAX_GENERATION) entries")
      }

      guard named[TRAIT_COUNT] == nil else
      {
         throw ManifestError("\(place): the ruleset's constant \(TRAIT_COUNT) clashes with the generation's own")
      }

      let constants = named.merging(["STAT_CAP": stat_cap, "LEVEL_MAX": level_max,
                                                       TRAIT_COUNT: traits]) { $1 }
      let context = GenerationContext(layout: layout, traits: traits, constants: constants,
                                      inputs: expression_inputs(layout, fields), filled: filled)
      var found: [GenerationEntry] = []

      for (index, value) in entries.items.enumerated()
      {
         let derived = found.count { $0.formula != nil }

         if let entry = try generation_entry(value, context, derived, "\(place)[\(index)]")
         {
            found.append(entry)
         }
      }

      try check_unstored(found, layout, place)
      return found
   }

   private static func generation_entry(_ value: Json, _ context: GenerationContext, _ derived: Int,
                                        _ where_: String) throws -> GenerationEntry?
   {
      let given = try BattleChecks.keys(value, ENTRY_KEYS, where_)
      let ways = ["random_range", "constant", "derived"].filter(given.has)

      guard ways.count == 1 else
      {
         throw ManifestError("\(where_): give exactly one of random_range, constant or derived")
      }

      guard !given.has("range") || ways[0] == "derived" else
      {
         throw ManifestError("\(where_).range: only a derived entry declares its range")
      }

      guard !given.has("order") || ways[0] == "random_range" else
      {
         throw ManifestError("\(where_).order: only a wide random_range has a draw order")
      }

      var entry = try generation_role(given["role"], context.layout, filled: context.filled, where_)
      let top = context.layout.role_max_value(entry.role)

      switch ways[0]
      {
         case "constant":
            entry.kind = GEN_KINDS.firstIndex(of: "constant")!
            entry.value = try BattleChecks.integer(given["constant"], 0, top, "\(where_).constant")
            return entry

         case "random_range":
            return try random_entry(given, entry, top, context.traits, where_)

         default:
            entry.kind = GEN_KINDS.firstIndex(of: "derived")!
            entry.derived = derived
            entry.formula = try derived_formula(given, entry.count, top, context, where_)
            return entry
      }
   }

   /// An end of a random range; nil is the species' last passive slot.
   private static func bound(_ value: Json, _ role: String, _ top: Int, _ traits: Int, _ where_: String) throws -> Int?
   {
      guard value.text != BOUND_MAX else
      {
         return top
      }

      guard value.text == BOUND_LAST else
      {
         return try BattleChecks.integer(value, 0, top, where_)
      }

      guard LAST_ROLES.contains(role) else
      {
         throw ManifestError("\(where_): \(JsonText.repr(BOUND_LAST)) is the last value of " +
                             LAST_ROLES.joined(separator: " or "))
      }

      return role == LAST_ROLES[0] ? traits - 1 : nil
   }

   private static func random_entry(_ given: JsonObject, _ entry: GenerationEntry, _ top: Int, _ traits: Int,
                                    _ where_: String) throws -> GenerationEntry?
   {
      let place = "\(where_).random_range"

      guard let ends = given.array("random_range"), ends.count == BattleChecks.PAIR else
      {
         throw ManifestError("\(place): [lo, hi]")
      }

      let lowest = try bound(ends[0], entry.role, top, traits, "\(place)[0]")
      var made = entry

      guard let highest = try bound(ends[1], entry.role, top, traits, "\(place)[1]") else
      {
         guard lowest == 0 else
         {
            throw ManifestError("\(place): the passive slots start at 0")
         }

         made.kind = GEN_KINDS.firstIndex(of: "passive_slot")!
         return made
      }

      if entry.role == LAST_ROLES[0] && ends[1].text == BOUND_LAST && traits == 0
      {
         // Without traits there is nothing to draw.
         return nil
      }

      guard let lowest, lowest <= highest else
      {
         throw ManifestError("\(place): [lo, hi] with lo <= hi")
      }

      let span = highest - lowest + 1
      made.value = lowest

      if span <= ONE_DRAW_SPAN
      {
         made.span = span
      }
      else if span & (span - 1) == 0 && span <= TWO_DRAW_SPAN
      {
         let order = given.get("order", missing: .string(DEFAULT_WIDE_ORDER))

         guard let kind = order.text.flatMap({ WIDE_ORDERS[$0] }) else
         {
            throw ManifestError("\(where_).order: one of \(BattleChecks.listed(WIDE_ORDERS.keys)), got " +
                                JsonText.repr(order))
         }

         made.kind = GEN_KINDS.firstIndex(of: kind)!
         made.span = span - 1
      }
      else
      {
         throw ManifestError("\(place): more than \(ONE_DRAW_SPAN) values must be a power of two of them (two " +
                             "draws), got \(span)")
      }

      guard !given.has("order") || WIDE_ORDERS.values.contains(made.kind_name) else
      {
         throw ManifestError("\(where_).order: only a wide random_range (two draws) has a draw order")
      }

      return made
   }

   private static func derived_formula(_ given: JsonObject, _ count: Int, _ top: Int, _ context: GenerationContext,
                                       _ where_: String) throws -> DerivedFormula
   {
      let range = given.has("range") ? try Ruleset.range(given["range"], context.constants, "\(where_).range")
                                     : ValueRange(0, top)

      guard range.lo >= 0, range.hi <= top else
      {
         throw ManifestError("\(where_).range: must lie within [0, \(top)] (the role's values)")
      }

      let ranges = Dictionary(context.inputs + [(DERIVED_ELEMENT, ValueRange(0, max(count - 1, 0)))]) { $1 }
      let place = "\(where_).derived"

      return try refusing_ruleset_errors {
         let tree = try ExpressionParser.parse(given["derived"], ranges.keys, { context.constants[$0] != nil }, place)
         let bounds = try FormulaBounds(where_: place, ranges: ranges, constants: context.constants).range(of: tree)
         return DerivedFormula(tree: tree, expr: given.text("derived") ?? "", range: range, bounds: bounds,
                               constants: context.constants, used: tree.used_inputs.sorted())
      }
   }

   /// Checks that every role computed on reading says how, once.
   private static func check_unstored(_ entries: [GenerationEntry], _ layout: RecordLayout, _ where_: String) throws
   {
      for role in layout.unstored
      {
         let kinds = entries.filter { $0.role == role.name }.map(\.kind_name)

         guard kinds.count == 1, UNSTORED_KINDS.contains(kinds[0]) else
         {
            throw ManifestError("\(where_): the unstored role \(JsonText.repr(role.name)) is computed on read: give " +
                                "it exactly one \(UNSTORED_KINDS.joined(separator: " or ")) entry (it has " +
                                "\(kinds.isEmpty ? "none" : BattleChecks.listed(kinds)))")
         }
      }
   }
}
