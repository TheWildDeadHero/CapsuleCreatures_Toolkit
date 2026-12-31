using System.Numerics;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Effects.EffectLimits;
using static Jade.Core.Compilers.Effects.EffectRefs;

namespace Jade.Core.Compilers.Effects;

/// <summary>Finds the values that values can have.</summary>
internal sealed partial class EffectCompiler
{
   private const string PLACE = "effect";
   private static readonly BigInteger far = BigInteger.Pow(2, 62);
   private static readonly IReadOnlyDictionary<string, long> no_constants = new Dictionary<string, long>();

   /// <summary>The values a node can have, or null when they aren't known.</summary>
   internal Bounds? range_of(object? node)
   {
      if (EffectNumbers.of(node) is BigInteger number)
      {
         return exactly(number);
      }

      if (node is not JsonObject tree)
      {
         return null;
      }

      if (tree.text("dec") is string decimals)
      {
         return exactly(EffectNumbers.decimal_q8(decimals));
      }

      if (tree.ContainsKey("subject"))
      {
         return new Bounds(0, MAX_BATTLERS - 1);
      }

      if (tree.text("name") is string name)
      {
         return scope.find(name) is EffectLocal local ? local.range : new Bounds(0, name == NONE ? U16_MAX : MAX_ID16);
      }

      return tree.text("ref") is string reference ? range_of_ref(reference)
         : tree.ContainsKey("call") ? range_of_call(tree)
         : range_of_operation(tree);
   }

   private static Bounds exactly(BigInteger number)
   {
      long held = (long)BigInteger.Max(-far, BigInteger.Min(far, number));
      return new Bounds(held, held);
   }

   private Bounds? range_of_ref(string name)
   {
      if (name != "value")
      {
         return spec_of(name)?.range;
      }

      return !context.in_point ? context.spec?.value
         : catalog.points.TryGetValue(context.hook, out Bounds range) ? range : null;
   }

   private Bounds? range_of_operation(JsonObject node)
   {
      string? op = node.text("op");

      if (op is AND or OR or NOT || compares(op))
      {
         return Bounds.BOOL;
      }

      List<Bounds?> given = (node.array("args") ?? []).Select(range_of).ToList();

      if (given.Contains(null))
      {
         return null;
      }

      Bounds a = given[0]!.Value;

      if (op == "neg")
      {
         return saturating(node, -(BigInteger)a.high, -(BigInteger)a.low, "negation");
      }

      Bounds b = given[1]!.Value;
      return op switch
      {
         "+" => corners(node, a, b, (x, y) => x + y, "sum"),
         "-" => corners(node, a, b, (x, y) => x - y, "difference"),
         "*" => corners(node, a, b, (x, y) => x * y, "product"),
         "<<" => corners(node, a, counts(b), (x, y) => x << (int)y, "shift"),
         ">>" => corners(node, a, counts(b), (x, y) => x >> (int)y, "shift"),
         "/" => division(node, op, a, b, "quotient"),
         "%" => division(node, op, a, b, "remainder"),
         _ => null,
      };
   }

   private static Bounds counts(Bounds range)
   {
      return new Bounds(EffectNumbers.shift_count(range.low), EffectNumbers.shift_count(range.high));
   }

   /// <summary>The range of a division; one by 0 gives 0.</summary>
   private Bounds division(JsonObject node, string op, Bounds a, Bounds b, string what)
   {
      List<Bounds> found = new[] { new Bounds(b.low, Math.Min(b.high, -1)), new Bounds(Math.Max(b.low, 1), b.high) }
         .Where(part => part.low <= part.high)
         .Select(part => simple(new BinaryNode(op, new VariableNode("0"), new VariableNode("1")), [a, part])).ToList();

      if (b.low <= 0 && b.high >= 0)
      {
         found.Add(new Bounds(0, 0));
      }

      return saturating(node, found.Min(one => one.low), found.Max(one => one.high), what);
   }

   private Bounds corners(JsonObject node, Bounds a, Bounds b, Func<BigInteger, BigInteger, BigInteger> compute,
                          string what)
   {
      List<BigInteger> all = [compute(a.low, b.low), compute(a.low, b.high), compute(a.high, b.low),
                              compute(a.high, b.high)];
      return saturating(node, all.Min(), all.Max(), what);
   }

   /// <summary>A range in 32 bits; warns when it was wider.</summary>
   private Bounds saturating(JsonObject node, BigInteger low, BigInteger high, string what)
   {
      if (low < int.MinValue || high > int.MaxValue)
      {
         warn("saturation", node, ("what", what), ("lo", low), ("hi", high));
      }

      return new Bounds(EffectNumbers.saturated(low), EffectNumbers.saturated(high));
   }

   /// <summary>The range of a formula of variables named by their place.</summary>
   private static Bounds simple(FormulaNode formula, IReadOnlyList<Bounds> given)
   {
      return FormulaBounds.of(formula, given.Index().ToDictionary(one => $"{one.Index}", one => one.Item), no_constants,
                              PLACE);
   }

   private Bounds? range_of_call(JsonObject node)
   {
      string name = node.text("call")!;

      if (name is "chance" or "is_foe" or "is_ally" or "odds")
      {
         return Bounds.BOOL;
      }

      if (!EffectActions.FUNCTIONS.TryGetValue(name, out (int least, int most) takes))
      {
         return null;
      }

      List<Bounds?> known = node.array("args")!.Select(range_of).ToList();

      if (known.Contains(null) || known.Count == 0)
      {
         return null;
      }

      List<Bounds> given = known.Select(one => one!.Value).ToList();

      switch (name)
      {
         case "pick":
            return given.Count > 1 ? new Bounds(given[1..].Min(one => one.low), given[1..].Max(one => one.high)) : null;

         case "rand":
            return new Bounds(0, Math.Max(0, given[0].high - 1));
      }

      if (given.Count != takes.least)
      {
         return null;
      }

      switch (name)
      {
         case "between":
            return new Bounds(given[0].low, Math.Max(given[0].low, given[1].high));

         case "scale":
            return corners(node, given[0], given[1], (x, y) => (x * y) >> Q8_SHIFT, name);
      }

      try
      {
         return simple(new CallNode(name, given.Select((_, i) => new VariableNode($"{i}")).ToList()), given);
      }
      catch (ManifestError)
      {
         return saturating(node, -given[0].high, Math.Max(-given[0].low, given[0].high), "abs");
      }
   }
}
