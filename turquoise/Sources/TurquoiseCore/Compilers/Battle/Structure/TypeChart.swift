/// Which types are strong against which (the engine's tools/battlec/chart.py).
public struct TypeChart
{
   /// A result of a matchup.
   public struct Tier
   {
      public let name: String

      /// scale, zero or ko.
      public let kind: String
      public let kind_id: Int

      /// The factor in 8-bit fixed point, and its power of two in the exponent mode.
      public let q8: Int
      public let exp: Int

      /// The message's number, or `BattleChecks.NONE8`.
      public let message: Int
   }

   /// A move type's result against a defender's types.
   public struct Effect
   {
      /// The kind of the decisive tier that settles it, or nil, and the tier's number.
      public let decisive: String?
      public let tier: Int?

      public let exp: Int
      public let q8: Int

      /// The factor of each type.
      public let factors: [Int]
   }

   public static let MAX_TYPES_PER = RulesetLanguage.MAX_TYPES_PER
   public static let MAX_TIERS = 8

   /// Kinds of tiers in the engine's order; the ones after the first settle a hit.
   public static let TIER_KINDS = ["scale", "zero", "ko"]
   public static let DECISIVE = ["zero", "ko"]

   public static let COMBINE_MODES = RulesetLanguage.COMBINE_MODES
   public static let DEFAULT_COMBINE = "multiply"

   private static let EXPONENTS = -RulesetLanguage.Q8_SHIFT...RulesetLanguage.POW2_MAX_UP
   private static let CHART_KEYS: Set = ["tiers", "combine", "messages", "types_per_species", "added_types",
                                         "default", "matchups"]
   private static let TIER_KEYS: Set = ["name", "q8", "decisive", "message"]
   private static let MESSAGE_KEYS: Set = ["above", "below"]
   private static let TYPE_KEYS: Set = ["name", "color"]

   public let tiers: [Tier]
   public let combine: String
   public let combine_id: Int

   /// The messages of a strong and of a weak hit.
   public let above: Int
   public let below: Int

   public let types_per_species: Int
   public let added_types: Int

   /// A tier for each attacking type and, within it, each defending type.
   public let matchups: [Int]

   // -- types --------------------------------------------------------------------------------------------------------

   /// A type.
   public struct ElementType
   {
      public let name: [Int]
      public let color: Int
   }

   /// Reads the types.
   static func types(_ entries: [Json], _ where_: String, _ texts: BattleTexts) throws -> [ElementType]
   {
      return try entries.enumerated().map { index, value in
         let entry = try BattleChecks.keys(value, TYPE_KEYS, "\(where_): types[\(index)]")
         return ElementType(name: try texts.text(entry["name"], "types[\(index)].name"),
                            color: try BattleChecks.integer(entry.get("color", missing: 0), 0, BattleChecks.U8_MAX,
                                                            "types[\(index)].color"))
      }
   }

   /// A bit per named type.
   @discardableResult
   static func types_mask(_ value: Json, _ types: BattleNames, _ where_: String) throws -> Int
   {
      guard let names = value.array else
      {
         throw ManifestError("\(where_): a list of types")
      }

      return try names.items.reduce(0) { $0 | 1 << (try types.number($1, where_)) }
   }

   // -- the chart ----------------------------------------------------------------------------------------------------

   /// The number of a message the manifest gives, or `BattleChecks.NONE8` for none.
   static func message_code(_ value: Json, _ messages: [String?], _ where_: String) throws -> Int
   {
      guard !value.is_null else
      {
         return BattleChecks.NONE8
      }

      guard let name = value.text, let index = messages.firstIndex(of: name) else
      {
         throw ManifestError("\(where_): an engine message key the manifest gives " +
                             "(\(BattleChecks.listed(messages.compactMap { $0 }))) or null")
      }

      return index
   }

   /// The power of two a factor in 8-bit fixed point is, or nil.
   public static func exponent_of(_ q8: Int) -> Int?
   {
      let one = RulesetLanguage.Q8_ONE
      return EXPONENTS.first { ($0 >= 0 ? one << $0 : one >> -$0) == q8 }
   }

