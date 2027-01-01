using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>A type: the codes of its name, and its color's number.</summary>
internal sealed record TypeInfo(List<int> name, int color);

/// <summary>A tier of the type chart.</summary>
/// <param name="name">Its name.</param>
/// <param name="kind">"scale", "zero" (no effect) or "ko".</param>
/// <param name="q8">A scaling tier's multiplier, 256 for x1.</param>
/// <param name="exp">The same as a power of two, where the chart adds those.</param>
/// <param name="message">The number of the message it says, or <see cref="NONE8"/>.</param>
internal sealed record TierInfo(string name, string kind, int q8, int exp, int message)
{
   /// <summary>Whether it scales the damage.</summary>
   public bool is_scale => kind == ChartCompiler.SCALE;

   /// <summary>Its kind's number.</summary>
   public int kind_id => position(ChartCompiler.TIER_KINDS, kind);
}

/// <summary>What a move does to a defender's types.</summary>
/// <param name="decisive">The kind of a tier that decides alone, or null.</param>
/// <param name="tier">That tier's number, or null.</param>
/// <param name="exp">The joined power of two.</param>
/// <param name="q8">The joined multiplier.</param>
/// <param name="factors">The multipliers one by one.</param>
internal sealed record TypeEffect(string? decisive, int? tier, int exp, long q8, IReadOnlyList<long> factors);

/// <summary>A type chart.</summary>
internal sealed class ChartInfo
{
   /// <summary>Its tiers.</summary>
   public required IReadOnlyList<TierInfo> tiers { get; init; }

   /// <summary>How the tiers of several types join.</summary>
   public required string combine { get; init; }

   /// <summary>The number of the message above x1, or <see cref="NONE8"/>.</summary>
   public required int above { get; init; }

   /// <summary>The number of the message below x1, or <see cref="NONE8"/>.</summary>
   public required int below { get; init; }

   /// <summary>Most types of a species.</summary>
   public required int types_per_species { get; init; }

   /// <summary>Types a battle may add to a creature.</summary>
   public required int added_types { get; init; }

   /// <summary>The number of types.</summary>
   public required int type_count { get; init; }

   /// <summary>The tier of each matchup, attacker by attacker.</summary>
   public required IReadOnlyList<int> matchups { get; init; }

   /// <summary>The number of the way tiers join.</summary>
   public int combine_id => position(ChartCompiler.COMBINE_MODES, combine);

   /// <summary>What the pipelines know of the chart.</summary>
   public ChartScale scale
   {
      get
      {
         List<TierInfo> scaling = tiers.Where(tier => tier.is_scale).ToList();
         return new ChartScale(combine, scaling.Count > 0 ? scaling.Select(t => (long)t.q8).ToList() : [Q8_ONE],
                               scaling.Count > 0 ? scaling.Select(t => (long)t.exp).ToList() : [0],
                               types_per_species + added_types);
      }
   }

   /// <summary>What a move of a type does to a defender with some types.</summary>
   public TypeEffect effect(int move_type, IEnumerable<int> defender)
   {
      int exponent = 0;
      long factor = Q8_ONE;
      List<long> factors = [];
      bool is_type(int type) => type >= 0 && type < type_count;

      foreach (int type in defender.Where(type => is_type(move_type) && is_type(type)))
      {
         int index = matchups[move_type * type_count + type];
         TierInfo tier = tiers[index];

         if (!tier.is_scale)
         {
            return new TypeEffect(tier.kind, index, 0, Q8_ONE, []);
         }

         exponent += tier.exp;
         factor = Math.Min(U16_MAX, (factor * tier.q8) >> RulesetLimits.Q8_SHIFT);
         factors.Add(tier.q8);
      }

      return new TypeEffect(null, null, exponent,
                            combine == ChartCompiler.EXPONENT ? FormulaMath.pow2(Q8_ONE, exponent) : factor, factors);
   }
}

/// <summary>Checks the types and the type chart.</summary>
internal static class ChartCompiler
{
   /// <summary>The kind of a tier that scales the damage.</summary>
   public const string SCALE = "scale";

