using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>The rules of a battle.</summary>
internal sealed record RulesInfo
{
   /// <summary>Largest value of a stat.</summary>
   public required int stat_cap { get; init; }

   /// <summary>Highest level.</summary>
   public required int level_max { get; init; }

   /// <summary>Highest rank of a party.</summary>
   public required int rank_max { get; init; }

   /// <summary>The power of a hit against oneself.</summary>
   public required int self_hit_power { get; init; }

   /// <summary>The category of a hit against oneself.</summary>
   public required int self_hit_category { get; init; }

   /// <summary>The move used when no other can be.</summary>
   public required int fallback_move { get; init; }
}

/// <summary>Checks the rules, and whether the ruleset covers what a battle gives it.</summary>
internal static class RulesCompiler
{
   /// <summary>The highest level where nothing is said.</summary>
   public const int DEFAULT_LEVEL_MAX = 255;

   /// <summary>The lowest highest level.</summary>
   public const int MIN_LEVEL_MAX = 2;

   /// <summary>The highest highest level.</summary>
   public const int MAX_LEVEL_MAX = 255;

   /// <summary>The highest rank where nothing is said.</summary>
   public const int DEFAULT_RANK_MAX = 1;

   /// <summary>The most money a party gives.</summary>
   public const int MAX_REWARD = int.MaxValue / TurnCompiler.MAX_PARTIES;

   /// <summary>The roles behind the inputs every stat has a value of.</summary>
   public static readonly OrderedDictionary<string, string> STAT_INPUT_ROLES = new()
   {
      ["gene"] = "stat_genes", ["training"] = "stat_training", ["awaken"] = "stat_awaken",
   };

   private const string REWARD_WHY = "rewards are not negative and six of them add up inside int32";
   private static readonly IReadOnlyList<string> gone = ["confusion", "protect_chain"];

   private static readonly OrderedDictionary<string, string> moved_to_stages = new()
   {
      ["stat_stages"] = "each stat stage's \"table\"", ["accuracy_stages"] = "the accuracy stage's \"table\"",
      ["crit_odds"] = "the crit stage's \"table\" (odds)",
   };

   private static readonly HashSet<string> rules_keys =
      ["stat_cap", "level_max", "rank_max", "self_hit", "fallback_move", "allow_eggs"];

   private static readonly HashSet<string> self_hit_keys = ["power", "category"];

   /// <summary>Checks the rules.</summary>
   public static RulesInfo compile(object? value, JsonArray category_entries, IReadOnlyList<CategoryInfo> categories,
                                   NameIndex category_names, NameIndex move_names, string where)
   {
      string place = $"{where}: rules";
      refuse_former(value as JsonObject, place, where);
      JsonObject given = check_keys(value, rules_keys, place);
      JsonObject hit = check_keys(given.get("self_hit", new JsonObject()), self_hit_keys, $"{place}.self_hit");
      object? usual = category_entries.objects().Where((_, i) => categories[i].is_damaging).FirstOrDefault()?["name"];
      object? category = hit.get("category", usual);

      if (category is null || !categories[category_names.of(category, $"{place}.self_hit.category")].is_damaging)
      {
         throw new ManifestError($"{place}.self_hit.category must name a damaging category");
      }

      int level_max = integer(given.get("level_max", (long)DEFAULT_LEVEL_MAX), MIN_LEVEL_MAX, MAX_LEVEL_MAX,
                              $"{place}.level_max");
      return new RulesInfo
      {
         stat_cap = integer(given.get("stat_cap", U16_MAX), 1, U16_MAX, $"{place}.stat_cap"), level_max = level_max,
         rank_max = integer(given.get("rank_max", (long)DEFAULT_RANK_MAX), 0, U8_MAX, $"{place}.rank_max"),
         self_hit_power = integer(hit.get("power", 1L), 1, U8_MAX, $"{place}.self_hit.power"),
         self_hit_category = category_names.of(category, $"{place}.self_hit.category"),
         fallback_move = given.get("fallback_move") is null
            ? NONE16
            : move_names.of(given["fallback_move"], $"{place}.fallback_move"),
      };
   }