   private static func read_tiers(_ value: Json, _ combine: String, _ messages: [String?],
                                  _ where_: String) throws -> [Tier]
   {
      guard let entries = value.array, (1...MAX_TIERS).contains(entries.count) else
      {
         throw ManifestError("\(where_): chart.tiers lists 1 to \(MAX_TIERS) tiers")
      }

      var found: [Tier] = []

      for (index, value) in entries.items.enumerated()
      {
         let place = "\(where_): chart.tiers[\(index)]"
         let entry = try BattleChecks.keys(value, TIER_KEYS, place)

         guard let name = entry.text("name"), !name.isEmpty, !found.contains(where: { $0.name == name }) else
         {
            throw ManifestError("\(place).name: a name no other tier uses")
         }

         found.append(try read_tier(entry, name, combine, messages, place))
      }

      return found
   }

   private static func read_tier(_ entry: JsonObject, _ name: String, _ combine: String, _ messages: [String?],
                                 _ where_: String) throws -> Tier
   {
      if !entry["decisive"].is_null
      {
         guard let kind = entry.text("decisive"), DECISIVE.contains(kind), !entry.has("q8") else
         {
            throw ManifestError("\(where_) (\(name)): decisive is \"zero\" or \"ko\", without q8")
         }

         return Tier(name: name, kind: kind, kind_id: TIER_KINDS.firstIndex(of: kind)!, q8: 0, exp: 0,
                     message: try message_code(entry["message"], messages, "\(where_).message"))
      }

      guard !entry.has("message") else
      {
         throw ManifestError("\(where_) (\(name)): only a decisive tier has a message (a scaling result says " +
                             "chart.messages.above / below)")
      }

      let q8 = try BattleChecks.integer(entry["q8"], 0, BattleChecks.U16_MAX,
                                        "\(where_).q8 (\(name): a scaling tier's Q8 factor, 256 = x1)")
      let exponent = exponent_of(q8)

      guard combine != COMBINE_MODES[0] || exponent != nil else
      {
         throw ManifestError("\(where_).q8 (\(name)): combine \"exponent\" needs a power of two times 256 " +
                             "(2^\(EXPONENTS.lowerBound) to 2^\(EXPONENTS.upperBound)), got \(q8)")
      }

      return Tier(name: name, kind: TIER_KINDS[0], kind_id: 0, q8: q8,
                  exp: combine == COMBINE_MODES[0] ? exponent! : 0, message: BattleChecks.NONE8)
   }

   /// A matchup's tier: its name, or the multiplier only it has.
   private static func tier(_ value: Json, _ tiers: [Tier], _ where_: String) throws -> Int
   {
      if let name = value.text, let index = tiers.firstIndex(where: { $0.name == name })
      {
         return index
      }

      if let factor = value.integer.map(Double.init) ?? value.decimal
      {
         let found = tiers.indices.filter { index in
            factor == 0 ? tiers[index].kind == DECISIVE[0]
                        : tiers[index].kind == TIER_KINDS[0] &&
                          Double(tiers[index].q8) == factor * Double(RulesetLanguage.Q8_ONE)
         }

         if found.count == 1
         {
            return found[0]
         }
      }

      throw ManifestError("\(where_): a tier (\(BattleChecks.listed(tiers.map(\.name)))) or the multiplier of " +
                          "exactly one tier, got \(JsonText.repr(value))")
   }

