using System.Text.RegularExpressions;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>One tier of the type chart.</summary>
internal sealed record TierRow(int index, string? name, string kind, long? q8, int? exponent, string? message, int uses,
                               bool is_default, string? shade)
{
   public double? factor => q8 / (double)RulesetLimits.Q8_ONE;
}

/// <summary>The settings of the type chart.</summary>
internal sealed record ChartOptions(string? combine, string? usual, bool is_default_given, long types_per_species,
                                    long added_types, string? above, string? below);

/// <summary>The type chart: its tiers, its matchups and how two types combine.</summary>
internal static partial class Chart
{
   public const string KEY = "chart";
   public const string DEFAULT = "default";
   public const string COMBINE = "combine";
   public const string ABOVE = "above";
   public const string BELOW = "below";
   public const string TYPES_PER_SPECIES = "types_per_species";
   public const string ADDED_TYPES = "added_types";
   public const string Q8 = "q8";
   public const string DECISIVE = "decisive";
   public const string MESSAGE = "message";
   public const string SHADE = "shade";
   public const string SCALE = ChartCompiler.SCALE;
   public const int MAX_TYPES = RulesetLimits.MAX_TYPES_PER;
   private const string TIERS = "tiers";
   private const string MATCHUPS = "matchups";
   private const string MESSAGES = "messages";
   private const string ZERO = "zero";
   private const string TYPES = "types";
   private const string DEFAULT_COMBINE = "multiply";
   private const long Q8_ONE = RulesetLimits.Q8_ONE;
   private const string NO_SCALE_MESSAGE =
      "only a decisive tier has a message (a scaling result says the above / below messages)";

   private static readonly string[] message_options = [ABOVE, BELOW];

   /// <summary>The kinds of a decisive tier.</summary>
   public static readonly IReadOnlyList<string> DECISIVE_KINDS = ChartCompiler.TIER_KINDS.Skip(1).ToList();

   /// <summary>The messages the chart can say.</summary>
   public static List<string> message_keys(BattleProject project)
   {
      return BattleMessages.declared_messages(project.data_of(MESSAGES).child(MESSAGES) ?? [])
                           .OfType<string>().ToList();
   }

   public static List<string> tier_names(BattleProject project) => read(project).names(TIERS);

   public static JsonObject tier(BattleProject project, string name)
   {
      return read(project).named(TIERS, name) ?? throw new DocumentError(
         $"no tier {JsonText.repr(name)} (tiers: {NamedList.or_none(tier_names(project))})");
   }

   public static string? default_tier(BattleProject project)
   {
      return read(project).text(DEFAULT) ?? read(project).objects(TIERS).FirstOrDefault(
         one => kind_of(one) == SCALE && one.get(Q8) is Q8_ONE)?.text(Given.NAME);
   }

   public static ChartOptions options(BattleProject project)
   {
      JsonObject chart = read(project);
      JsonObject messages = chart.child(MESSAGES) ?? [];
      return new ChartOptions(chart.text(COMBINE) ?? DEFAULT_COMBINE, default_tier(project), chart.ContainsKey(DEFAULT),
                              chart.integer(TYPES_PER_SPECIES, 1), chart.integer(ADDED_TYPES, 0), messages.text(ABOVE),
                              messages.text(BELOW));
   }

   /// <summary>The tier a cell means: its name, or the factor of exactly one tier.</summary>
   public static string? tier_of(BattleProject project, object? value)
   {
      if (value is string name)
      {
         return tier_names(project).Contains(name) ? name : null;
      }

      if (value is not (long or double))
      {
         return null;
      }

      double factor = value is long whole ? whole : (double)value;
      List<JsonObject> found = read(project).objects(TIERS).Where(
         one => factor == 0 ? kind_of(one) == ZERO
            : kind_of(one) == SCALE && one.get(Q8) is long q8 && q8 == factor * Q8_ONE).ToList();
      return found.Count == 1 ? found[0].text(Given.NAME) : null;
   }

