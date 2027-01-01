/// A creature's stay in a nursery, for the previews of what it gains and costs (parts of the engine's
/// tools/battlec/nursery.py).
struct NurseryStay
{
   /// Its level when it was left, and the levels it has gained.
   let level: Int
   let levels_gained: Int

   /// How many the nursery keeps, and its slot.
   let count: Int
   let slot: Int

   /// The creature as a record (see `CreaturePreview`), where an expression may read it.
   let record: JsonObject?
}

extension CompiledBattle
{
   private func nursery(_ name: String?) -> BattleNursery?
   {
      return combine.nurseries.first { name == nil || $0.name == name }
   }

   private func value(_ expression: Int, _ stay: NurseryStay, most: Int) throws -> Int
   {
      let values = CombineValues(battle: self, context: [:], game: [:])
      let numbers = [stay.level, stay.levels_gained, stay.count, stay.slot]
      let read = try values.inputs(roles: [CombineScope.STAY_RECORD], records: [0], stay.record.map { [$0] } ?? [])
      return max(0, min(most, try values.value(expression, read.merging(zip(CombineScope.STAY_PARTS, numbers)) { $1 })))
   }

   private func piped(_ pipeline: String, _ output: String, _ inputs: [String: Int]) throws -> Int
   {
      return try pipelines.run(pipeline, inputs, roll: BoundRuleset.fixed_roll(0)).outputs[output] ?? 0
   }

   /// What taking a creature back costs; 0 without a fee.
   func fee(of stay: NurseryStay, nursery name: String?) throws -> Int
   {
      guard let nursery = nursery(name), nursery.fee else
      {
         return 0
      }

      return try nursery.fee_expr == CombineExpressions.NO_EXPR
         ? piped("nursery_fee", "fee", ["levels_gained": stay.levels_gained, "level": stay.level, "count": stay.count])
         : value(nursery.fee_expr, stay, most: RulesetLanguage.COMBINE_VALUE_MAX)
   }

   /// The experience a creature gains with each step; 0 without gain.
   func gain(of stay: NurseryStay, nursery name: String?) throws -> Int
   {
      guard let nursery = nursery(name), nursery.gain else
      {
         return 0
      }

      return try nursery.gain_expr == CombineExpressions.NO_EXPR
         ? piped("nursery_gain", "gain", ["level": stay.level, "slot": stay.slot])
         : value(nursery.gain_expr, stay, most: BattleChecks.U16_MAX)
   }
}
