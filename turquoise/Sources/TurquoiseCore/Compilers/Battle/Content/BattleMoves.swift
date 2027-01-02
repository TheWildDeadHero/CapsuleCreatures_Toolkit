/// A battle's moves (parts of the engine's tools/battlec/content.py).
public enum BattleMoves
{
   /// Whom a move may aim at, in the engine's order.
   public static let TARGETS = ["selected", "selected_foe", "self", "ally", "all_foes", "all_others", "random_foe",
                                "field"]
   public static let MAX_PRIORITY = 7

   private static let KEYS: Set = ["name", "type", "category", "power", "accuracy", "cost", "priority", "target",
                                   "flags", "crit_stage"]

   /// A move.
   public struct Move
   {
      public let name: [Int]

      /// Whether it does damage by the formula.
      public let formula: Bool

      public let type: Int
      public let category: Int
      public let power: Int

      /// In percent; 0 never misses.
      public let accuracy: Int

      /// The base of each move resource.
      public let base: [Int]

      public let cost: [BattleResources.Cost]
      public let priority: Int
      public let target: Int
      public let flags: Int
      public let crit_stage: Int

      /// Statuses its code may cause.
      public let statuses: Int

      public let fixed_amount: Int
      public let fixed_levels: Int
      public let fixed_fraction: Int
   }

   /// What the moves' checks read.
   struct Context
   {
      let types: BattleNames
      let category_names: BattleNames
      let categories: [BattleStats.Category]

      /// The category each type gives, or nil.
      let type_categories: [Int]?

      let move_flags: [String]

      /// The highest crit stage.
      let crit_max: Int

      let resources: [BattleResources.Resource]
      let resource_context: BattleResources.Context
      let logic: [OwnerKey: JsonObject]
      let texts: BattleTexts
   }

   /// Reads the moves.
   static func moves(_ entries: [Json], _ context: Context, _ where_: String) throws -> [Move]
   {
      return try entries.enumerated().map { index, value in
         let place = "\(where_): moves[\(index)] (\(value.object.map { $0["name"].words } ?? ""))"

         guard let entry = value.object else
         {
            throw ManifestError("\(place): must be an object")
         }

         return try move(entry, context, place)
      }
   }

   private static func category(_ entry: JsonObject, _ context: Context, _ where_: String) throws -> Int
   {
      let names = context.category_names

      guard let type_categories = context.type_categories else
      {
         return try names.number(entry.get("category", missing: .optional(names.names.first)), "\(where_).category")
      }

      // The type decides a damaging move's category; a move may only name one without damage.
      let by_type = type_categories[try context.types.number(entry["type"], "\(where_).type")]
      let category = entry.has("category") ? try names.number(entry["category"], "\(where_).category") : by_type

      guard !context.categories[category].is_damaging || category == by_type else
      {
         throw ManifestError("\(where_).category: the structure's category_by_type decides a damaging move's " +
                             "category (\(names.names[by_type]) for \(entry["type"].words)); state none, or a " +
                    "non-damaging one")
      }

      return category
   }

   /// How often a move's code does damage by the formula and causes a status.
   private static func effects(_ code: JsonObject?, hits: Bool, power: Int,
                               _ where_: String) throws -> (damage: Int, status: Int)
   {
      guard let code else
      {
         guard !hits || power > 0 else
         {
            throw ManifestError("\(where_): a move of a damaging category without .ceffect logic hits with its power " +
                                "(give it power, or logic)")
         }

         // Without code a damaging move hits each target once.
         return (hits ? 1 : 0, 0)
      }

      let found = OwnerLogic.effects(of: code)
      let has_hit = code.objects("handlers").contains { $0.text("phase") == "hit" }
      return (found.damage + (hits && power > 0 && !has_hit ? 1 : 0), found.status)
   }

   private static func move(_ entry: JsonObject, _ context: Context, _ where_: String) throws -> Move
   {
      let bases = BattleResources.base_fields(context.resources)

      guard !entry.has("pp") || bases.contains("pp") else
      {
         throw ManifestError("\(where_).pp: a move's pp is the base of a move resource now: declare {\"name\": " +
                             "\"pp\", \"scope\": \"move\", \"base\": \"pp\", ...} in the structure's resources " +
                             "(tools/battle_resources.py migrates a battle)")
      }

      try BattleChecks.keys(.object(entry), KEYS.union(bases), where_)
      let category = try category(entry, context, where_)
      let hits = context.categories[category].is_damaging

      guard let target = entry.get("target", missing: .string(TARGETS[0])).text.flatMap(TARGETS.firstIndex) else
      {
         throw ManifestError("\(where_): target must be one of \(BattleChecks.listed(TARGETS))")
      }

      let flags = try entry.sequence("flags", where_).reduce(0) { found, value in
         guard let index = value.text.flatMap(context.move_flags.firstIndex) else
         {
            let known = context.move_flags.isEmpty ? "none" : BattleChecks.listed(context.move_flags)
            throw ManifestError("\(where_): unknown flag \(JsonText.repr(value)) (the manifest's move_flags: \(known))")
         }

         return found | 1 << index
      }

      let power = try BattleChecks.integer(entry.get("power", missing: 0), 0, BattleChecks.U16_MAX, "\(where_).power")

      guard hits || power == 0 else
      {
         throw ManifestError("\(where_): moves of a non-damaging category have no power")
      }

      let code = context.logic[OwnerKey("move", entry.text("name") ?? "")]
      let effects = try effects(code, hits: hits, power: power, where_)

      guard effects.damage == 0 || (hits && power > 0) else
      {
         throw ManifestError("\(where_): a damage effect needs a move of a damaging category with power")
      }

      let hints = OwnerLogic.hints(of: code)
      let accuracy = entry.get("accuracy", missing: .int(BattleChecks.PERCENT))
      let priority = entry.get("priority", missing: 0)
      let crit_stage = entry.get("crit_stage", missing: 0)
      let made = Move(
         name: try context.texts.text(entry["name"], "\(where_).name"), formula: effects.damage > 0,
         type: try context.types.number(entry["type"], "\(where_).type"), category: category, power: power,
         accuracy: accuracy.is_null ? 0 : try BattleChecks.integer(accuracy, 1, BattleChecks.PERCENT,
                                                                   "\(where_).accuracy"),
         base: try BattleResources.move_bases(entry, context.resources, where_),
         cost: try BattleResources.cost(entry, context.resources, context.resource_context, where_),
         priority: try BattleChecks.integer(priority, -MAX_PRIORITY, MAX_PRIORITY, "\(where_).priority"),
         target: target, flags: flags,
         crit_stage: try BattleChecks.integer(crit_stage, 0, context.crit_max, "\(where_).crit_stage"),
         statuses: min(BattleChecks.U8_MAX, effects.status), fixed_amount: hints.fixed_amount,
         fixed_levels: hints.fixed_levels, fixed_fraction: hints.fixed_fraction)

      guard hints.fixed_amount <= BattleChecks.I16_MAX, hints.fixed_levels <= BattleChecks.U8_MAX else
      {
         throw ManifestError("\(where_): too much fixed damage")
      }

      return made
   }
}