   /// <summary>The tier of one type against another; what is no tier comes back as written.</summary>
   public static object? matchup(BattleProject project, string attacker, string defender)
   {
      JsonObject? row = read(project).child(MATCHUPS)?.child(attacker);
      return row?.ContainsKey(defender) == true ? tier_of(project, row[defender]) ?? row[defender]
         : default_tier(project);
   }

   public static List<TierRow> tiers(BattleProject project)
   {
      string? usual = default_tier(project);
      List<string?> cells = [.. (read(project).child(MATCHUPS) ?? []).Values.OfType<JsonObject>()
                                .SelectMany(row => row.Values).Select(value => tier_of(project, value))];
      return read(project).objects(TIERS).Select((one, i) =>
      {
         string? name = one.text(Given.NAME);
         long? q8 = kind_of(one) == SCALE && one.get(Q8) is long given ? given : null;
         return new TierRow(i, name, kind_of(one), q8,
                            q8 is <= int.MaxValue ? ChartCompiler.exponent_of((int)q8) : null, one.text(MESSAGE),
                            cells.Count(cell => cell == name), name == usual, one.note(SHADE));
      }).ToList();
   }

   public static List<string> type_names(BattleProject project) => project.data_of(TYPES).names(TYPES);

   public static void add_tier(BattleProject project, string name, long? q8 = null, string? decisive = null,
                               string? message = null, int? at = null)
   {
      name = check_name(project, name, null);
      JsonArray tiers = live(project).array_or_new(TIERS);

      if (tiers.Count >= ChartCompiler.MAX_TIERS)
      {
         throw new DocumentError($"at most {ChartCompiler.MAX_TIERS} tiers");
      }

      JsonObject one = new() { [Given.NAME] = name };

      if (decisive is not null)
      {
         if (!DECISIVE_KINDS.Contains(decisive) || q8 is not null)
         {
            throw new DocumentError($"a decisive tier is {string.Join(" or ", DECISIVE_KINDS)}, without q8");
         }

         one[DECISIVE] = decisive;
         one.put(MESSAGE, check_message(project, message));
      }
      else
      {
         one[Q8] = message is null ? check_q8(q8 ?? Q8_ONE) : throw new DocumentError(NO_SCALE_MESSAGE);
      }

      tiers.insert(one, at);
   }

   /// <summary>Removes a tier; the cells of a used one take another.</summary>
   public static void remove_tier(BattleProject project, string name, string? replacement = null)
   {
      JsonObject one = tier(project, name);
      int uses = rename_cells(project, name, null);
      bool is_default = read(project).text(DEFAULT) == name;

      if (replacement is null && (uses > 0 || is_default))
      {
         throw new DocumentError($"tier {JsonText.repr(name)} is used by {uses} cell(s)" +
                                 (is_default ? " and the default" : "") + ": give the tier they take instead");
      }

      if (replacement is not null)
      {
         if (replacement == name)
         {
            throw new DocumentError("a tier can't replace itself");
         }

         tier(project, replacement);
         rename_cells(project, name, replacement);

         if (is_default)
         {
            live(project)[DEFAULT] = replacement;
         }
      }

      string? before = project.ruleset_problem();
      live(project).array_or_new(TIERS).take(one);
      drop_default_cells(project);
      project.check_ruleset_kept($"tier {JsonText.repr(name)}", before);
   }

   /// <returns>How many cells followed.</returns>
   public static int rename_tier(BattleProject project, string old, string name)
   {
      JsonObject one = tier(project, old);
      name = check_name(project, name, old);

      if (name == old)
      {
         return 0;
      }

      int count = rename_cells(project, old, name);
      live(project).follow(DEFAULT, old, name, "", []);
      one[Given.NAME] = name;
      return count;
   }

   public static void move_tier(BattleProject project, string name, int by)
   {
      live(project).array_or_new(TIERS).move(tier(project, name), by);
   }

