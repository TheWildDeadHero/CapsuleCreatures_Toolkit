/// A place that keeps creatures and gives eggs (parts of the engine's tools/battlec/nursery.py).
public struct BattleNursery
{
   public static let NURSERY_KEY = "nursery"
   public static let NURSERIES_KEY = "nurseries"
   public static let DEFAULT_NURSERY_NAME = "nursery"
   public static let MAX_NURSERY_NAME = 24
   public static let DEFAULT_ODDS_SCALE = 100
   static let NURSERY_KIND = "nursery"
   private static let KEY_PREFIX = "nursery:"
   private static let GAIN_FLAG = 1
   private static let FEE_FLAG = 2
   private static let KEYS: Set = ["slots", "method", "check", "odds_scale", "gain", "fee"]

   public let name: String

   /// The number the save finds it by.
   public let key: Int
   public let slots: Int
   public let method: Int
   public let method_name: String

   /// The step effect that asks for an egg.
   public let check: Int
   public let check_name: String
   public let odds_scale: Int
   public let gain: Bool
   public let fee: Bool
   public let gain_expr: Int
   public let fee_expr: Int
   public let flags: Int

   /// A nursery as the manifest has it.
   struct Source
   {
      let name: String
      let value: Json
      let where_: String
   }

   /// The structure's nurseries as the manifest has them.
   static func sources(_ battle: JsonObject, _ where_: String) throws -> [Source]
   {
      let one = battle[NURSERY_KEY]

      guard !battle[NURSERIES_KEY].is_null else
      {
         return one.is_null ? [] : [Source(name: DEFAULT_NURSERY_NAME, value: one, where_: "\(where_): \(NURSERY_KEY)")]
      }

      guard one.is_null else
      {
         throw ManifestError("\(where_): \(NURSERY_KEY) or \(NURSERIES_KEY), not both")
      }

      guard let several = battle.array(NURSERIES_KEY), several.count > 0 else
      {
         throw ManifestError("\(where_): \(NURSERIES_KEY): a list of one or more nurseries")
      }

      var found: [Source] = []

      for (index, value) in several.items.enumerated()
      {
         let place = "\(where_): \(NURSERIES_KEY)[\(index)]"
         let entry = try BattleChecks.keys(value, KEYS.union(["name"]), place)

         guard let name = entry.text("name"), name.utf8.count <= MAX_NURSERY_NAME, BattleChecks.is_lower_name(name) else
         {
            throw ManifestError("\(place).name: 1 to \(MAX_NURSERY_NAME) lower-case letters, digits and _ (a letter " +
                                "first)")
         }

         guard !found.contains(where: { $0.name == name }) else
         {
            throw ManifestError("\(place).name: \(JsonText.repr(name)) is the name of two nurseries")
         }

         found.append(Source(name: name, value: value, where_: place))
      }

      return found
   }

   /// Every expression of the nurseries, in a fixed order.
   static func texts(_ battle: JsonObject) -> [String]
   {
      return ([battle[NURSERY_KEY]] + (battle.array(NURSERIES_KEY)?.items ?? [])).flatMap { value in
         ["gain", "fee"].compactMap { value.object?.child($0)?.text("value") }
      }
   }

   /// What the nurseries' checks read.
   struct Context
   {
      let content: CombineScope.Content
      let steps: [FieldRules.StepEffect]
      let growth: BattleGrowth
      let platform: BattlePlatform
   }

   /// Reads the nurseries; their expressions join the methods'.
   static func nurseries(_ battle: JsonObject, _ combine: inout BattleCombine, _ context: Context,
                         _ where_: String) throws -> [BattleNursery]
   {
      let sources = try sources(battle, where_)
      let most = context.platform.max_nurseries

      guard sources.count <= most else
      {
         throw ManifestError("\(where_): \(NURSERIES_KEY): \(sources.count) nurseries (at most \(most) on this " +
                             "platform)")
      }

      var found: [BattleNursery] = []

      for source in sources
      {
         found.append(try BattleNursery(source, found.map(\.key), &combine, context, where_,
                                        is_named: battle.has(NURSERIES_KEY)))
      }

      return found
   }

