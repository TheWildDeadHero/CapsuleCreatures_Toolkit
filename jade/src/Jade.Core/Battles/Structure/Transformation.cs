using System.Globalization;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>One context value of the transformation rules.</summary>
internal sealed record ContextRow(int index, string name, List<string> values, long low, long high, long usual,
                                  bool is_clock, List<string> readers);

/// <summary>How creatures transform, and how battles train them.</summary>
internal static class Transformation
{
   public const string KEY = "transformation";
   public const string TRAINING = "training";
   public const string CANCEL = "cancel";
   public const string BLOCKED = "blocked";
   public const string LEARN = "learn";
   public const string FORM_ROLE = "form_role";
   public const string CONTEXTS = "context_values";
   public const string CLOCK = "time_of_day";
   public const string GAIN = "gain";
   public const string STAT_CAP = "stat_cap";
   public const string TOTAL_CAP = "total_cap";
   public const string POINT = "point";
   public const string VALUES = "values";
   public const string RANGE = "range";
   public const string DEFAULT = "default";
   public const string YIELDS = "yields";
   private const string ITEM_USE = "item_use";
   private const long HIGHEST_TRAINING = Checks.U8_MAX;

   private static readonly string[] training_parts = [GAIN, STAT_CAP, TOTAL_CAP, POINT];

   /// <summary>The triggers the player can cancel; an item's own logic decides over its use.</summary>
   public static readonly IReadOnlyList<string> CANCELLABLE =
      GrowthCompiler.TRIGGERS.Where(one => one != ITEM_USE).ToList();

   public static JsonObject section(BattleProject project) => project.data_of(KEY).child(KEY) ?? [];

   public static bool learns(BattleProject project) => section(project).get(LEARN) is not false;

   public static List<ContextRow> contexts(BattleProject project)
   {
      BattleInfo? battle = project.compile().battle;
      List<(string owner, HashSet<string> used)> rules =
      [
         .. battle?.growth_rules.rules.Select(one => (one.owner, one.used)) ?? [],
         .. battle?.combine.expressions.Select(one => ($"combine_methods: {one.owner}", one.tree.used_inputs())) ?? [],
      ];
      return (section(project).array(CONTEXTS) ?? []).Index().Where(one => (one.Item as JsonObject)?.text(Given.NAME)
                                                                              is not null).Select(one =>
      {
         JsonObject given = (JsonObject)one.Item!;
         string name = given.text(Given.NAME)!;
         List<string> values = given.texts(VALUES);
         (long low, long high) = Given.is_pair(given.get(RANGE), out long a, out long b) ? (a, b)
            : (0, Math.Max(0, values.Count - 1));
         long usual = given.get(DEFAULT, low) switch
         {
            string word => values.Contains(word) ? values.IndexOf(word) : low, long number => number, _ => low,
         };
         return new ContextRow(one.Index, name, values, low, high, usual, name == CLOCK,
                               rules.Where(rule => rule.used.Contains(name)).Select(rule => rule.owner).ToList());
      }).ToList();
   }

   public static List<string> form_role_choices(BattleProject project)
   {
      return Record.rows(project).Where(row => row.is_custom && row.count == 1).Select(row => row.name).ToList();
   }

   /// <summary>The training as it stands; its caps with the engine's defaults once the data compiles.</summary>
   public static JsonObject? training(BattleProject project)
   {
      if (project.data_of(TRAINING).child(TRAINING) is not JsonObject given)
      {
         return null;
      }

      JsonObject row = JsonValues.copy_object(given);

      if (project.compile().battle?.growth_rules.training is TrainingInfo made)
      {
         row[STAT_CAP] = (long)made.stat_cap;
         row[TOTAL_CAP] = (long)made.total_cap;
      }

      return row;
   }

   /// <summary>The highest training one stat's role holds.</summary>
   public static long stat_cap_max(BattleProject project)
   {
      long? width = Record.rows(project).FirstOrDefault(row => row.name == GrowthCompiler.TRAINING_ROLE)?.width;
      return width is null ? 0 : Math.Min((1L << (int)width) - 1, HIGHEST_TRAINING);
   }

