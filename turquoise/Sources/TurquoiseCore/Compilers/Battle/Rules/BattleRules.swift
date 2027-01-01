/// The battle's general numbers (the engine's tools/battlec/rules.py).
public struct BattleRules
{
   public static let DEFAULT_STAT_CAP = BattleChecks.U16_MAX
   public static let DEFAULT_SELF_HIT_POWER = 1

   /// The role behind each value of a stat's formula.
   public static let STAT_INPUT_ROLES = [("gene", "stat_genes"), ("training", "stat_training"),
                                         ("awaken", "stat_awaken")]

   /// Keys that moved to the stages, and where.
   private static let MOVED_TO_STAGES = [("stat_stages", "each stat stage's \"table\""),
                                         ("accuracy_stages", "the accuracy stage's \"table\""),
                                         ("crit_odds", "the crit stage's \"table\" (odds)")]
   private static let RETIRED = ["confusion", "protect_chain"]
   private static let KEYS: Set = ["stat_cap", "level_max", "rank_max", "self_hit", "fallback_move", "allow_eggs"]
   private static let SELF_HIT_KEYS: Set = ["power", "category"]

   public let stat_cap: Int
   public let level_max: Int
   public let rank_max: Int
   public let self_hit_power: Int
   public let self_hit_category: Int
   public let fallback_move: Int

   /// Reads the section.
   init(_ value: Json, _ categories: [BattleStats.Category], names: BattleNames, moves: BattleNames,
        _ where_: String) throws
   {
      let place = "\(where_): rules"

      if let old = BattleRules.RETIRED.first(where: { value.object?.has($0) ?? false })
      {
         throw ManifestError("\(place).\(old) is gone: confusion and protection are volatile records (\"volatiles\": " +
                             "duration, chain {den, cap}, ...) and rules.self_hit {power, category} is the self-hit's")
      }

      if let (old, now) = BattleRules.MOVED_TO_STAGES.first(where: { value.object?.has($0.0) ?? false })
      {
         throw ManifestError("\(place).\(old) is gone: the stages hold their tables (\"stages\": \(now), with the " +
                             "stage's \"range\")")
      }

      let given = try BattleChecks.keys(value, BattleRules.KEYS, place)
      let hit = try BattleChecks.keys(given.get("self_hit", missing: .object(JsonObject())),
                                      BattleRules.SELF_HIT_KEYS, "\(place).self_hit")
      let damaging = zip(names.names, categories).first { $1.is_damaging }?.0
      let category = hit.get("category", missing: .optional(damaging))
      let category_id = category.is_null ? nil : try names.number(category, "\(place).self_hit.category")

      guard let category_id, categories[category_id].is_damaging else
      {
         throw ManifestError("\(place).self_hit.category must name a damaging category")
      }

      let number = { (from: JsonObject, key: String, missing: Int, lowest: Int, highest: Int, prefix: String) in
         try BattleChecks.integer(from.get(key, missing: .int(missing)), lowest, highest, "\(place).\(prefix)\(key)")
      }

      level_max = try number(given, "level_max", BattleProgression.DEFAULT_LEVEL_MAX, BattleProgression.MIN_LEVEL_MAX,
                             BattleProgression.MAX_LEVEL_MAX, "")
      stat_cap = try number(given, "stat_cap", BattleRules.DEFAULT_STAT_CAP, 1, BattleChecks.U16_MAX, "")
      rank_max = try number(given, "rank_max", BattleProgression.DEFAULT_RANK_MAX, 0, BattleChecks.U8_MAX, "")
      self_hit_power = try number(hit, "power", BattleRules.DEFAULT_SELF_HIT_POWER, 1, BattleChecks.U8_MAX,
                                  "self_hit.")
      self_hit_category = category_id
      fallback_move = given["fallback_move"].is_null
                      ? BattleChecks.NONE16 : try moves.number(given["fallback_move"], "\(place).fallback_move")
   }

   /// What the ruleset's formulas are checked against.
   struct Content
   {
      let species: [BattleSpecies.Species]
      let parties: [BattleParties.Party]
      let layout: RecordLayout
      let traits: [BattleStats.Trait]
   }

   /// Checks that the ruleset's formulas take what the engine passes and give what it can keep; stores each stat's
   /// bounds.
   func check_formula_ranges(_ ruleset: Ruleset, _ name: String, _ content: Content,
                             _ stats: inout [BattleStats.Stat]) throws
   {
      let span = { (values: [Int], missing: Int) in ValueRange(values.min() ?? missing, values.max() ?? missing) }
      let own = BattleRules.STAT_INPUT_ROLES.map { ($0, ValueRange(0, content.layout.role_max_value($1))) }
      let level = ValueRange(1, level_max)
      let species = content.species
      let engine = [("base", span(species.flatMap(\.base), 1))] + own +
                   [("level", level), ("yield", span(species.map(\.exp_yield), 0)), ("victor_level", level),
                    ("participants", ValueRange(1, BattleTurn.MAX_BATTLERS)), ("foe_rank", ValueRange(0, rank_max)),
                    ("outsider", ValueRange(0, 1)), ("attempts", ValueRange(0, BattleTurn.ESCAPE_ATTEMPTS_MAX)),
                    ("reward_base", span(content.parties.map(\.reward), 0))]

      for (input, need) in engine
      {
         let have = ruleset.inputs[input]

         guard have?.holds(need) ?? false else
         {
            throw ManifestError("\(name): input \(JsonText.repr(input)) must cover \(need.words) (the engine passes " +
                                "values in that range)" + (have.map { "; it declares \($0.words)" } ?? ""))
         }
      }

      let reward = ValueRange(0, BattleProgression.MAX_REWARD)

      guard reward.holds(ruleset.formulas["reward"]?.range ?? reward) else
      {
         throw ManifestError("\(name): reward.range must lie within \(reward.words) (rewards are not negative and " +
                             "six of them add up inside int32)")
      }

      for index in stats.indices
      {
         let stat = stats[index]
         let formula = ruleset.stat_formulas[stat.formula]!

         guard ValueRange(1, BattleChecks.U16_MAX).holds(formula.range) else
         {
            throw ManifestError("\(name): stat_formulas.\(stat.formula).range must lie within " +
                                "[1, \(BattleChecks.U16_MAX)] (stats are stored in 16 bits and must be at least 1; " +
                                "stat \(JsonText.repr(stat.name)))")
         }

         let percents = [BattleChecks.PERCENT] + content.traits.map { $0.pct[index] }
         let ranges = Dictionary(Array(ruleset.inputs.entries) + own +
                                 [("base", span(species.map { $0.base[index] }, 1)), ("level", level),
                                  ("trait_pct", span(percents, 0))]) { $1 }

         let found = try BattleProgression.refusing_ruleset_errors {
            try FormulaBounds(where_: "\(name): stat \(stat.name)", ranges: ranges,
                              constants: ruleset.constant_values).range(of: formula.tree)
         }

         stats[index].bounds = ValueRange(max(found.lo, formula.range.lo), min(found.hi, formula.range.hi))
      }
   }
}