   /// <summary>The way of joining tiers that adds powers of two.</summary>
   public const string EXPONENT = "exponent";

   /// <summary>Most tiers.</summary>
   public const int MAX_TIERS = 8;

   /// <summary>The kinds of tiers, by number.</summary>
   public static readonly IReadOnlyList<string> TIER_KINDS = [SCALE, "zero", "ko"];

   /// <summary>The ways to join tiers, by number.</summary>
   public static readonly IReadOnlyList<string> COMBINE_MODES = [EXPONENT, "multiply", "sequential"];

   private const string DEFAULT_COMBINE = "multiply";
   private const int HIGHEST_EXPONENT = RulesetLimits.POW2_MAX_UP;
   private const int LOWEST_EXPONENT = -RulesetLimits.Q8_SHIFT;

   private static readonly HashSet<string> type_keys = ["name", "color"];

   private static readonly HashSet<string> chart_keys =
      ["tiers", "combine", "messages", "types_per_species", "added_types", "default", "matchups"];

   private static readonly HashSet<string> tier_keys = ["name", "q8", "decisive", "message"];
   private static readonly HashSet<string> message_keys = ["above", "below"];

   /// <summary>Checks the types.</summary>
   public static List<TypeInfo> compile_types(JsonArray entries, string where, BattleTexts texts)
   {
      return entries.Select((value, i) =>
      {
         JsonObject entry = check_keys(value, type_keys, $"{where}: types[{i}]");
         return new TypeInfo(texts.text(entry.get("name"), $"types[{i}].name"),
                             integer(entry.get("color", 0L), 0, U8_MAX, $"types[{i}].color"));
      }).ToList();
   }

   /// <summary>Checks the chart.</summary>
   /// <param name="value">The structure's chart.</param>
   /// <param name="types">The types' numbers.</param>
   /// <param name="where">The structure's file.</param>
   /// <param name="messages">The battle's messages, by number.</param>
   public static ChartInfo compile(object? value, NameIndex types, string where, IReadOnlyList<string?> messages)
   {
      if (value is not JsonObject given || !given.ContainsKey("tiers"))
      {
         throw new ManifestError($"{where}: chart is {{tiers, combine, messages, types_per_species, added_types, " +
                                 "default, matchups}: declare chart.tiers and move the attacker rows under " +
                                 "chart.matchups");
      }

      string place = $"{where}: chart";
      check_keys(given, chart_keys, place);

      if (given.get("combine", DEFAULT_COMBINE) is not string combine || !COMBINE_MODES.Contains(combine))
      {
         throw new ManifestError($"{place}.combine is one of {string.Join(", ", COMBINE_MODES)}");
      }

      List<TierInfo> tiers = compile_tiers(given["tiers"], combine, messages, where);
      JsonObject said = check_keys(given.get("messages", new JsonObject()), message_keys, $"{place}.messages");
      int above = message_number(said.get("above"), messages, $"{place}.messages.above");
      int below = message_number(said.get("below"), messages, $"{place}.messages.below");
      int per_species = integer(given.get("types_per_species", 1L), 1, RulesetLimits.MAX_TYPES_PER,
                                $"{place}.types_per_species");
      int added = integer(given.get("added_types", 0L), 0, RulesetLimits.MAX_TYPES_PER - per_species,
                          $"{place}.added_types (types_per_species + added_types <= {RulesetLimits.MAX_TYPES_PER})");
      int usual = given.ContainsKey("default") ? tier_of(given["default"], tiers, $"{place}.default")
         : tiers.FindIndex(tier => tier.is_scale && tier.q8 == Q8_ONE);

      if (usual < 0)
      {
         throw new ManifestError($"{place}.default: name the tier of matchups not given (no tier has q8 256)");
      }

      int count = types.names.Count;
      int[] matchups = Enumerable.Repeat(usual, count * count).ToArray();
      object? rows = given.get("matchups");

      foreach ((string attacker, object? row) in is_true(rows) ? (JsonObject)rows! : [])
      {
         int from = types.of(attacker, $"{place}.matchups");

         if (row is not JsonObject defenders)
         {
            throw new ManifestError($"{place}.matchups.{attacker} must map defending types to tiers");
         }

         foreach ((string defender, object? tier) in defenders)
         {
            int to = types.of(defender, $"{place}.matchups.{attacker}");
            matchups[from * count + to] = tier_of(tier, tiers, $"{place}.matchups.{attacker}.{defender}");
         }
      }

      return new ChartInfo
      {
         tiers = tiers, combine = combine, above = above, below = below, types_per_species = per_species,
         added_types = added, type_count = count, matchups = matchups,
      };
   }

