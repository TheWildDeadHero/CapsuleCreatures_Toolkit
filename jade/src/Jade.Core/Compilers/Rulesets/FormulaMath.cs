namespace Jade.Core.Compilers.Rulesets;

/// <summary>Computes formulas as the engine does.</summary>
internal static class FormulaMath
{
   /// <summary>The pipelines' helper functions, with their number of arguments.</summary>
   public static readonly OrderedDictionary<string, int> HELPERS = new()
   {
      ["staged"] = 2, ["accuracy_staged"] = 2, ["stage_scale"] = 3, ["crit_chance"] = 1, ["crit_out_of"] = 1,
      ["mulq8"] = 2, ["pow2"] = 2, ["type_scale"] = 1,
   };

   private const string TYPE_INPUT = "type_exp";

   /// <summary>A division that rounds toward zero, refusing a zero divisor.</summary>
   public static long divide(long a, long b) => b == 0 ? throw new ManifestError("division by zero") : a / b;

   /// <summary>The largest whole number whose square is not above a value.</summary>
   public static long isqrt(long value)
   {
      if (value < 0)
      {
         throw new ManifestError("isqrt of a negative value");
      }

      long root = (long)Math.Sqrt(value);

      while (root * root > value)
      {
         root--;
      }

      while ((root + 1) * (root + 1) <= value)
      {
         root++;
      }

      return root;
   }

   /// <summary>The smallest whole number whose square is not below a value.</summary>
   public static long isqrt_ceil(long value)
   {
      long root = isqrt(value);
      return root * root == value ? root : root + 1;
   }

   /// <summary>A value times a power of two, held to what the engine shifts by.</summary>
   public static long pow2(long value, long exponent)
   {
      return exponent >= 0
         ? value << (int)Math.Min(exponent, RulesetLimits.POW2_MAX_UP)
         : value >> (int)Math.Min(-exponent, RulesetLimits.POW2_MAX_DOWN);
   }

   /// <summary>A value times a fraction, rounded toward zero (nothing changes when the fraction's lower part is 0).
   /// </summary>
   public static long apply_ratio(long value, (long number, long of) ratio)
   {
      return ratio.of != 0 ? value * ratio.number / ratio.of : value;
   }

   /// <summary>The index of the stage a helper reads.</summary>
   public static int stage_for(PipelineBattle battle, string function)
   {
      (int? index, string why) = function switch
      {
         "staged" => (battle.stat_stage,
                      "the table every stat stage shares, but the stat stages' tables differ or there are none " +
                      "(stage_scale(offense_stage_id, v, stage) names the stat's own stage)"),
         "accuracy_staged" => (battle.accuracy_stage,
                               "the accuracy stage, but the battle has none (a stage of kind accuracy)"),
         _ => (battle.crit_stage,
               "the crit stage's odds, but the battle has no crit stage with an odds table"),
      };
      return index ?? throw new ManifestError($"{function}() scales by {why}");
   }

   /// <summary>A value scaled by a stage.</summary>
   public static long stage_value(PipelineScope scope, long index, long value, long stage)
   {
      if (index < 0 || index >= scope.battle.stages.Count)
      {
         return value;
      }

      StageScale scale = scope.battle.stages[(int)index];
      long at = scale.range.clamp(stage);

      if (scale.table is not null)
      {
         return apply_ratio(value, scale.table[(int)(at - scale.range.low)]);
      }

      return scale.formula is null ? value : scope.formulas[scale.formula].run([value, at]);
   }

   /// <summary>The odds of a critical hit stage.</summary>
   public static (long number, long of) crit_odds(PipelineBattle battle, long stage, string function)
   {
      StageScale scale = battle.stages[stage_for(battle, function)];
      return scale.odds![(int)(scale.range.clamp(stage) - scale.range.low)];
   }