   public static List<string> gain_formulas(BattleProject project)
   {
      return Formulas.named(project).Where(
         name => Formulas.arguments_of(project, name)?.Count == GrowthCompiler.GAIN_ARGUMENTS.Count).ToList();
   }

   public static List<string> training_points(BattleProject project)
   {
      return project.compile().battle?.ruleset.points.Keys.ToList() ?? [];
   }

   public static void set_cancel(BattleProject project, IReadOnlyList<string> triggers)
   {
      foreach (string one in triggers.Where(one => !CANCELLABLE.Contains(one)))
      {
         throw new DocumentError($"cancel: triggers among {string.Join(", ", CANCELLABLE)} (got " +
                                 $"{JsonText.repr(one)}; an item's own logic transforms or fails)");
      }

      put(project, CANCEL, triggers.Count == 0 ? null : new JsonArray(triggers));
   }

   public static void set_blocked(BattleProject project, string? condition)
   {
      put(project, BLOCKED, Given.is_filled(condition) ? condition.Trim() : null);
   }

   public static void set_learn(BattleProject project, bool? learn) => put(project, LEARN, learn);

   public static void set_form_role(BattleProject project, string? role)
   {
      if (role is not null && !form_role_choices(project).Contains(role))
      {
         throw new DocumentError(
            $"form_role: a custom role of one element ({NamedList.or_none(form_role_choices(project))})");
      }

      put(project, FORM_ROLE, role);
   }

   public static void add_context(BattleProject project, string name, IReadOnlyList<string>? values = null,
                                  (long low, long high)? range = null, object? usual = null)
   {
      const int MOST = 8;

      if (section(project).array(CONTEXTS)?.Count >= MOST)
      {
         throw new DocumentError($"at most {MOST} context values (the engine's limit)");
      }

      JsonObject one = new() { [Given.NAME] = name.Trim() };
      one.put(VALUES, values is null or [] ? null : new JsonArray(values));
      one.put(RANGE, range is (long low, long high) ? new JsonArray([low, high]) : null);
      one.put(DEFAULT, usual);
      guarded(project, () => live(project).array_or_new(CONTEXTS).Add(one));
   }

   public static void remove_context(BattleProject project, string name)
   {
      JsonObject one = context(project, name);

      if (contexts(project).First(row => row.name == name).readers is { Count: > 0 } readers)
      {
         throw new DocumentError($"{JsonText.repr(name)} is read by {string.Join(", ", readers)}: change those rules " +
                                 "first");
      }

      guarded(project, () =>
      {
         JsonArray list = section(project).array(CONTEXTS)!;
         list.take(one);

         if (list.Count == 0)
         {
            section(project).Remove(CONTEXTS);
         }

         tidy(project);
      });
   }

   /// <summary>Sets a part of a context value; words and numbers may come as text, between commas.</summary>
   public static void set_context(BattleProject project, string name, string part, object? value)
   {
      JsonObject one = context(project, name);

      if (part != DEFAULT && value is string text)
      {
         List<string> words = Asked.names(text);
         value = words.Count == 0 ? null : new JsonArray(words);
      }

      if (part == RANGE && value is JsonArray range)
      {
         value = new JsonArray(range.Select(end => end is long ? end
            : long.TryParse(end as string, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out long number)
               ? number : throw new DocumentError($"range: two whole numbers lo,hi (got {JsonText.repr(range)})")));
      }

      guarded(project, () => one.put(part, value is JsonArray { Count: 0 } ? null : value));
   }

   public static void enable_training(BattleProject project, string gain)
   {
      if (project.data_of(TRAINING).child(TRAINING) is not null)
      {
         throw new DocumentError("the structure already has training (set its gain instead)");
      }

      guarded(project, () => project.data_of(TRAINING)[TRAINING] = new JsonObject { [GAIN] = gain });
   }

   public static void disable_training(BattleProject project)
   {
      guarded(project, () => project.data_of(TRAINING).Remove(TRAINING));
   }

   public static void set_training(BattleProject project, string part, object? value)
   {
      JsonObject given = project.data_of(TRAINING).child(TRAINING) ??
         throw new DocumentError("the structure has no training (enable it first)");

      if (!training_parts.Contains(part))
      {
         throw new DocumentError($"a training field is one of {string.Join(", ", training_parts)} (got " +
                                 $"{JsonText.repr(part)})");
      }

      guarded(project, () => given.put(part, value));
   }

