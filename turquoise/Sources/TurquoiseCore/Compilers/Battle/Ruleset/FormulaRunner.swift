/// Computes expressions as the engine's generated code does.
struct FormulaRunner
{
   /// The formulas an expression may call.
   var formulas: OrderedMap<String, RulesetFormula> = OrderedMap()

   /// What the pipeline helpers read.
   var battle = BattleValues.NEUTRAL

   /// The factors of the target's types in 8-bit fixed point, or nil when only their exponents are known.
   var type_factors: [Int]?

   /// An expression's value.
   func run(_ node: ExpressionNode, _ values: [String: Int], _ constants: [String: Int]) throws -> Int
   {
      let value = { (part: ExpressionNode) in try run(part, values, constants) }

      switch node
      {
         case .number(let number):
            return number

         case .huge(let digits):
            throw RulesetError("\(digits) is outside int32")

         case .variable(let name):
            guard let found = values[name] else
            {
               throw RulesetError("the input \(name) has no value")
            }

            return found

         case .constant(let name):
            return constants[name] ?? 0

         case .unary(let mark, let operand):
            let found = try value(operand)
            return mark == "-" ? 0 &- found : (mark == "!" ? (found == 0 ? 1 : 0) : ~found)

         case .binary("&&", let left, let right):
            return try value(left) != 0 && value(right) != 0 ? 1 : 0

         case .binary("||", let left, let right):
            return try value(left) != 0 || value(right) != 0 ? 1 : 0

         case .binary(let mark, let left, let right):
            return try RulesetArithmetic.apply(mark, value(left), value(right))

         case .call("if", let arguments):
            return try value(value(arguments[0]) != 0 ? arguments[1] : arguments[2])

         case .call(let name, let arguments):
            return try call(name, arguments.map(value), values)
      }
   }

   private func call(_ name: String, _ v: [Int], _ values: [String: Int]) throws -> Int
   {
      switch name
      {
         case "min":
            return min(v[0], v[1])

         case "max":
            return max(v[0], v[1])

         case "clamp":
            let (value, low, high) = (v[0], v[1], v[2])
            return max(low, min(high, value))

         case "abs":
            return v[0] < 0 ? 0 &- v[0] : v[0]

         case "isqrt":
            return try RulesetArithmetic.isqrt(v[0])

         case "isqrt_ceil":
            return try RulesetArithmetic.isqrt_ceil(v[0])

         case "stage_scale":
            let (index, value, stage) = (v[0], v[1], v[2])
            return try stage_value(index, value, stage)

         case "staged", "accuracy_staged":
            return try stage_value(battle.stage(for: name), v[0], v[1])

         case "crit_chance":
            return try battle.crit_odds(v[0], name).n

         case "crit_out_of":
            return try battle.crit_odds(v[0], name).d

         case "type_scale":
            return try type_scale(v[0], values)

         case "mulq8":
            return RulesetArithmetic.times_q8(v[0], v[1])

         case "pow2":
            return RulesetArithmetic.pow2(v[0], v[1])

         default:
            return try formulas[name]!.run(v, self)
      }
   }

   /// A value scaled by a stage at a stage value.
   func stage_value(_ index: Int, _ value: Int, _ at: Int) throws -> Int
   {
      guard battle.stages.indices.contains(index) else
      {
         return value
      }

      let stage = battle.stages[index]
      let inside = stage.range.clamp(at)

      if let table = stage.table
      {
         return RulesetArithmetic.scale(value, by: table[inside - stage.range.lo])
      }

      return try stage.formula.flatMap { formulas[$0] }?.run([value, inside], self) ?? value
   }

   private func type_scale(_ value: Int, _ values: [String: Int]) throws -> Int
   {
      guard let exponent = values["type_exp"] else
      {
         return value
      }

      guard battle.chart.combine != "exponent" else
      {
         return RulesetArithmetic.pow2(value, exponent)
      }

      guard let type_factors else
      {
         throw RulesetError("type_scale() with combine \(JsonText.repr(battle.chart.combine)) needs the target's " +
                            "tiers (run_pipeline types=)")
      }

      if battle.chart.combine == "sequential"
      {
         return type_factors.reduce(value, RulesetArithmetic.times_q8)
      }

      let factor = type_factors.reduce(RulesetLanguage.Q8_ONE) {
         min(RulesetLanguage.U16_MAX, RulesetArithmetic.times_q8($0, $1))
      }

      return RulesetArithmetic.times_q8(value, factor)
   }
}