   public static void set_shade(BattleProject project, string name, string? shade)
   {
      JsonObject one = tier(project, name);
      one.set_note(SHADE, shade is null || shade_form().IsMatch(shade) ? shade
                             : throw new DocumentError($"a shade is #rrggbb (got {JsonText.repr(shade)})"));
   }

   public static void set_q8(BattleProject project, string name, long q8)
   {
      JsonObject one = tier(project, name);
      rename_cells(project, name, name);
      one[Q8] = kind_of(one) == SCALE ? check_q8(q8)
         : throw new DocumentError($"{name} is decisive: make it a scaling tier first (decisive null)");
   }

   public static void set_decisive(BattleProject project, string name, string? kind)
   {
      JsonObject one = tier(project, name);
      rename_cells(project, name, name);

      if (kind is null)
      {
         one.Remove(DECISIVE);
         one.Remove(MESSAGE);
         one[Q8] = one.get(Q8, Q8_ONE);
      }
      else if (!DECISIVE_KINDS.Contains(kind))
      {
         throw new DocumentError($"decisive is {string.Join(" or ", DECISIVE_KINDS)}, or null for a scaling tier");
      }
      else
      {
         one.Remove(Q8);
         one[DECISIVE] = kind;
      }
   }

   public static void set_tier_message(BattleProject project, string name, string? message)
   {
      JsonObject one = tier(project, name);
      rename_cells(project, name, name);

      if (kind_of(one) == SCALE && message is not null)
      {
         throw new DocumentError(NO_SCALE_MESSAGE);
      }

      one.put(MESSAGE, check_message(project, message));
   }

   public static void set_option(BattleProject project, string key, object? value)
   {
      JsonObject chart = live(project);

      if (message_options.Contains(key))
      {
         JsonObject messages = chart.child(MESSAGES) ?? [];
         messages.put(key, check_message(project, value as string));
         chart.put(MESSAGES, messages.Count > 0 ? messages : null);
         return;
      }

      if (key == COMBINE && value is not null && !ChartCompiler.COMBINE_MODES.Contains(value as string))
      {
         throw new DocumentError($"combine is one of {string.Join(", ", ChartCompiler.COMBINE_MODES)}");
      }

      if (key == DEFAULT && value is string named)
      {
         tier(project, named);
      }

      chart.put(key, value);

      if (key is TYPES_PER_SPECIES or ADDED_TYPES)
      {
         check_counts(project);
      }

      if (key == DEFAULT)
      {
         drop_default_cells(project);
      }
   }

   public static void set_matchup(BattleProject project, string attacker, string defender, object? value)
   {
      foreach (string type in new[] { attacker, defender })
      {
         if (!type_names(project).Contains(type))
         {
            throw new DocumentError($"no type {JsonText.repr(type)}");
         }
      }

      string found = tier_of(project, value) ?? throw new DocumentError(
         $"a tier ({string.Join(", ", tier_names(project))}) or the multiplier of exactly one tier, got " +
         JsonText.repr(value));
      JsonObject rows = live(project).child_or_new(MATCHUPS);
      JsonObject row = rows.child_or_new(attacker);
      row.put(defender, found == default_tier(project) ? null : found);

      if (row.Count == 0)
      {
         rows.Remove(attacker);
      }
   }

   /// <summary>The tier so many steps after a cell's.</summary>
   public static string step_tier(BattleProject project, string attacker, string defender, int by)
   {
      List<string> names = tier_names(project);

      if (names.Count == 0)
      {
         throw new DocumentError("the chart has no tiers");
      }

      int at = names.IndexOf(matchup(project, attacker, defender) as string ?? "");
      return at < 0 ? names[0] : names[(((at + by) % names.Count) + names.Count) % names.Count];
   }

