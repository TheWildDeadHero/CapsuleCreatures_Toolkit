import Foundation

/// The odds of recruiting, and the items whose code recruits.
extension RecruitEdits
{
   private static let ITEMS_KEY = "items"
   private static let USE_HOOK = "use_battle"
   private static let BATTLER_TARGET = "battler"
   private static let STATEMENT = "recruit"
   private static let STATEMENT_KEY = "stmt"
   private static let RECRUITED = "holder"
   private static let RATE_WORD = " rate "

   /// A recruiting statement is its name, whom it recruits, and the bonus.
   private static let CALL_WORDS = 3

   public static let MAX_BONUS = BattleRecruit.MAX_BONUS

   /// What an item may add to the rate.
   public static let RATE_BONUS_RANGE = EffectCompiler.RATE_RANGE

   // -- odds ---------------------------------------------------------------------------------------------------------

   private static let STATUS_INPUT = "status_bonus"
   private static let PERCENT = 100.0

   /// What the odds are shown for without other values.
   private static let PREVIEW_INPUTS = ["target_hp": 1, "target_max_hp": 1, "recruit_rate": 0, "bonus": 0,
                                        STATUS_INPUT: 0, "target_level": 10, "user_level": 10, "turn": 1,
                                        "rate_bonus": 0]

   /// The odds of recruiting a creature.
   public struct Odds
   {
      /// Whether every check passes without a draw.
      public let sure: Bool

      /// The odds of one check, and how many there are.
      public let chance: Int
      public let out_of: Int
      public let checks: Int

      /// How often one check passes, and all of them, in percent.
      public let per_check: Double
      public let all_checks: Double

      public var text: String
      {
         guard !sure else
         {
            return "sure (\(checks) checks pass without a draw)"
         }

         let shown = [per_check, all_checks].map { String(format: "%.1f %%", $0) }
         return "\(chance)/\(out_of) a check (\(shown[0])), \(checks) checks: \(shown[1])"
      }
   }

   private static func compiled(_ project: BattleProject) throws -> CompiledBattle
   {
      do
      {
         return try project.compiled()
      }
      catch
      {
         throw DocumentError("the battle data does not compile: \(words(for: error))")
      }
   }

   /// The odds for some of the pipeline's inputs, as the engine's battle draws them.
   public static func odds(_ project: BattleProject, _ inputs: [String: Int] = [:]) throws -> Odds
   {
      let battle = try compiled(project)

      guard let recruit = battle.recruit else
      {
         throw DocumentError("the structure states no recruitment")
      }

      let start = PREVIEW_INPUTS.merging([STATUS_INPUT: recruit.status_bonus[0]]) { $1 }
      let given = start.merging(inputs) { $1 }
      let known = try PipelineEdits.inputs(PIPELINE)
      let unknown = given.keys.filter { !known.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("no \(PIPELINE) input \(BattleChecks.listed(unknown)) " +
                             "(inputs: \(BattleChecks.listed(known)))")
      }

      let outputs: OrderedMap<String, Int>

      do
      {
         outputs = try battle.pipelines.run(PIPELINE, given, roll: BoundRuleset.fixed_roll(0)).outputs
      }
      catch
      {
         throw DocumentError(words(for: error))
      }

      let (sure, chance) = ((outputs["sure"] ?? 0) != 0, outputs["chance"] ?? 0)
      let out_of = max(1, outputs["out_of"] ?? 0)
      let one = sure ? 1 : Double(max(0, min(chance, out_of))) / Double(out_of)
      return Odds(sure: sure, chance: chance, out_of: out_of, checks: recruit.checks, per_check: one * PERCENT,
                  all_checks: pow(one, Double(recruit.checks)) * PERCENT)
   }

   /// A species' rate: the value of the field the section names, or 0 without one.
   public static func species_rate(_ project: BattleProject, _ species: String) throws -> Int
   {
      let battle = try compiled(project)

      guard let found = battle.species.first(where: { $0.name == species }) else
      {
         throw DocumentError("no species \(JsonText.repr(species))")
      }

      return battle.recruit?.rate_name.flatMap { found.fields[$0] } ?? 0
   }

   // -- items --------------------------------------------------------------------------------------------------------

   /// The bonus and the addend to the rate of an item's first recruiting statement, as written.
   public static func call(_ project: BattleProject, _ item: String) -> (bonus: String, rate: String?)?
   {
      let text = InventoryEdits.use_logic(project, item)[USE_HOOK] ?? nil

      for line in (text ?? "").split(whereSeparator: \.isNewline)
      {
         let code = line.trimmingCharacters(in: .whitespaces).trimmingCharacters(in: CharacterSet(charactersIn: ";"))
         let words = code.split(maxSplits: CALL_WORDS - 1, whereSeparator: \.isWhitespace)

         if words.count == CALL_WORDS, words[0] == STATEMENT
         {
            let parts = String(words[CALL_WORDS - 1]).components(separatedBy: RATE_WORD)
            let rate = parts.dropFirst().joined(separator: RATE_WORD).trimmed
            return (parts[0].trimmed, rate.isEmpty ? nil : rate)
         }
      }

      return nil
   }

   /// The items whose code recruits.
   public static func items(_ project: BattleProject) -> [String]
   {
      return project.names_of(ITEMS_KEY).filter { call(project, $0) != nil }
   }

   private static func is_recruiting(_ statement: Json) -> Bool
   {
      return statement.object?.text(STATEMENT_KEY) == STATEMENT
   }

   /// Makes an item recruit a battler with a bonus. Other code of its use in battle stays before the statement; the
   /// item can then be used in battle, on a battler.
   public static func set_logic(_ project: BattleProject, _ item: String, bonus: Int, rate: Int? = nil,
                                label: String = "Recruit logic") throws
   {
      guard (0...MAX_BONUS).contains(bonus) else
      {
         throw DocumentError("a recruit bonus is 0-\(MAX_BONUS) (got \(bonus))")
      }

      if let rate, !(RATE_BONUS_RANGE.lo...RATE_BONUS_RANGE.hi).contains(rate)
      {
         throw DocumentError("a recruit rate addend is \(RATE_BONUS_RANGE.lo) to \(RATE_BONUS_RANGE.hi) (got \(rate))")
      }

      let code = "\(STATEMENT) \(RECRUITED) \(bonus)\(rate.map { "\(RATE_WORD)\($0)" } ?? "");"

      try project.guarded {
         try InventoryEdits.grow_use(project, item, to: USE_HOOK)
         try BattleEntries.entry(project, ITEMS_KEY, item)["target"] = .string(BATTLER_TARGET)

         try InventoryEdits.change_logic(project, item, label) { handlers in
            let statement = Json.object(try LogicTree.statement(code))

            guard let handler = handlers.objects.first(where: { $0.text("on") == USE_HOOK }) else
            {
               handlers.items.append(["on": .string(USE_HOOK), "body": .array(JsonArray([statement]))])
               return
            }

            let stub = Json.object(try LogicTree.statement(InventoryEdits.NEW_USE_CODE))
            let kept = (handler.array("body")?.items ?? []).filter { $0 != stub && !is_recruiting($0) }
            handler["body"] = .array(JsonArray(kept + [statement]))
         }
      }
   }
}