   /// <summary>The value of a tree.</summary>
   /// <param name="node">The tree.</param>
   /// <param name="values">The inputs' and variables' values.</param>
   /// <param name="constants">The constants' values.</param>
   /// <param name="scope">What the helpers read, or null outside pipelines.</param>
   public static long evaluate(FormulaNode node, IReadOnlyDictionary<string, long> values,
                               IReadOnlyDictionary<string, long> constants, PipelineScope? scope = null)
   {
      long value_of(FormulaNode part) => evaluate(part, values, constants, scope);

      switch (node)
      {
         case NumberNode number:
            return (long)number.value;

         case VariableNode variable:
            return values[variable.name];

         case ConstantNode constant:
            return constants[constant.name];

         case UnaryNode unary:
            long given = value_of(unary.value);
            return unary.kind switch
            {
               UnaryKind.Negate => -given,
               UnaryKind.Not => given == 0 ? 1 : 0,
               _ => ~given,
            };

         case BinaryNode { op: "&&" } both:
            return value_of(both.left) != 0 && value_of(both.right) != 0 ? 1 : 0;

         case BinaryNode { op: "||" } either:
            return value_of(either.left) != 0 || value_of(either.right) != 0 ? 1 : 0;

         case BinaryNode binary:
            return apply(binary.op, value_of(binary.left), value_of(binary.right));

         case CallNode { name: "if" } choice:
            return value_of(value_of(choice.arguments[0]) != 0 ? choice.arguments[1] : choice.arguments[2]);

         case CallNode call:
            return run_function(call.name, call.arguments.Select(value_of).ToList(), values, constants, scope);

         default:
            throw new InvalidOperationException(node.ToString());
      }
   }

   private static long apply(string op, long a, long b)
   {
      if ((op is "<<" or ">>") && (b is < 0 or > RulesetLimits.SHIFT_MAX))
      {
         throw new ManifestError($"shift amount {b} outside [0, {RulesetLimits.SHIFT_MAX}]");
      }

      return op switch
      {
         "&" => a & b,
         "|" => a | b,
         "^" => a ^ b,
         "<<" => a << (int)b,
         ">>" => a >> (int)b,
         "+" => a + b,
         "-" => a - b,
         "*" => a * b,
         "/" => divide(a, b),
         "%" => b == 0 ? throw new ManifestError("remainder by zero") : a % b,
         "<" => a < b ? 1 : 0,
         "<=" => a <= b ? 1 : 0,
         ">" => a > b ? 1 : 0,
         ">=" => a >= b ? 1 : 0,
         "==" => a == b ? 1 : 0,
         _ => a != b ? 1 : 0,
      };
   }

   private static long run_function(string name, List<long> v, IReadOnlyDictionary<string, long> values,
                                    IReadOnlyDictionary<string, long> constants, PipelineScope? scope)
   {
      switch (name)
      {
         case "min":
            return Math.Min(v[0], v[1]);

         case "max":
            return Math.Max(v[0], v[1]);

         case "clamp":
            return Math.Max(v[1], Math.Min(v[2], v[0]));

         case "abs":
            return Math.Abs(v[0]);

         case "isqrt":
            return isqrt(v[0]);

         case "isqrt_ceil":
            return isqrt_ceil(v[0]);

         case "stage_scale":
            return stage_value(scope!, v[0], v[1], v[2]);

         case "staged" or "accuracy_staged":
            return stage_value(scope!, stage_for(scope!.battle, name), v[0], v[1]);

         case "crit_chance":
            return crit_odds(scope!.battle, v[0], name).number;

         case "crit_out_of":
            return crit_odds(scope!.battle, v[0], name).of;

         case "type_scale":
            return type_scale(scope!, values, v[0]);

         case "mulq8":
            return (v[0] * v[1]) >> RulesetLimits.Q8_SHIFT;

         case "pow2":
            return pow2(v[0], v[1]);

         default:
            return scope!.formulas[name].run(v, constants);
      }
   }

   private static long type_scale(PipelineScope scope, IReadOnlyDictionary<string, long> values, long value)
   {
      string combine = scope.battle.chart.combine;

      if (!values.TryGetValue(TYPE_INPUT, out long exponent))
      {
         return value;
      }

      if (scope.types is null && combine != "exponent")
      {
         throw new ManifestError($"type_scale() with combine '{combine}' needs the target's tiers " +
                                 "(run_pipeline types=)");
      }

      switch (combine)
      {
         case "exponent":
            return pow2(value, exponent);

         case "sequential":
            return scope.types!.Aggregate(value, (scaled, factor) => (scaled * factor) >> RulesetLimits.Q8_SHIFT);

         default:
            long joined = scope.types!.Aggregate(RulesetLimits.Q8_ONE, (factor, next) => Math.Min(
               RulesetLimits.U16_MAX, (factor * next) >> RulesetLimits.Q8_SHIFT));
            return (value * joined) >> RulesetLimits.Q8_SHIFT;
      }
   }
}