   /// <returns>Whether the chart names the type.</returns>
   public static bool follow_type(JsonObject data, string old, string? name)
   {
      if (data.child(KEY)?.child(MATCHUPS) is not JsonObject rows)
      {
         return false;
      }

      bool is_found = false;

      foreach (JsonObject row in new[] { rows }.Concat(rows.Values.OfType<JsonObject>()).ToList())
      {
         is_found |= row.ContainsKey(old);

         if (name is not null && row.Remove(old, out object? cell))
         {
            row[name] = cell;
         }
      }

      return is_found;
   }

   public static void drop_type(JsonObject data, string name)
   {
      if (data.child(KEY)?.child(MATCHUPS) is not JsonObject rows)
      {
         return;
      }

      rows.Remove(name);

      foreach (string attacker in rows.Keys.ToList())
      {
         JsonObject? row = rows.child(attacker);
         row?.Remove(name);

         if (row?.Count == 0)
         {
            rows.Remove(attacker);
         }
      }
   }

   private static JsonObject read(BattleProject project) => project.data_of(KEY).child(KEY) ?? [];

   private static JsonObject live(BattleProject project) => project.data_of(KEY).child_or_new(KEY);

   private static string kind_of(JsonObject tier) => tier.text(DECISIVE) ?? SCALE;

   private static int rename_cells(BattleProject project, string old, string? name)
   {
      int count = 0;

      foreach (JsonObject row in (read(project).child(MATCHUPS) ?? []).Values.OfType<JsonObject>())
      {
         foreach (string defender in row.Keys.Where(key => tier_of(project, row[key]) == old).ToList())
         {
            count++;
            row[defender] = name ?? row[defender];
         }
      }

      return count;
   }

   private static void drop_default_cells(BattleProject project)
   {
      string? usual = default_tier(project);
      JsonObject rows = read(project).child(MATCHUPS) ?? [];

      foreach (string attacker in rows.Keys.ToList())
      {
         if (rows.child(attacker) is not JsonObject row)
         {
            continue;
         }

         foreach (string defender in row.Keys.Where(key => row.text(key) == usual && usual is not null).ToList())
         {
            row.Remove(defender);
         }

         if (row.Count == 0)
         {
            rows.Remove(attacker);
         }
      }
   }

   private static void check_counts(BattleProject project)
   {
      ChartOptions given = options(project);

      if (given.types_per_species is < 1 or > MAX_TYPES)
      {
         throw new DocumentError($"types_per_species is 1 to {MAX_TYPES}");
      }

      long room = MAX_TYPES - given.types_per_species;

      if (given.added_types < 0 || given.added_types > room)
      {
         throw new DocumentError($"added_types is 0 to {room} (types_per_species + added_types <= {MAX_TYPES})");
      }

      List<string> over = project.data_of("species").objects("species")
                                 .Where(one => one.array(TYPES)?.Count > given.types_per_species)
                                 .Select(one => StructureWords.shown(one.get(Given.NAME))).ToList();

      if (over.Count > 0)
      {
         throw new DocumentError($"these species have more than {given.types_per_species} types: " +
                                 string.Join(", ", over.Take(Given.SHOWN_USERS)));
      }
   }

   private static string check_name(BattleProject project, string name, string? current)
   {
      name = Given.is_filled(name) ? name.Trim() : throw new DocumentError("a tier name can't be empty");
      return name == current || !tier_names(project).Contains(name) ? name
         : throw new DocumentError($"there is already a tier {JsonText.repr(name)}");
   }

   private static long check_q8(long value)
   {
      return value is >= 0 and <= Checks.U16_MAX ? value : throw new DocumentError(
         $"a tier's q8 is its Q8 factor from 0 to {Checks.U16_MAX} ({Q8_ONE} = x1; got {value})");
   }

   private static string? check_message(BattleProject project, string? message)
   {
      return message is null || message_keys(project).Contains(message) ? message : throw new DocumentError(
         $"no engine message {JsonText.repr(message)} (an optional message needs its text in the battle's messages " +
         "first)");
   }

   [GeneratedRegex(@"^#[0-9a-fA-F]{6}\z")]
   private static partial Regex shade_form();
}
