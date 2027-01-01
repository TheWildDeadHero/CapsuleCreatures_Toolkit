using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;
using static Jade.Core.Compilers.Battles.GrowthCompiler;

namespace Jade.Core.Compilers.Battles;

/// <summary>Reads conditions about creatures.</summary>
internal static class WhenRules
{
   /// <summary>The moments an item is part of.</summary>
   public static readonly IReadOnlyList<string> ITEM_TRIGGERS = ["item_use", "trade"];

   /// <summary>Whether a condition can fail and whether it can hold.</summary>
   private readonly record struct Truth(bool no, bool yes)
   {
      public Truth and(Truth other) => new(no || other.no, yes && other.yes);

      public Truth or(Truth other) => new(no && other.no, yes || other.yes);
   }

   /// <summary>Checks a condition and finds the moments it can hold at.</summary>
   /// <param name="text">The condition.</param>
   /// <param name="on">The moments it is for, or null for all.</param>
   /// <param name="scope">What it can read.</param>
   /// <param name="where">Where it stands.</param>
   /// <param name="owner">What it belongs to.</param>
   public static GrowthRule compile(object? text, object? on, WhenScope scope, string where, string owner)
   {
      if (on is not null &&
          (on is not JsonArray { Count: > 0 } given || given.Any(trigger => position(TRIGGERS, trigger) < 0)))
      {
         throw new ManifestError($"{where}.on: a list of triggers ({string.Join(", ", TRIGGERS)})");
      }

      List<string> wanted = TRIGGERS.Where(trigger => (on as JsonArray)?.Contains(trigger) ?? true).ToList();
      string place = $"{where}.when";
      Dictionary<string, Bounds> ranges = scope.ranges;
      FormulaNode tree = FormulaParser.parse(text, scope.inputs.Keys, scope.constants, place);
      FormulaBounds.of(tree, ranges, scope.constants, place);
      int mask = 0;

      foreach (string trigger in wanted)
      {
         int number = position(TRIGGERS, trigger);
         Dictionary<string, Bounds> known = new(ranges) { [WhenScope.TRIGGER] = new Bounds(number, number) };

         if (!ITEM_TRIGGERS.Contains(trigger))
         {
            known[WhenScope.ITEM] = new Bounds(0, 0);
         }

         if (truth(tree, known, scope, place).yes)
         {
            mask |= 1 << number;
         }
      }

      return mask != 0
         ? new GrowthRule(tree, (string)text!, mask, scope, owner)
         : throw new ManifestError($"{place}: {quote(text)} can never hold on {string.Join(", ", wanted)}");
   }

   private static Truth truth(FormulaNode node, Dictionary<string, Bounds> ranges, WhenScope scope, string where)
   {
      switch (node)
      {
         case UnaryNode { kind: UnaryKind.Not } not:
            Truth given = truth(not.value, ranges, scope, where);
            return new Truth(given.yes, given.no);

         case BinaryNode { op: "&&" or "||" } both:
            Truth left = truth(both.left, ranges, scope, where);
            Truth right = truth(both.right, ranges, scope, where);
            return both.op == "&&" ? left.and(right) : left.or(right);

         case BinaryNode { op: "<" or "<=" or ">" or ">=" or "==" or "!=" } test:
            return compare(test.op, FormulaBounds.of(test.left, ranges, scope.constants, where),
                           FormulaBounds.of(test.right, ranges, scope.constants, where));

         default:
            Bounds range = FormulaBounds.of(node, ranges, scope.constants, where);
            return new Truth(range.low <= 0 && range.high >= 0, range.low != 0 || range.high != 0);
      }
   }

   private static Truth compare(string op, Bounds a, Bounds b)
   {
      bool apart = a.high < b.low || b.high < a.low;
      bool same = a.low == a.high && b.low == b.high && a.low == b.low;
      (bool sure, bool never) = op switch
      {
         "<" => (a.high < b.low, a.low >= b.high), "<=" => (a.high <= b.low, a.low > b.high),
         ">" => (a.low > b.high, a.high <= b.low), ">=" => (a.low >= b.high, a.high < b.low),
         "==" => (same, apart), _ => (apart, same),
      };
      return new Truth(!sure, sure || !never);
   }
}