   /// <summary>Checks the ranges the ruleset declares against the battle's values, and finds the stats'
   /// bounds.</summary>
   public static void check_ranges(Ruleset ruleset, string ruleset_name, RulesInfo rules,
                                   IReadOnlyList<SpeciesInfo> species, IReadOnlyList<PartyInfo> parties,
                                   RecordLayout layout, IReadOnlyList<StatInfo> stats, IReadOnlyList<TraitInfo> traits)
   {
      static Bounds of(IEnumerable<int> values, long missing)
      {
         return Bounds.around(values.Select(value => (long)value).DefaultIfEmpty(missing));
      }

      Bounds level = new(1, rules.level_max);
      OrderedDictionary<string, Bounds> needed = new() { ["base"] = of(species.SelectMany(one => one.base_stats), 1) };
      Dictionary<string, Bounds> per_stat = [];

      foreach ((string input, string role) in STAT_INPUT_ROLES)
      {
         needed[input] = per_stat[input] = new Bounds(0, layout.highest_value(role));
      }

      needed["level"] = level;
      needed["yield"] = of(species.Select(one => one.exp_yield), 0);
      needed["victor_level"] = level;
      needed["participants"] = new Bounds(1, TurnCompiler.MAX_BATTLERS);
      needed["foe_rank"] = new Bounds(0, rules.rank_max);
      needed["outsider"] = Bounds.BOOL;
      needed["attempts"] = new Bounds(0, TurnCompiler.MAX_ESCAPE_ATTEMPTS);
      needed["reward_base"] = of(parties.Select(party => party.reward), 0);

      foreach ((string input, Bounds need) in needed)
      {
         check_input(ruleset, ruleset_name, input, need, "the engine passes values in that range");
      }

      if (ruleset.formulas.TryGetValue("reward", out Formula? reward) &&
          !new Bounds(0, MAX_REWARD).holds(reward.range))
      {
         throw new ManifestError($"{ruleset_name}: reward.range must lie within [0, {MAX_REWARD}] ({REWARD_WHY})");
      }

      for (int i = 0; i < stats.Count; i++)
      {
         Dictionary<string, Bounds> ranges = new(ruleset.inputs);

         foreach ((string input, Bounds range) in per_stat)
         {
            ranges[input] = range;
         }

         ranges["base"] = of(species.Select(one => one.base_stats[i]), 1);
         ranges["level"] = level;
         ranges["trait_pct"] = of(traits.Select(trait => trait.percent[i]).Prepend(PERCENT), PERCENT);
         check_stat(ruleset, ruleset_name, stats[i], ranges);
      }
   }

   /// <summary>Checks that an input of the ruleset covers the values it is given.</summary>
   public static void check_input(Ruleset ruleset, string ruleset_name, string input, Bounds need, string why)
   {
      bool found = ruleset.inputs.TryGetValue(input, out Bounds have);

      if (!found || !have.holds(need))
      {
         throw new ManifestError($"{ruleset_name}: input {quote(input)} must cover {need} ({why})" +
                                 (found ? $"; it declares {have}" : ""));
      }
   }

   private static void check_stat(Ruleset ruleset, string ruleset_name, StatInfo stat,
                                  Dictionary<string, Bounds> ranges)
   {
      Formula formula = ruleset.stat_formulas[stat.formula];

      if (!new Bounds(1, U16_MAX).holds(formula.range))
      {
         throw new ManifestError($"{ruleset_name}: stat_formulas.{stat.formula}.range must lie within " +
                                 $"[1, {U16_MAX}] (stats are stored in 16 bits and must be at least 1; stat " +
                                 $"{quote(stat.name)})");
      }

      Bounds found = FormulaBounds.of(formula.tree, ranges, ruleset.constants, $"{ruleset_name}: stat {stat.name}");
      stat.bounds = new Bounds(Math.Max(found.low, formula.range.low), Math.Min(found.high, formula.range.high));
   }

   private static void refuse_former(JsonObject? given, string place, string where)
   {
      if (gone.FirstOrDefault(key => given?.ContainsKey(key) == true) is string old)
      {
         throw new ManifestError($"{place}.{old} is gone: confusion and protection are volatile records " +
                                 "(\"volatiles\": duration, chain {den, cap}, ...) and rules.self_hit {power, " +
                                 "category} is the self-hit's");
      }

      if (moved_to_stages.Keys.FirstOrDefault(key => given?.ContainsKey(key) == true) is string moved)
      {
         throw new ManifestError($"{where}: rules.{moved} is gone: the stages hold their tables (\"stages\": " +
                                 $"{moved_to_stages[moved]}, with the stage's \"range\")");
      }
   }
}