   /// <summary>Sets the species field a stat's training gains, or none.</summary>
   public static void set_yield(BattleProject project, string stat, string? field)
   {
      JsonObject given = project.data_of(TRAINING).child(TRAINING) ??
         throw new DocumentError("the structure has no training (enable it first)");
      List<string> stats = Stats.names(project);

      if (!stats.Contains(stat))
      {
         throw new DocumentError($"no stat {JsonText.repr(stat)} ({string.Join(", ", stats)})");
      }

      if (field is not null && !SpeciesFields.names(project).Contains(field))
      {
         throw new DocumentError($"no species field {JsonText.repr(field)} (Structure > Species fields)");
      }

      guarded(project, () =>
      {
         JsonObject yields = JsonValues.copy_object(given.child(YIELDS) ?? []);
         yields.put(stat, field);
         JsonObject ordered = new(stats.Where(yields.ContainsKey).Select(one => KeyValuePair.Create(one, yields[one])));
         given.put(YIELDS, ordered.Count > 0 ? ordered : null);
      });
   }

   /// <summary>Warns when changed value names get other numbers, which the game's code and saves keep.</summary>
   public static string? value_moves(BattleProject project, string name, string values)
   {
      List<string> now = Asked.names(values);

      if (contexts(project).FirstOrDefault(row => row.name == name) is not ContextRow row)
      {
         return null;
      }

      List<string> moved = [.. row.values.Index().Where(one => now.IndexOf(one.Item) is >= 0 and int at
                                                        && at != one.Index)
                                  .Select(one => $"{JsonText.repr(one.Item)} {one.Index} -> {now.IndexOf(one.Item)}")];
      List<string> gone = [.. row.values.Where(one => !now.Contains(one)).Select(one => JsonText.repr(one))];
      List<string> parts = [];

      if (moved.Count > 0)
      {
         parts.Add("moved: " + string.Join(", ", moved));
      }

      if (gone.Count > 0)
      {
         parts.Add("gone: " + string.Join(", ", gone));
      }

      return parts.Count == 0 ? null
         : $"{name}'s values are numbered by position, and the game's port answers with numbers: " +
           $"{string.Join("; ", parts)} (the game's code and saved variables keep the old numbers)";
   }

   /// <returns>How many yields name it.</returns>
   public static int follow_field(BattleProject project, string old, string? name)
   {
      JsonObject yields = project.data_of(TRAINING).child(TRAINING)?.child(YIELDS) ?? [];
      List<string> found = [];

      foreach (string stat in yields.Keys.ToList())
      {
         yields.follow(stat, old, name, stat, found);
      }

      return found.Count;
   }

   /// <returns>Whether the form role is it.</returns>
   public static bool follow_role(BattleProject project, string old, string? name)
   {
      List<string> found = [];
      section(project).follow(FORM_ROLE, old, name, "", found);
      return found.Count > 0;
   }

   private static void compile(BattleProject project)
   {
      const string WHERE = "structure";
      (RecordLayout? layout, string? problem) = Record.compile(project);
      GrowthCompiler.compile_transformation(Manifests.strip(project.data_of(KEY).child(KEY)),
                                            layout ?? throw new ManifestError(problem!), WHERE);
   }

   private static void guarded(BattleProject project, Action change) => project.guarded(change, () => compile(project));

   private static JsonObject live(BattleProject project) => project.data_of(KEY).child_or_new(KEY);

   private static void put(BattleProject project, string key, object? value)
   {
      guarded(project, () =>
      {
         live(project).put(key, value);
         tidy(project);
      });
   }

   private static void tidy(BattleProject project)
   {
      if (project.data_of(KEY).child(KEY)?.Count == 0)
      {
         project.data_of(KEY).Remove(KEY);
      }
   }

   private static JsonObject context(BattleProject project, string name)
   {
      return section(project).named(CONTEXTS, name) ?? throw new DocumentError(
         $"no context value {JsonText.repr(name)} (context values: " +
         $"{NamedList.or_none(section(project).names(CONTEXTS))})");
   }
}
