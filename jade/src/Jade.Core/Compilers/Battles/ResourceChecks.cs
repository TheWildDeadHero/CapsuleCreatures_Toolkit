using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Checks the pools against the finished moves, stats and roles.</summary>
internal sealed class ResourceChecks(IReadOnlyList<ResourceInfo> resources, IReadOnlyList<MoveInfo> moves,
                                     Ruleset ruleset, string ruleset_name, RecordLayout layout, RulesInfo rules,
                                     IReadOnlyList<StatInfo> stats)
{
   /// <summary>Most formulas of the pools.</summary>
   public const int MAX_FORMULAS = NONE8;

   private readonly OrderedDictionary<string, Formula> formulas = ruleset.named_formulas;

   /// <summary>The names of the pools' formulas, by number.</summary>
   public static List<string> formula_names(IReadOnlyList<ResourceInfo> resources, IReadOnlyList<MoveInfo> moves)
   {
      List<string> names = resources.SelectMany(pool => new[] { pool.max, pool.regen_formula })
         .Concat(moves.SelectMany(move => move.cost).Select(cost => cost.formula)).OfType<string>().Distinct().ToList();
      return names.Count <= MAX_FORMULAS
         ? names
         : throw new ManifestError($"{names.Count} distinct resource formulas; the engine numbers at most " +
                                   $"{MAX_FORMULAS} ({NONE8} is \"no formula\")");
   }

   /// <summary>The function that runs the pools' formulas.</summary>
   public static List<string> write_formulas(IReadOnlyList<string> names)
   {
      const string HEAD = "int32_t resource_formula(int32_t formula, int32_t a, int32_t b) {";
      return names.Count == 0
         ? [HEAD, "    (void)formula;", "    (void)b;", "    return a;   // no resource formulas", "}"]
         :
         [
            HEAD, "    switch (formula) {",
            .. names.Select((name, i) => $"    case {i}: return {FormulaCode.FORMULA_PREFIX}{name}(a, b);"),
            "    default: return a;", "    }", "}",
         ];
   }

   /// <summary>Checks that every pool's formulas cover what they are given.</summary>
   public void check_formulas()
   {
      foreach (ResourceInfo pool in resources)
      {
         check_pool(pool, cap(pool));
      }

      foreach (MoveCost cost in moves.SelectMany(move => move.cost).Where(cost => cost.formula is not null))
      {
         ResourceInfo pool = resources[cost.resource];
         check_both(formulas[cost.formula!], cap(pool), $"a {pool.name} cost");
         within(formulas[cost.formula!], new Bounds(0, pool.storage_max), $"a {pool.name} cost");
      }
   }

   /// <summary>Checks that the roles that keep the pools hold their values.</summary>
   public void check_kept(string where)
   {
      foreach ((int i, ResourceInfo pool) in resources.Index().Where(one => one.Item.persist_name is not null))
      {
         long need = reach(pool);
         int width = layout.find(pool.persist_name!)!.Value.width;
         long held = (1L << width) - 1;

         if (need > held)
         {
            string why = !pool.of_moves
               ? $"its stat {quote(stats[pool.stat].name)} reaches {need}"
               : $"its {(pool.max is null ? "largest base" : "max formula " + quote(pool.max))} reaches {need}";
            throw new ManifestError($"{where}: resources[{i}] ({pool.name}).persist: the role " +
                                    $"{quote(pool.persist_name)} is {width} bits wide (up to {held}); {why}, so " +
                                    "the write-back would truncate it");
         }
      }
   }

   /// <summary>Checks that every move's cost can be paid.</summary>
   public void check_costs(JsonArray entries, string where)
   {
      int fallback = rules.fallback_move;

      if (fallback != NONE16 && fallback < entries.Count && entries[fallback] is JsonObject entry &&
          entry.get("cost") is JsonObject stated && stated.Values.Any(value => value is not (0L or 0.0 or false)))
      {
         throw new ManifestError($"{where}: moves[{fallback}] ({shown(entry.get("name"))}) is rules.fallback_move, " +
                                 "which pays nothing: give it no cost");
      }

      foreach ((int i, MoveInfo move) in moves.Index().Where(one => one.Index != fallback))
      {
         foreach (MoveCost cost in move.cost.Where(cost => cost.formula is null))
         {
            check_cost(i, move, cost, where);
         }
      }
   }

   /// <summary>The highest value a pool can have.</summary>
   public long reach(ResourceInfo pool)
   {
      return pool.of_moves
         ? Math.Min(highest_max(pool, moves), pool.storage_max)
         : Math.Min(stats[pool.stat].bounds!.Value.high, pool.storage_max);
   }

   private void check_cost(int index, MoveInfo move, MoveCost cost, string where)
   {
      ResourceInfo pool = resources[cost.resource];
      (long top, string why) = pool.of_moves ? top_of(pool, move)
                                             : (cap(pool), $"its stat {quote(stats[pool.stat].name)}");

      if (cost.amount > top || (pool.faints && cost.amount >= top))
      {
         string rule = pool.faints
            ? "paying never faints the user, so the pool must hold more than the cost"
            : "the move is usable only while the pool holds at least the cost";
         throw new ManifestError($"{where}: moves[{index}].cost.{pool.name}: {cost.amount} can never be paid: the " +
                                 $"{pool.name} pool holds at most {top} ({why}), and {rule}");
      }
   }

   private (long top, string why) top_of(ResourceInfo pool, MoveInfo move)
   {
      long most = cap(pool);
      int given = move.bases[pool.slot];
      return pool.max is null
         ? (Math.Min(given, most), $"the move's base {quote(pool.base_field)} is {given}")
         : (Math.Min(highest_max(pool, [move]), most),
            $"its max formula {quote(pool.max)} of the move's base {given} and the raises");
   }

   /// <summary>The highest value a pool's storage, stat and role leave room for.</summary>
   public long cap(ResourceInfo pool)
   {
      long most = pool.of_moves
         ? pool.storage_max
         : Math.Min(stats[pool.stat].bounds?.high ?? rules.stat_cap, U16_MAX);
      return pool.persist_name is null ? most : Math.Min(most, layout.highest_value(pool.persist_name));
   }

   private Bounds raises_of(ResourceInfo pool)
   {
      return new Bounds(0, pool.raises_name is null ? 0 : layout.highest_value(pool.raises_name));
   }

   private static Bounds bases_of(ResourceInfo pool, IReadOnlyList<MoveInfo> moves)
   {
      return Bounds.around(moves.Select(move => (long)move.bases[pool.slot]).DefaultIfEmpty(0));
   }

   private long highest_max(ResourceInfo pool, IReadOnlyList<MoveInfo> among)
   {
      if (pool.max is null)
      {
         return bases_of(pool, among).high;
      }

      Formula formula = formulas[pool.max];
      Dictionary<string, Bounds> ranges = new()
      {
         [formula.inputs[0]] = bases_of(pool, among), [formula.inputs[1]] = raises_of(pool),
      };
      return Math.Min(FormulaBounds.of(formula.tree, ranges, ruleset.constants, $"{pool.name} max").high,
                      formula.range.high);
   }

   private void check_pool(ResourceInfo pool, long most)
   {
      if (pool.max is not null)
      {
         string what = $"{pool.name} max";
         covers(formulas[pool.max], 0, bases_of(pool, moves), what);
         covers(formulas[pool.max], 1, raises_of(pool), what);
         within(formulas[pool.max], new Bounds(0, U8_MAX), what);
      }

      if (pool.regen_formula is not null)
      {
         check_both(formulas[pool.regen_formula], most, $"{pool.name} regen");
         within(formulas[pool.regen_formula], new Bounds(-pool.storage_max, pool.storage_max), $"{pool.name} regen");
      }
   }

   private void check_both(Formula formula, long most, string what)
   {
      covers(formula, 0, new Bounds(0, most), what);
      covers(formula, 1, new Bounds(0, most), what);
   }

   private void covers(Formula formula, int argument, Bounds need, string what)
   {
      string input = formula.inputs[argument];
      Bounds have = formula.ranges[input];

      if (!have.holds(need))
      {
         throw new ManifestError($"{ruleset_name}: {formula.name} ({what}): input {quote(input)} must cover {need} " +
                                 $"(the engine passes values in that range); it declares {have}");
      }
   }

   private void within(Formula formula, Bounds range, string what)
   {
      if (!range.holds(formula.range))
      {
         throw new ManifestError($"{ruleset_name}: {formula.name} ({what}): range must lie within {range}");
      }
   }
}
