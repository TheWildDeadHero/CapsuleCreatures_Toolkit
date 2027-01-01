using System.Numerics;
using static Jade.Core.Compilers.Rulesets.FormulaMath;

namespace Jade.Core.Compilers.Rulesets;

/// <summary>Finds the lowest and highest value a formula can reach, and refuses one that can leave 32 bits.</summary>
/// <param name="ranges">The ranges of the inputs and variables.</param>
/// <param name="constants">The constants' values.</param>
/// <param name="where">Where the formula stands, for messages.</param>
/// <param name="scope">What the helpers read, or null outside pipelines.</param>
internal sealed class FormulaBounds(IReadOnlyDictionary<string, Bounds> ranges,
                                    IReadOnlyDictionary<string, long> constants, string where,
                                    PipelineScope? scope = null)
{
   /// <summary>The range of a formula's value.</summary>
   public static Bounds of(FormulaNode node, IReadOnlyDictionary<string, Bounds> ranges,
                           IReadOnlyDictionary<string, long> constants, string where, PipelineScope? scope = null)
   {
      return new FormulaBounds(ranges, constants, where, scope).of(node);
   }

   /// <summary>The range of a node's value.</summary>
   private Bounds of(FormulaNode node)
   {
      switch (node)
      {
         case NumberNode number:
            return checked_number(number.value);

         case VariableNode variable:
            return ranges[variable.name];

         case ConstantNode constant:
            long value = constants[constant.name];
            return check(new Bounds(value, value), constant.name);

         case UnaryNode unary:
            Bounds given = of(unary.value);
            return unary.kind switch
            {
               UnaryKind.Negate => check(new Bounds(-given.high, -given.low), "negation"),
               UnaryKind.Not => Bounds.BOOL,
               _ => check(new Bounds(~given.high, ~given.low), "bitwise not"),
            };

         case BinaryNode binary:
            return operation(binary.op, of(binary.left), of(binary.right));

         case CallNode call:
            return call_bounds(call.name, call.arguments.Select(of).ToList());

         default:
            throw new InvalidOperationException(node.ToString());
      }
   }

   private Bounds checked_number(BigInteger value)
   {
      return value > int.MaxValue
         ? throw new ManifestError($"{where}: {value} can reach [{value}, {value}], outside int32")
         : new Bounds((long)value, (long)value);
   }

   private Bounds check(Bounds found, string what)
   {
      return Bounds.INT32.holds(found)
         ? found
         : throw new ManifestError($"{where}: {what} can reach {found}, outside int32");
   }

   private Bounds operation(string op, Bounds a, Bounds b)
   {
      switch (op)
      {
         case "&" or "|" or "^":
            return check(bits(op, a, b), $"bitwise {op}");

         case "<<" or ">>":
            return check(shift(op, a, b), "shift");

         case "+":
            return check(new Bounds(a.low + b.low, a.high + b.high), "sum");

         case "-":
            return check(new Bounds(a.low - b.high, a.high - b.low), "difference");

         case "*":
            return check(corners(a, b, (x, y) => x * y), "product");

         case "/" or "%":
            if (b.low <= 0 && b.high >= 0)
            {
               throw new ManifestError($"{where}: divisor range {b} contains 0");
            }

            return op == "/" ? check(corners(a, b, divide), "quotient") : check(remainder(a, b), "remainder");

         default:
            return Bounds.BOOL;
      }
   }

   private static Bounds corners(Bounds a, Bounds b, Func<long, long, long> compute)
   {
      return Bounds.around([compute(a.low, b.low), compute(a.low, b.high), compute(a.high, b.low),
                            compute(a.high, b.high)]);
   }

   private static Bounds remainder(Bounds a, Bounds b)
   {
      long most = Math.Max(Math.Abs(b.low), Math.Abs(b.high)) - 1;
      return new Bounds(a.low >= 0 ? 0 : -Math.Min(most, Math.Abs(a.low)), a.high <= 0 ? 0 : Math.Min(most, a.high));
   }

   private static Bounds bits(string op, Bounds a, Bounds b)
   {
      if (a.low >= 0 && b.low >= 0)
      {
         long top = (1L << bit_length(Math.Max(a.high, b.high))) - 1;
         return op switch
         {
            "&" => new Bounds(0, Math.Min(a.high, b.high)),
            "|" => new Bounds(Math.Max(a.low, b.low), top),
            _ => new Bounds(0, top),
         };
      }

      if (op == "&" && (a.low >= 0 || b.low >= 0))
      {
         return new Bounds(0, a.low >= 0 ? a.high : b.high);
      }

      int size = new[] { a.low, a.high, b.low, b.high }.Max(value => bit_length(value >= 0 ? value : ~value));
      return new Bounds(-(1L << size), (1L << size) - 1);
   }

   private static int bit_length(long value) => value == 0 ? 0 : BitOperations.Log2((ulong)value) + 1;

   private Bounds shift(string op, Bounds a, Bounds b)
   {
      return b.low < 0 || b.high > RulesetLimits.SHIFT_MAX
         ? throw new ManifestError(
            $"{where}: shift amount range {b} must lie within [0, {RulesetLimits.SHIFT_MAX}]")
         : corners(a, b, (value, by) => op == "<<" ? value << (int)by : value >> (int)by);
   }

   private Bounds call_bounds(string name, List<Bounds> r)
   {
      switch (name)
      {
         case "if":
            return new Bounds(Math.Min(r[1].low, r[2].low), Math.Max(r[1].high, r[2].high));

         case "min":
            return new Bounds(Math.Min(r[0].low, r[1].low), Math.Min(r[0].high, r[1].high));

         case "max":
            return new Bounds(Math.Max(r[0].low, r[1].low), Math.Max(r[0].high, r[1].high));

         case "clamp":
            return new Bounds(Math.Max(r[1].low, Math.Min(r[2].low, r[0].low)),
                              Math.Max(r[1].high, Math.Min(r[2].high, r[0].high)));

         case "abs":
            return r[0].low >= 0 ? r[0]
               : r[0].high <= 0 ? check(new Bounds(-r[0].high, -r[0].low), "abs")
               : check(new Bounds(0, Math.Max(-r[0].low, r[0].high)), "abs");

         case "isqrt" or "isqrt_ceil":
            if (r[0].low < 0)
            {
               throw new ManifestError($"{where}: {name}() argument can be negative ({r[0]})");
            }

            return name == "isqrt"
               ? new Bounds(isqrt(r[0].low), isqrt(r[0].high))
               : new Bounds(isqrt_ceil(r[0].low), isqrt_ceil(r[0].high));

         default:
            return HELPERS.ContainsKey(name)
               ? check(helper(name, r), $"{name}()")
               : formula_call(name, r, where);
      }
   }

   /// <summary>The range of a named formula called with some ranges, which its declared ones must hold.</summary>
   private Bounds formula_call(string name, List<Bounds> given, string place)
   {
      Formula formula = scope!.formulas[name];

      foreach ((string input, Bounds have) in formula.inputs.Zip(given))
      {
         Bounds declared = formula.ranges[input];

         if (!declared.holds(have))
         {
            throw new ManifestError($"{place}: {name}() argument {input} can reach {have}, outside its declared " +
                                    $"range {declared}");
         }
      }

      Dictionary<string, Bounds> inputs = formula.inputs.Zip(given).ToDictionary(pair => pair.First,
                                                                               pair => pair.Second);
      return formula.range.clamp(of(formula.tree, inputs, formula.constants, place));
   }

   private Bounds helper(string name, List<Bounds> r)
   {
      PipelineBattle battle = scope!.battle;

      try
      {
         switch (name)
         {
            case "stage_scale":
               return stage_scale(name, r[0], r[1], r[2]);

            case "staged" or "accuracy_staged":
               long index = stage_for(battle, name);
               return stage_scale(name, new Bounds(index, index), r[0], r[1]);

            case "crit_chance" or "crit_out_of":
               Bounds stages = battle.stages[stage_for(battle, name)].range.clamp(r[0]);
               List<(long number, long of)> odds = [];

               for (long stage = stages.low; stage <= stages.high; stage++)
               {
                  odds.Add(crit_odds(battle, stage, name));
               }

               return Bounds.around(odds.Select(o => name == "crit_chance" ? o.number : o.of));
         }
      }
      catch (ManifestError e) when (!e.Message.StartsWith(where, StringComparison.Ordinal))
      {
         throw new ManifestError($"{where}: {e.Message}");
      }

      for (int i = 0; i < r.Count; i++)
      {
         if (r[i].low < 0 && !(name == "pow2" && i == 1))
         {
            throw new ManifestError($"{where}: {name}() argument {i + 1} can be negative ({r[i]})");
         }
      }

      switch (name)
      {
         case "type_scale":
            return type_scale(battle.chart, r[0]);

         case "mulq8":
            return r[0].high * r[1].high > int.MaxValue
               ? throw new ManifestError($"{where}: mulq8() product can leave int32")
               : new Bounds((r[0].low * r[1].low) >> RulesetLimits.Q8_SHIFT,
                            (r[0].high * r[1].high) >> RulesetLimits.Q8_SHIFT);

         default:
            return pow2(r[0].high, r[1].high) > int.MaxValue
               ? throw new ManifestError($"{where}: pow2() can leave int32")
               : new Bounds(pow2(r[0].low, r[1].low), pow2(r[0].high, r[1].high));
      }
   }

   private Bounds stage_scale(string name, Bounds ids, Bounds value, Bounds stage)
   {
      IReadOnlyList<StageScale> stages = scope!.battle.stages;
      long first = Math.Max(ids.low, 0);
      long last = Math.Min(ids.high, stages.Count - 1);
      List<Bounds> found = [];

      if (ids.low < 0 || ids.high >= stages.Count || first > last)
      {
         // The number of no stage: x1.
         found.Add(value);
      }

      for (int i = (int)first; i <= last; i++)
      {
         StageScale scale = stages[i];
         Bounds at = scale.range.clamp(stage);

         if (scale.table is not null)
         {
            List<(long number, long of)> ratios = scale.table.Skip((int)(at.low - scale.range.low))
                                                       .Take((int)(at.high - at.low) + 1).ToList();

            if (ratios.Any(ratio => !Bounds.INT32.holds(Bounds.around([value.low * ratio.number,
                                                                       value.high * ratio.number]))))
            {
               throw new ManifestError($"{where}: {name}() product can leave int32");
            }

            found.Add(Bounds.around(ratios.SelectMany(ratio => new[] { apply_ratio(value.low, ratio),
                                                                       apply_ratio(value.high, ratio) })));
         }
         else if (scale.formula is not null)
         {
            found.Add(formula_call(scale.formula, [value, at], $"{where}: {name}() (stage {i}'s formula)"));
         }
         else
         {
            found.Add(value);
         }
      }

      return new Bounds(found.Min(b => b.low), found.Max(b => b.high));
   }

   private Bounds type_scale(ChartScale chart, Bounds value)
   {
      ManifestError leaves() => new($"{where}: type_scale() can leave int32");

      if (chart.combine == "exponent")
      {
         long down = chart.types * Math.Min(chart.exps.Append(0).Min(), 0);
         long up = chart.types * Math.Max(chart.exps.Append(0).Max(), 0);
         return pow2(value.high, up) > int.MaxValue
            ? throw leaves()
            : new Bounds(pow2(value.low, down), pow2(value.high, up));
      }

      Bounds factor = Bounds.around(chart.factors.Append(RulesetLimits.Q8_ONE));

      if (chart.combine == "sequential")
      {
         Bounds scaled = value;

         for (int i = 0; i < chart.types; i++)
         {
            if (scaled.high * factor.high > int.MaxValue)
            {
               throw leaves();
            }

            scaled = new Bounds((scaled.low * factor.low) >> RulesetLimits.Q8_SHIFT,
                                (scaled.high * factor.high) >> RulesetLimits.Q8_SHIFT);
         }

         return new Bounds(Math.Min(scaled.low, value.low), Math.Max(scaled.high, value.high));
      }

      Bounds joined = new(RulesetLimits.Q8_ONE, RulesetLimits.Q8_ONE);

      for (int i = 0; i < chart.types; i++)
      {
         joined = new Bounds(Math.Min(RulesetLimits.U16_MAX, (joined.low * factor.low) >> RulesetLimits.Q8_SHIFT),
                             Math.Min(RulesetLimits.U16_MAX, (joined.high * factor.high) >> RulesetLimits.Q8_SHIFT));
      }

      joined = new Bounds(Math.Min(joined.low, RulesetLimits.Q8_ONE), Math.Max(joined.high, RulesetLimits.Q8_ONE));
      return value.high * joined.high > int.MaxValue
         ? throw leaves()
         : new Bounds((value.low * joined.low) >> RulesetLimits.Q8_SHIFT,
                      (value.high * joined.high) >> RulesetLimits.Q8_SHIFT);
   }
}