   private init(_ source: Source, _ before: [Int], _ combine: inout BattleCombine, _ context: Context,
                _ structure_where: String, is_named: Bool) throws
   {
      let place = source.where_
      let given = try BattleChecks.keys(source.value,
                                        is_named ? BattleNursery.KEYS.union(["name"]) : BattleNursery.KEYS,
                                        place)
      let kind = BattleNursery.NURSERY_KIND

      guard let index = combine.methods.firstIndex(where: { $0.name == given.text("method") && $0.kind == kind }) else
      {
         let known = combine.methods.filter { $0.kind == kind }.map(\.name)
         throw ManifestError("\(place).method: a combination method of kind '\(kind)' " +
                             "(\(known.isEmpty ? "none declared" : BattleChecks.listed(known)))")
      }

      let method = combine.methods[index]
      let most = context.platform.max_nursery_slots
      slots = try BattleChecks.integer(given.get("slots", missing: .int(method.max)), method.min, most,
                                       "\(place).slots")

      guard slots >= method.max else
      {
         throw ManifestError("\(place).slots: \(slots) slots; \(JsonText.repr(method.name)) takes up to " +
                             "\(method.max) inputs")
      }

      check = try BattleEggs.step_index(given["check"], context.steps, "\(place).check")
      odds_scale = try BattleChecks.integer(given.get("odds_scale", missing: .int(BattleNursery.DEFAULT_ODDS_SCALE)), 1,
                                            BattleChecks.U16_MAX, "\(place).odds_scale")
      let read = { (key: String, combine: inout BattleCombine) in
         try BattleNursery.value(given, key, source.name, &combine, context, most, structure_where, place)
      }

      (gain, gain_expr) = try read("gain", &combine)
      (fee, fee_expr) = try read("fee", &combine)
      key = RecordRoleTable.name_hash(BattleNursery.KEY_PREFIX + source.name)

      guard !before.contains(key) else
      {
         throw ManifestError("\(place).name: \(JsonText.repr(source.name)) has another nursery's save key; rename one")
      }

      (name, self.method, method_name) = (source.name, index, method.name)
      check_name = given.text("check")!
      flags = (gain ? BattleNursery.GAIN_FLAG : 0) | (fee ? BattleNursery.FEE_FLAG : 0)
   }

   /// A nursery's gain or fee: off, the ruleset's pipeline, or an expression of its own.
   private static func value(_ given: JsonObject, _ key: String, _ name: String, _ combine: inout BattleCombine,
                             _ context: Context, _ max_slots: Int, _ structure_where: String,
                             _ where_: String) throws -> (Bool, Int)
   {
      guard let own = given.child(key) else
      {
         return (try BattleChecks.flag(given, key, false, where_), CombineExpressions.NO_EXPR)
      }

      try BattleChecks.keys(.object(own), ["value"], "\(where_).\(key)")
      let scope = try stay_scope(combine, context, max_slots, structure_where)
      return (true, try combine.exprs.add(own["value"], scope, owner: "\(name) \(key)", "\(where_).\(key).value"))
   }

   /// What a nursery's own expressions read: the creature it keeps and its stay.
   private static func stay_scope(_ combine: BattleCombine, _ context: Context, _ max_slots: Int,
                                  _ where_: String) throws -> CombineScope
   {
      var made = try CombineScope(roles: [CombineScope.STAY_RECORD], records: [0], fewest: 1, context.growth.scope,
                                  record: combine.scope ?? context.growth.scope, context.content, where_)
      let level = ValueRange(0, context.content.level_max)

      for (part, range) in zip(CombineScope.STAY_PARTS, [level, level, ValueRange(1, max_slots),
                                                         ValueRange(0, max_slots - 1)])
      {
         made.set(part, range)
      }

      return made
   }

   /// Checks that a nursery runs every nursery method.
   static func check_methods(_ combine: BattleCombine, _ nurseries: [BattleNursery], _ where_: String) throws
   {
      if let method = combine.methods.first(where: { method in
         method.kind == NURSERY_KIND && !nurseries.contains { $0.method_name == method.name }
      })
      {
         throw ManifestError("\(where_): combine_methods \(JsonText.repr(method.name)) is a nursery method: the " +
                             "structure's \(NURSERY_KEY) must run it (or one of its \(NURSERIES_KEY))")
      }
   }
}
