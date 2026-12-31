using Jade.Core.Compilers.Battles;

namespace Jade.Core.Battles.Previews;

/// <summary>What a result rule gives: one species, one of a group by chance, or every one of a group.</summary>
/// <param name="kind">Which of the three.</param>
/// <param name="value">The species or the group.</param>
/// <param name="pool">The species that could come out of the group.</param>
internal sealed record RuleResult(ResultKind kind, int value, IReadOnlyList<int> pool);

/// <summary>What a result rule can give.</summary>
internal enum ResultKind
{
   /// <summary>One species.</summary>
   Species,

   /// <summary>One species of a group, drawn.</summary>
   Drawn,

   /// <summary>Every species of a group, for a choice.</summary>
   Every,
}

/// <summary>The inputs of a combination, read once.</summary>
/// <param name="battle">The battle.</param>
/// <param name="method">The method.</param>
/// <param name="values">What expressions read.</param>
/// <param name="kinds">The species of the inputs; null is an item.</param>
/// <param name="records">What conditions read from each input.</param>
/// <param name="items">The items of the inputs; 0 is a creature.</param>
internal sealed record CombineInputs(BattleInfo battle, CombineMethod method, Dictionary<string, long> values,
                                     IReadOnlyList<int?> kinds, IReadOnlyList<Dictionary<string, long>> records,
                                     IReadOnlyList<int> items);

/// <summary>Which species the result rules of a combination method give for some inputs.</summary>
internal static class CombineMatching
{
   private const int NO_EXPRESSION = Checks.NONE16;

   /// <summary>What a rule gives, or null.</summary>
   public static RuleResult? result_of(CombineInputs given, CombineRule rule)
   {
      BattleInfo battle = given.battle;

      if (rule.kind == CombineCompiler.RULE_KINDS[0])
      {
         return matches(given, rule.matchers) ? new RuleResult(ResultKind.Species, rule.result, []) : null;
      }

      if (rule.kind == CombineCompiler.RULE_KINDS[2])
      {
         long value = CombineValues.value_of(battle, rule.expression, given.values);
         return value >= 1 && value <= battle.species.Count
            ? new RuleResult(ResultKind.Species, (int)value - 1, []) : null;
      }

      CombineTable table = given.method.tables[rule.table];
      int? first = key_at(given, table, table.first);
      int? second = key_at(given, table, table.second);

      foreach ((int a, int b, int value) in table.cells)
      {
         if ((a == first && b == second) || (table.is_symmetric && b == first && a == second))
         {
            return picked(given, rule.pick!, table, value);
         }
      }

      return null;
   }

   /// <summary>The group a species belongs to in a table.</summary>
   private static int key_of(BattleInfo battle, CombineTable table, int species)
   {
      SpeciesInfo one = battle.species[species];
      return table.key == CombineCompiler.TYPE ? one.types[0] : one.fields[table.key];
   }

   private static int? key_at(CombineInputs given, CombineTable table, int input)
   {
      return input < given.kinds.Count && given.kinds[input] is int species ? key_of(given.battle, table, species)
         : null;
   }

   private static RuleResult? picked(CombineInputs given, CombinePick pick, CombineTable table, int group)
   {
      BattleInfo battle = given.battle;
      List<int> members = Enumerable.Range(0, battle.species.Count)
                                    .Where(species => key_of(battle, table, species) == group)
                                    .OrderBy(species => pick.order == Checks.NONE8 ? species
                                                : battle.species[species].fields[
                                                   battle.species_fields[pick.order].name])
                                    .ToList();
      List<int> pool = members.Where(species => fits(given, pick, species)).ToList();
      string choose = pick.choose;

      if (pool.Count == 0)
      {
         if (members.Count == 0 || pick.other == CombineCompiler.PICK_ELSE[0])
         {
            return null;
         }

         (pool, choose) = (members, pick.other);
      }

      return choose switch
      {
         CombineCompiler.EVERY => new RuleResult(ResultKind.Every, group, pool),
         "random" when pool.Count > 1 => new RuleResult(ResultKind.Drawn, group, pool),
         "random" or "first" => new RuleResult(ResultKind.Species, pool[0], []),
         _ => new RuleResult(ResultKind.Species, pool[^1], []),
      };
   }

   private static bool fits(CombineInputs given, CombinePick pick, int species)
   {
      return pick.condition == NO_EXPRESSION || CombineValues.value_of(
         given.battle, pick.condition, CombineValues.with(
            given.values, CombineValues.of_species(given.battle, species, ValueScope.CANDIDATE))) != 0;
   }

   /// <summary>Whether every input finds a part of a recipe of its own.</summary>
   private static bool matches(CombineInputs given, IReadOnlyList<CombineMatcher> matchers)
   {
      bool place(int input, int used)
      {
         return input == given.kinds.Count || matchers.Index().Any(
            one => (used >> one.Index & 1) == 0 && fits(given, one.Item, input) &&
                   place(input + 1, used | (1 << one.Index)));
      }

      return matchers.Count == given.kinds.Count && place(0, 0);
   }

   private static bool fits(CombineInputs given, CombineMatcher matcher, int input)
   {
      if (matcher.kind == CombineCompiler.ANY)
      {
         return true;
      }

      if (given.kinds[input] is not int species || matcher.kind == CombineCompiler.ITEM)
      {
         return matcher.kind == CombineCompiler.ITEM && given.kinds[input] is null &&
                given.items[input] == matcher.value;
      }

      SpeciesInfo one = given.battle.species[species];
      return matcher.kind switch
      {
         "when" => GrowthValues.holds(given.battle, matcher.value, given.records[input]),
         "species" => species == matcher.value,
         CombineCompiler.TYPE => one.types[0] == matcher.value,
         _ => one.fields[given.battle.species_fields[matcher.field].name] == matcher.value,
      };
   }
}