   /// Reads the chart.
   init(_ value: Json, _ types: BattleNames, _ where_: String, _ messages: [String?]) throws
   {
      guard value.object?.has("tiers") == true else
      {
         throw ManifestError("\(where_): chart is {tiers, combine, messages, types_per_species, added_types, " +
                             "default, matchups}: declare chart.tiers and move the attacker rows under chart.matchups")
      }

      let chart = try BattleChecks.keys(value, TypeChart.CHART_KEYS, "\(where_): chart")

      guard let combine = chart.get("combine", missing: .string(TypeChart.DEFAULT_COMBINE)).text,
            let combine_id = TypeChart.COMBINE_MODES.firstIndex(of: combine) else
      {
         throw ManifestError("\(where_): chart.combine is one of \(BattleChecks.listed(TypeChart.COMBINE_MODES))")
      }

      let tiers = try TypeChart.read_tiers(chart["tiers"], combine, messages, where_)
      let said = try BattleChecks.keys(chart.get("messages", missing: .object(JsonObject())), TypeChart.MESSAGE_KEYS,
                                       "\(where_): chart.messages")
      above = try TypeChart.message_code(said["above"], messages, "\(where_): chart.messages.above")
      below = try TypeChart.message_code(said["below"], messages, "\(where_): chart.messages.below")

      let most = TypeChart.MAX_TYPES_PER
      types_per_species = try BattleChecks.integer(chart.get("types_per_species", missing: 1), 1, most,
                                                   "\(where_): chart.types_per_species")
      added_types = try BattleChecks.integer(chart.get("added_types", missing: 0), 0, most - types_per_species,
                                             "\(where_): chart.added_types (types_per_species + added_types <= " +
                                             "\(most))")

      let neutral = tiers.firstIndex { $0.kind == TypeChart.TIER_KINDS[0] && $0.q8 == RulesetLanguage.Q8_ONE }
      let given = chart.has("default") ? try TypeChart.tier(chart["default"], tiers, "\(where_): chart.default")
                                       : neutral

      guard let missing = given else
      {
         throw ManifestError("\(where_): chart.default: name the tier of matchups not given (no tier has q8 256)")
      }

      var matchups = Array(repeating: missing, count: types.names.count * types.names.count)

      for (attacker, value) in (chart.child("matchups") ?? JsonObject()).entries
      {
         let row = try types.number(.string(attacker), "\(where_): chart.matchups")

         guard let given = value.object else
         {
            throw ManifestError("\(where_): chart.matchups.\(attacker) must map defending types to tiers")
         }

         for (defender, value) in given.entries
         {
            let column = try types.number(.string(defender), "\(where_): chart.matchups.\(attacker)")
            matchups[row * types.names.count + column] =
               try TypeChart.tier(value, tiers, "\(where_): chart.matchups.\(attacker).\(defender)")
         }
      }

      self.tiers = tiers
      self.combine = combine
      self.combine_id = combine_id
      self.matchups = matchups
   }

   // -- asking -------------------------------------------------------------------------------------------------------

   /// What the pipelines read of it.
   var battle_values: BattleValues.Chart
   {
      let scaling = tiers.filter { $0.kind == TypeChart.TIER_KINDS[0] }
      return BattleValues.Chart(combine: combine,
                                factors: scaling.isEmpty ? [RulesetLanguage.Q8_ONE] : scaling.map(\.q8),
                                exponents: scaling.isEmpty ? [0] : scaling.map(\.exp),
                                types: types_per_species + added_types)
   }

   /// A move type's result against a defender's types, as the engine works it out.
   public func effect(of type: Int, on defender: [Int]) -> Effect
   {
      let count = Int(Double(matchups.count).squareRoot())
      let one = RulesetLanguage.Q8_ONE
      var (exponent, q8, factors) = (0, one, [Int]())

      for other in defender where (0..<count).contains(type) && (0..<count).contains(other)
      {
         let index = matchups[type * count + other]
         let tier = tiers[index]

         guard tier.kind == TypeChart.TIER_KINDS[0] else
         {
            return Effect(decisive: tier.kind, tier: index, exp: 0, q8: one, factors: [])
         }

         exponent += tier.exp
         q8 = min(RulesetLanguage.U16_MAX, RulesetArithmetic.times_q8(q8, tier.q8))
         factors.append(tier.q8)
      }

      q8 = combine == TypeChart.COMBINE_MODES[0] ? RulesetArithmetic.pow2(one, exponent) : q8
      return Effect(decisive: nil, tier: nil, exp: exponent, q8: q8, factors: factors)
   }
}

extension Json
{
   /// The number with a point, or nil when it is something else.
   var decimal: Double?
   {
      if case .double(let value) = self { return value }
      return nil
   }
}
