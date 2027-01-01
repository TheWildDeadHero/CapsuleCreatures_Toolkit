using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>How creatures learn moves.</summary>
/// <param name="on_full">The number of what happens when all move slots are taken.</param>
/// <param name="default_moves">The number of the rule for a new creature's moves.</param>
internal sealed record LearnInfo(int on_full, int default_moves);

/// <summary>Who gets experience.</summary>
/// <param name="share">The number of the rule for sharing it.</param>
/// <param name="receivers">The number of the sides that get it.</param>
/// <param name="outsider">The number of the rule for creatures of another player.</param>
internal sealed record ExperienceInfo(int share, int receivers, int outsider);

/// <summary>Checks how creatures grow: the experience tables, learning and sharing.</summary>
internal static class ProgressCompiler
{
   /// <summary>The most experience of a creature.</summary>
   public const int MAX_EXPERIENCE = (1 << 24) - 1;

   /// <summary>What happens when all move slots are taken.</summary>
   public static readonly IReadOnlyList<string> LEARN_ON_FULL = ["skip", "request", "replace_oldest"];

   /// <summary>The rules for a new creature's moves.</summary>
   public static readonly IReadOnlyList<string> DEFAULT_MOVE_RULES = ["last_n_by_level", "first_n"];

   /// <summary>The rules for sharing experience.</summary>
   public static readonly IReadOnlyList<string> EXP_SHARES = ["faced", "active", "party"];

   /// <summary>The sides that get experience.</summary>
   public static readonly IReadOnlyList<string> EXP_RECEIVERS = ["human_side", "opposing_sides"];

   /// <summary>The rules for creatures of another player.</summary>
   public static readonly IReadOnlyList<string> EXP_OUTSIDERS = ["never", OWNER_ID];

   private const string OWNER_ID = "owner_id";
   private static readonly HashSet<string> learn_keys = ["on_full", "default_moves"];
   private static readonly HashSet<string> experience_keys = ["share", "receivers", "outsider"];

   /// <summary>The names of the growth curves.</summary>
   public static List<string> growth_names(object? value, string where)
   {
      return value is JsonObject { Count: > 0 } growth
         ? growth.Keys.ToList()
         : throw new ManifestError($"{where}: growth must map names to expressions");
   }

   /// <summary>The experience every level needs, curve by curve.</summary>
   public static List<List<long>> compile_growth(JsonObject growth, Ruleset ruleset, int level_max, string where)
   {
      return growth.Select(curve => RulesetCompiler.growth_table(curve.Value, ruleset.constants, level_max,
                                                                 $"{where}: growth.{curve.Key}", MAX_EXPERIENCE))
         .ToList();
   }

   /// <summary>Checks how creatures learn moves.</summary>
   public static LearnInfo compile_learn(object? value, string where)
   {
      string place = $"{where}: learn";
      JsonObject given = check_keys(value ?? new JsonObject(), learn_keys, place);
      require(given, "default_moves", DEFAULT_MOVE_RULES, place);
      return new LearnInfo(choice(given.get("on_full", LEARN_ON_FULL[0]), LEARN_ON_FULL, $"{place}.on_full",
                                  "must be one of"),
                           choice(given["default_moves"], DEFAULT_MOVE_RULES, $"{place}.default_moves",
                                  "must be one of"));
   }

   /// <summary>Checks who gets experience.</summary>
   public static ExperienceInfo compile_experience(object? value, RecordLayout layout, string where)
   {
      string place = $"{where}: exp_policy";
      JsonObject given = check_keys(value ?? new JsonObject(), experience_keys, place);
      require(given, "share", EXP_SHARES, place);
      int chosen(string key, IReadOnlyList<string> names, string? usual)
      {
         return choice(given.get(key, usual), names, $"{place}.{key}", "must be one of");
      }

      ExperienceInfo found = new(chosen("share", EXP_SHARES, null),
                                 chosen("receivers", EXP_RECEIVERS, EXP_RECEIVERS[0]),
                                 chosen("outsider", EXP_OUTSIDERS, EXP_OUTSIDERS[0]));
      return EXP_OUTSIDERS[found.outsider] == OWNER_ID && layout.find(OWNER_ID) is null
         ? throw new ManifestError($"{place}.outsider: \"owner_id\" compares the owner_id role, which the layout " +
                                   "does not hold")
         : found;
   }

   private static void require(JsonObject given, string key, IReadOnlyList<string> names, string place)
   {
      if (!given.ContainsKey(key))
      {
         throw new ManifestError($"{place}.{key}: required (one of {string.Join(", ", names)}; no default)");
      }
   }
}
