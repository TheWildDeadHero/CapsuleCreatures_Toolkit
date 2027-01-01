using Jade.Core.Json;

namespace Jade.Core.Battles;

/// <summary>Stages and type charts as older versions wrote them, which the engine no longer reads.</summary>
internal static class OldForms
{
   private const string STAGES = "stages";
   private const string STAGE_NAMES = "stage_names";
   private const string CHART = "chart";
   private const string TIERS = "tiers";
   private const string RULES = "rules";
   private const string STATS = "stats";
   private const string STAT = "stat";
   private const string CRITICAL = "crit";
   private const string STAT_FLAG = "stage";
   private const string EVASION = "evasion";
   private const string ACCURACY = "accuracy";
   private const long TYPES_PER_SPECIES = 2;

   // The tables of the rules, and the kind of stage each was for.
   private static readonly (string key, string kind)[] tables =
      [("stat_stages", STAT), ("accuracy_stages", ACCURACY), ("crit_odds", CRITICAL)];

   private static readonly (string name, string kind)[] fixed_stages =
      [(ACCURACY, ACCURACY), (EVASION, EVASION), ("critical", CRITICAL)];

   private static readonly (object multiplier, string name, object value)[] tiers =
   [
      (0.0, "none", "zero"), (0.25, "quarter", 64L), (0.5, "half", 128L), (1.0, "normal", 256L), (2.0, "twice", 512L),
      (4.0, "quad", 1024L), ("ko", "ko", "ko"),
   ];

   private static readonly OrderedDictionary<string, string> messages = new()
   {
      ["zero"] = "no_effect", ["above"] = "super_effective", ["below"] = "not_very_effective",
   };

   /// <summary>Whether the battle has any of them.</summary>
   public static bool are_used(BattleProject project)
   {
      JsonObject data = project.merged();
      return has_stages(data) || has_chart(data);
   }

   /// <summary>Turns them into what the engine reads now; the values stay.</summary>
   /// <returns>What changed.</returns>
   public static List<string> migrate(BattleProject project)
   {
      List<string> changed = [];

      if (has_stages(project.merged()))
      {
         migrate_stages(project);
         changed.Add("stages");
      }

      if (has_chart(project.merged()))
      {
         migrate_chart(project);
         changed.Add("chart");
      }

      return changed;
   }

   private static bool has_stages(JsonObject data)
   {
      return data.ContainsKey(STAGE_NAMES) || tables.Any(one => data.child(RULES)?.ContainsKey(one.key) == true) ||
             data.objects(STATS).Any(one => one.ContainsKey(STAT_FLAG));
   }

   private static bool has_chart(JsonObject data) => data.child(CHART) is JsonObject chart && !chart.ContainsKey(TIERS);

   private static void migrate_stages(BattleProject project)
   {
      JsonObject data = project.merged();
      JsonObject names = data.child(STAGE_NAMES) ?? [];
      project.battle.data.Remove(STAGE_NAMES);
      project.structure.data.Remove(STAGE_NAMES);
      Dictionary<string, JsonArray?> given = tables.ToDictionary(one => one.kind,
                                                                 one => taken(data.child(RULES), one.key));
      JsonArray made = new(data.array(STAGES) ?? []);
      HashSet<string?> kinds = made.Select(kind_of).ToHashSet();

      foreach ((string name, string kind) in fixed_stages.Where(one => !kinds.Contains(one.kind)))
      {
         JsonObject entry = new() { ["name"] = name, ["kind"] = kind };
         entry.put("label", names.text(name));
         entry["range"] = range_of(kind);
         entry.put("table", kind == EVASION ? null : given[kind]);
         made.Add(entry);
      }

      foreach (JsonObject stat in data.objects(STATS))
      {
         object? staged = stat.get(STAT_FLAG, stat.get("pool") is not true);
         stat.Remove(STAT_FLAG);

         if (staged is not true || made.OfType<JsonObject>().Any(one =>
                                                                 JsonValues.same(one.get(STAT), stat.get("name"))))
         {
            continue;
         }

         JsonObject entry = new() { [STAT] = stat.get("name"), ["range"] = range_of(STAT) };
         entry.put("table", JsonValues.copy(given[STAT]));
         made.Add(entry);
      }

      project.data_of(STAGES)[STAGES] = made;
   }

   private static void migrate_chart(BattleProject project)
   {
      JsonObject old = project.merged().child(CHART)!;
      JsonObject matchups = [];

      foreach ((string attacker, object? row) in old)
      {
         JsonObject kept = new(((row as JsonObject) ?? []).Where(one => !is_number(one.Value, 1)).Select(
            one => KeyValuePair.Create(one.Key, tier_of(one.Value))));

         if (kept.Count > 0)
         {
            matchups[attacker] = kept;
         }
      }

      project.data_of(CHART)[CHART] = new JsonObject
      {
         [TIERS] = new JsonArray(tiers.Select(one => tier(one.name, one.value))), ["combine"] = "exponent",
         ["messages"] = new JsonObject { ["above"] = messages["above"], ["below"] = messages["below"] },
         ["types_per_species"] = TYPES_PER_SPECIES, ["matchups"] = matchups,
      };
   }

   private static JsonObject tier(string name, object value)
   {
      JsonObject made = new() { ["name"] = name, [value is string ? "decisive" : "q8"] = value };
      made.put("message", value is string word ? messages.GetValueOrDefault(word) : null);
      return made;
   }

   private static object? tier_of(object? value)
   {
      return tiers.FirstOrDefault(one => one.multiplier is double number ? is_number(value, number)
                                     : one.multiplier.Equals(value)).name ?? value;
   }

   private static bool is_number(object? value, double number) => value switch
   {
      long whole => whole == number, double real => real == number, bool flag => (flag ? 1 : 0) == number, _ => false,
   };

   private static JsonArray? taken(JsonObject? rules, string key)
   {
      JsonArray? found = rules?.array(key);
      rules?.Remove(key);
      return found;
   }

   private static string? kind_of(object? entry)
   {
      return entry is JsonObject one ? one.get("kind", one.ContainsKey(STAT) ? STAT : null) as string : null;
   }

   private static JsonArray range_of(string kind) => kind == CRITICAL ? [0L, 4L] : [-6L, 6L];
}
