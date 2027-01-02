/// Fits the ruleset's pipelines to a battle's numbers (the engine's tools/battlec/pipelines.py, bind_pipelines).
enum BattlePipelines
{
   /// The inputs of the escape's odds that the speed pipeline fills.
   private static let SPEED_INPUTS = ["speed", "foe_speed"]
   private static let SPEED = "speed"

   private static let NOTHING = ValueRange(0, 0)
   private static let ONE = ValueRange(1, 1)

   /// The numbers of a battle the pipelines depend on.
   struct Content
   {
      let rules: BattleRules
      let categories: [BattleStats.Category]
      let stats: [BattleStats.Stat]
      let moves: [BattleMoves.Move]
      let stages: [BattleStats.Stage]
      let chart: TypeChart
      let recruit: BattleRecruit?

      /// The fewest creatures a combination takes.
      let fewest_records: Int
   }

   /// The smallest range that holds every value.
   private static func hull(_ values: [Int], missing: ValueRange) -> ValueRange
   {
      return values.isEmpty ? missing : ValueRange(values.min()!, values.max()!)
   }

   private static func hull(_ ranges: [ValueRange]) -> ValueRange
   {
      return ranges.dropFirst().reduce(ranges.first ?? ONE) { $0.joined($1) }
   }

   /// What the engine passes to each pipeline.
   private static func inputs(_ content: Content) -> [String: [String: ValueRange]]
   {
      let stats = content.stats
      let moves = content.moves.filter(\.formula)
      let damaging = content.categories.filter { $0.offense != BattleChecks.NONE8 }
      let own = content.categories[content.rules.self_hit_category]
      let power = ValueRange(content.rules.self_hit_power, content.rules.self_hit_power)
      let order = stats.firstIndex(where: \.order) ?? 0
      let odds = stats.first(where: \.odds)?.bounds ?? NOTHING
      let bounds = { (stat: Int) in stats[stat].bounds ?? NOTHING }

      let stages = { (used: [Int]) in
         hull(used.map { stats[$0].stage }, missing: ValueRange(BattleChecks.NONE8, BattleChecks.NONE8))
      }

      let count = ValueRange(content.fewest_records, RulesetLanguage.MAX_COMBINE_COUNT)
      let offenses = damaging.map(\.offense)
      let defenses = damaging.map(\.defense)

      return [
         "damage": ["move_power": hull(moves.map(\.power), missing: ONE), "offense_raw": hull(offenses.map(bounds)),
                    "defense_raw": hull(defenses.map(bounds)), "offense_stage_id": stages(offenses),
                    "defense_stage_id": stages(defenses)],
         "self_hit": ["move_power": power, "offense_raw": bounds(own.offense), "defense_raw": bounds(own.defense),
                      "offense_stage_id": stages([own.offense]), "defense_stage_id": stages([own.defense])],
         SPEED: ["speed_raw": bounds(order), "speed_stage_id": stages([order])],
         "accuracy": ["move_accuracy": hull(content.moves.map(\.accuracy).filter { $0 != 0 }, missing: ONE)],
         "crit": ["move_crit_stage": hull(moves.map(\.crit_stage), missing: NOTHING)],
         "effect_odds": ["user_stat": odds, "target_stat": odds],
         "recruit_odds": ["recruit_rate": content.recruit?.rate_range ?? NOTHING,
                          "status_bonus": content.recruit?.bonus_range ?? NOTHING],
         "combine_odds": ["count": count],
         "combine_fee": ["count": count],
      ]
   }

   /// Checks the pipelines against a battle's numbers.
   static func bind(_ ruleset: Ruleset, _ ruleset_name: String, _ content: Content) throws -> BoundRuleset
   {
      var values = BattleStats.battle_values(content.stages, content.chart, stat_cap: content.rules.stat_cap,
                                             level_max: content.rules.level_max)
      values.inputs = inputs(content)

      let bound = try BattleProgression.refusing_ruleset_errors { try BoundRuleset(ruleset, values, ruleset_name) }
      let speed = bound.pipelines[SPEED]?.ranges[SPEED] ?? NOTHING

      for name in SPEED_INPUTS
      {
         let have = ruleset.inputs[name]

         guard let have, have.holds(speed) else
         {
            throw ManifestError("\(ruleset_name): input \(JsonText.repr(name)) must cover \(speed.words) (the speed " +
                                "pipeline's output, which escape_odds is given)" +
                                (have.map { "; it declares \($0.words)" } ?? ""))
         }
      }

      return bound
   }
}