   /// <summary>The power of two a multiplier is, or null.</summary>
   public static int? exponent_of(int q8)
   {
      for (int exponent = LOWEST_EXPONENT; exponent <= HIGHEST_EXPONENT; exponent++)
      {
         if (FormulaMath.pow2(Q8_ONE, exponent) == q8)
         {
            return exponent;
         }
      }

      return null;
   }

   private static int message_number(object? value, IReadOnlyList<string?> messages, string where)
   {
      int number = position(messages, value);
      return value is null ? NONE8
         : number >= 0 ? number
         : throw new ManifestError($"{where}: an engine message key the manifest gives " +
                                   $"({string.Join(", ", messages.OfType<string>())}) or null");
   }

   private static List<TierInfo> compile_tiers(object? value, string combine, IReadOnlyList<string?> messages,
                                               string where)
   {
      if (value is not JsonArray { Count: >= 1 and <= MAX_TIERS } entries)
      {
         throw new ManifestError($"{where}: chart.tiers lists 1 to {MAX_TIERS} tiers");
      }

      List<TierInfo> tiers = [];

      for (int i = 0; i < entries.Count; i++)
      {
         string place = $"{where}: chart.tiers[{i}]";
         tiers.Add(tier(check_keys(entries[i], tier_keys, place), tiers, combine, messages, place));
      }

      return tiers;
   }

   private static TierInfo tier(JsonObject entry, List<TierInfo> others, string combine,
                                IReadOnlyList<string?> messages, string place)
   {
      if (entry.get("name") is not string { Length: > 0 } name || others.Any(other => other.name == name))
      {
         throw new ManifestError($"{place}.name: a name no other tier uses");
      }

      if (entry.get("decisive") is object decisive)
      {
         return decisive is "zero" or "ko" && !entry.ContainsKey("q8")
            ? new TierInfo(name, (string)decisive, 0, 0,
                           message_number(entry.get("message"), messages, $"{place}.message"))
            : throw new ManifestError($"{place} ({name}): decisive is \"zero\" or \"ko\", without q8");
      }

      if (entry.ContainsKey("message"))
      {
         throw new ManifestError($"{place} ({name}): only a decisive tier has a message (a scaling result says " +
                                 "chart.messages.above / below)");
      }

      int q8 = integer(entry.get("q8"), 0, U16_MAX,
                       $"{place}.q8 ({name}: a scaling tier's Q8 factor, 256 = x1)");
      int? exponent = exponent_of(q8);

      if (combine != EXPONENT)
      {
         exponent = 0;
      }

      return new TierInfo(name, SCALE, q8, exponent ?? throw new ManifestError(
                             $"{place}.q8 ({name}): combine \"exponent\" needs a power of two times 256 " +
                             $"(2^{LOWEST_EXPONENT} to 2^{HIGHEST_EXPONENT}), got {q8}"), NONE8);
   }

   private static int tier_of(object? value, List<TierInfo> tiers, string where)
   {
      int named = tiers.FindIndex(tier => value is string name && tier.name == name);

      if (named >= 0)
      {
         return named;
      }

      if (value is long or double)
      {
         double factor = Convert.ToDouble(value);
         List<int> found = Enumerable.Range(0, tiers.Count).Where(
            i => factor == 0 ? tiers[i].kind == "zero" : tiers[i].is_scale && tiers[i].q8 == factor * Q8_ONE).ToList();

         if (found.Count == 1)
         {
            return found[0];
         }
      }

      throw new ManifestError($"{where}: a tier ({string.Join(", ", tiers.Select(tier => tier.name))}) or the " +
                              $"multiplier of exactly one tier, got {quote(value)}");
   }
}
