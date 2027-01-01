using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>A stat.</summary>
internal sealed class StatInfo
{
   /// <summary>The flag of a stat that traits change.</summary>
   public const int TRAIT_FLAG = 1;

   /// <summary>Its name in the program.</summary>
   public required string name { get; init; }

   /// <summary>The codes of its name in the game.</summary>
   public required List<int> label { get; init; }

   /// <summary>The ruleset's stat formula.</summary>
   public required string formula { get; init; }

   /// <summary>Whether it is the pool (hit points).</summary>
   public required bool pool { get; init; }

   /// <summary>Whether it decides who acts first.</summary>
   public required bool order { get; init; }

   /// <summary>Whether it goes into the odds of effects.</summary>
   public required bool odds { get; init; }

   /// <summary>Whether traits change it.</summary>
   public required bool trait { get; init; }

   /// <summary>The key that finds it in a record of another game.</summary>
   public required string transfer { get; init; }

   /// <summary>Its stage's number, or <see cref="NONE8"/>.</summary>
   public int stage { get; set; } = NONE8;

   /// <summary>The range its value reaches in this battle, once the formulas are checked.</summary>
   public Bounds? bounds { get; set; }

   /// <summary>Its flags in the engine's table.</summary>
   public int flags => trait ? TRAIT_FLAG : 0;
}

/// <summary>A stage.</summary>
internal sealed class StageInfo
{
   /// <summary>Its name in the program.</summary>
   public required string name { get; init; }

   /// <summary>The codes of its name in the game.</summary>
   public required List<int> label { get; init; }

   /// <summary>How it changes a value; its kind and range are there too.</summary>
   public required StageScale scale { get; init; }

   /// <summary>Its stat's number, or <see cref="NONE8"/>.</summary>
   public required int stat { get; init; }

   /// <summary>The number of its formula among the stages' formulas, or <see cref="NONE8"/>.</summary>
   public required int formula_id { get; init; }

   /// <summary>Its kind's number.</summary>
   public int kind_id => position(StatCompiler.STAGE_KINDS, scale.kind);
}

/// <summary>A move category: its stats' numbers (<see cref="NONE8"/> for none).</summary>
internal sealed record CategoryInfo(int offense, int defense)
{
   /// <summary>Whether its moves do damage.</summary>
   public bool is_damaging => offense != NONE8;

   /// <summary>Its flags in the engine's table.</summary>
   public int flags => is_damaging ? 1 : 0;
}

/// <summary>A trait: the codes of its name, and each stat's percentage.</summary>
internal sealed record TraitInfo(List<int> name, List<int> percent);

/// <summary>Checks stats, stages, move categories and traits.</summary>
internal static class StatCompiler
{
   /// <summary>The kinds of stages, by number.</summary>
   public static readonly IReadOnlyList<string> STAGE_KINDS = ["stat", "accuracy", "evasion", "crit"];

   /// <summary>The structure's key of the categories hits of each type have.</summary>
   public const string HIT_CATEGORY_KEY = "hit_category_by_type";

   /// <summary>The structure's key of the categories moves of each type have.</summary>
   public const string CATEGORY_BY_TYPE_KEY = "category_by_type";

   private const string STAT_KIND = "stat";
   private const string CRIT_KIND = "crit";
   private const int SINGLE_KINDS = 3;
   private const int STAGE_FORMULA_ARGUMENTS = 2;

   private static readonly HashSet<string> stat_keys =
      ["name", "label", "formula", "pool", "order", "odds", "trait", "transfer"];

   private static readonly HashSet<string> stage_keys = ["name", "kind", "stat", "label", "range", "table", "formula"];
   private static readonly HashSet<string> category_keys = ["name", "offense", "defense"];
   private static readonly HashSet<string> trait_keys = ["name", "up", "down", "pct"];

   /// <summary>Checks the stats.</summary>
   public static List<StatInfo> compile_stats(object? value, Ruleset ruleset, string ruleset_name, int most,
                                              string where, BattleTexts texts)
   {
      if (value is not JsonArray { Count: > 0 } entries)
      {
         throw new ManifestError($"{where}: stats must list at least one stat");
      }

      if (entries.Count > most)
      {
         throw new ManifestError($"{where}: at most {most} stats on this platform, got {entries.Count}");
      }

      // Every stat has a name of its own.
      _ = new NameIndex(STAT_KIND, entries, $"{where}: stats");
      List<StatInfo> stats = [];

      for (int i = 0; i < entries.Count; i++)
      {
         JsonObject entry = (JsonObject)entries[i]!;
         stats.Add(stat(entry, stats, ruleset, ruleset_name, $"{where}: stats[{i}] ({entry.text("name")})", texts));
      }

      foreach ((string key, Func<StatInfo, bool> is_chosen) in new (string, Func<StatInfo, bool>)[]
                  { ("pool", s => s.pool), ("order", s => s.order) })
      {
         List<string> chosen = stats.Where(is_chosen).Select(s => s.name).ToList();

         if (chosen.Count != 1)
         {
            throw new ManifestError($"{where}: exactly one stat is the {key} stat, got {chosen.Count}" +
                                    (chosen.Count > 0 ? $" ({string.Join(", ", chosen)})" : ""));
         }
      }

      List<string> with_odds = stats.Where(s => s.odds).Select(s => s.name).ToList();
      return with_odds.Count <= 1
         ? stats
         : throw new ManifestError($"{where}: at most one stat is the odds stat, got {with_odds.Count} " +
                                   $"({string.Join(", ", with_odds)})");
   }

   /// <summary>Checks the stages and notes each stat's.</summary>
   public static List<StageInfo> compile_stages(object? value, List<StatInfo> stats, Ruleset ruleset,
                                                string ruleset_name, int max_stats, string where, BattleTexts texts)
   {
      if ((value ?? new JsonArray()) is not JsonArray entries)
      {
         throw new ManifestError($"{where}: stages must be a list");
      }

      int most = SINGLE_KINDS + max_stats - 1;

      if (entries.Count > most)
      {
         throw new ManifestError($"{where}: at most {most} stages on this platform");
      }

      List<StageInfo> stages = [];
      Dictionary<string, int> formula_ids = [];

      for (int i = 0; i < entries.Count; i++)
      {
         string place = $"{where}: stages[{i}]";
         JsonObject entry = check_keys(entries[i], stage_keys, place);
         StageInfo made = stage(entry, stages, stats, ruleset, ruleset_name, formula_ids, place, texts);

         if (made.stat != NONE8)
         {
            stats[made.stat].stage = i;
         }

         stages.Add(made);
      }

      return stages;
   }

   /// <summary>The number of the stage of a kind, or <see cref="NONE8"/>.</summary>
   public static int stage_of_kind(IReadOnlyList<StageInfo> stages, string kind)
   {
      int index = stages.ToList().FindIndex(stage => stage.scale.kind == kind);
      return index >= 0 ? index : NONE8;
   }

   /// <summary>The number of the stat stage whose table all of them share, or <see cref="NONE8"/>.</summary>
   public static int shared_stat_stage(IReadOnlyList<StageInfo> stages)
   {
      List<StageScale> all = stages.Select(s => s.scale).Where(s => s.kind == STAT_KIND).ToList();
      return all.Count > 0 && all.All(scale => scale.range == all[0].range && scale.formula == all[0].formula &&
                                               (scale.table ?? []).SequenceEqual(all[0].table ?? []) &&
                                               scale.table is null == all[0].table is null)
         ? stage_of_kind(stages, STAT_KIND)
         : NONE8;
   }

   /// <summary>Checks the move categories.</summary>
   public static List<CategoryInfo> compile_categories(JsonArray entries, IReadOnlyList<StatInfo> stats, string where)
   {
      List<string> usable = stats.Where(s => !s.pool).Select(s => s.name).ToList();
      List<CategoryInfo> categories = [];

      for (int i = 0; i < entries.Count; i++)
      {
         JsonObject entry = (JsonObject)entries[i]!;
         string place = $"{where}: categories[{i}] ({entry.text("name")})";
         check_keys(entry, category_keys, place);

         if (entry.ContainsKey("offense") != entry.ContainsKey("defense"))
         {
            throw new ManifestError($"{place}: a damaging category names both offense and defense (neither: " +
                                    "non-damaging)");
         }

         int stat_of(string key)
         {
            return !entry.ContainsKey(key) ? NONE8
               : position(usable, entry[key]) >= 0 ? index_of(stats, entry[key])
               : throw new ManifestError($"{place}.{key}: one of {string.Join(", ", usable)} (a stat other than the " +
                                         "pool stat)");
         }

         categories.Add(new CategoryInfo(stat_of("offense"), stat_of("defense")));
      }

      return categories;
   }

   /// <summary>The category of each type's moves, or null when moves state their own.</summary>
   public static List<int>? compile_category_by_type(object? value, JsonArray types, JsonArray category_entries,
                                                     IReadOnlyList<CategoryInfo> categories, string where,
                                                     string key = CATEGORY_BY_TYPE_KEY)
   {
      if (value is null)
      {
         return null;
      }

      string place = $"{where}: {key}";

      if (value is not JsonObject given)
      {
         throw new ManifestError($"{place}: an object of type name -> damaging category name");
      }

      List<string> type_names = types.objects().Select(t => t.text("name")!).ToList();
      List<string> category_names = category_entries.objects().Select(c => c.text("name")!).ToList();
      List<string> unknown = given.Keys.Where(name => !type_names.Contains(name)).ToList();

      if (unknown.Count > 0)
      {
         throw new ManifestError($"{place}: unknown type(s) {string.Join(", ", unknown)} (types: " +
                                 $"{string.Join(", ", type_names)})");
      }

      List<string> missing = type_names.Where(name => !given.ContainsKey(name)).ToList();

      if (missing.Count > 0)
      {
         throw new ManifestError($"{place}: every type names its category; missing {string.Join(", ", missing)}");
      }

      return type_names.Select(name =>
      {
         int index = position(category_names, given[name]);

         if (index < 0)
         {
            throw new ManifestError($"{place}.{name}: one of {string.Join(", ", category_names)}");
         }

         return categories[index].is_damaging
            ? index
            : throw new ManifestError($"{place}.{name}: {category_names[index]} is not a damaging category (one with " +
                                      "offense and defense)");
      }).ToList();
   }

   /// <summary>The category of each type's hits in effect logic, or null.</summary>
   public static List<int>? compile_hit_category_by_type(object? value, JsonArray types, JsonArray category_entries,
                                                         IReadOnlyList<CategoryInfo> categories, List<int>? by_type,
                                                         string where)
   {
      return value is null ? by_type
         : by_type is null
            ? compile_category_by_type(value, types, category_entries, categories, where, HIT_CATEGORY_KEY)
            : throw new ManifestError($"{where}: {HIT_CATEGORY_KEY}: the structure's {CATEGORY_BY_TYPE_KEY} already " +
                                      "decides the category of every type (hit types too); leave one out");
   }

   /// <summary>Checks the traits.</summary>
   public static List<TraitInfo> compile_traits(JsonArray entries, IReadOnlyList<StatInfo> stats, Ruleset ruleset,
                                                string ruleset_name, string where, BattleTexts texts)
   {
      List<string> usable = stats.Where(s => s.trait).Select(s => s.name).ToList();
      List<TraitInfo> traits = [];

      for (int i = 0; i < entries.Count; i++)
      {
         string place = $"{where}: traits[{i}]";
         traits.Add(trait(check_keys(entries[i], trait_keys, place), stats, usable, place, texts));
      }

      Bounds range = ruleset.inputs.TryGetValue("trait_pct", out Bounds given) ? given : new Bounds(PERCENT, PERCENT);

      foreach (int percent in traits.SelectMany(t => t.percent.Append(PERCENT)))
      {
         if (range.clamp(percent) != percent)
         {
            throw new ManifestError($"{ruleset_name}: input trait_pct range {range} must include {percent}");
         }
      }

      return traits;
   }

   /// <summary>The number of a stat, or -1.</summary>
   public static int index_of(IReadOnlyList<StatInfo> stats, object? name)
   {
      return position(stats.Select(s => s.name).ToList(), name);
   }

   private static StatInfo stat(JsonObject entry, List<StatInfo> others, Ruleset ruleset, string ruleset_name,
                                string place, BattleTexts texts)
   {
      string name = entry.text("name")!;

      if (entry.ContainsKey("stage"))
      {
         throw new ManifestError($"{place}.stage is gone: a stat has a stage when \"stages\" lists one for it " +
                                 $"({{\"stat\": \"{name}\", \"range\": [lo, hi], \"table\": [...]}})");
      }

      check_keys(entry, stat_keys, place);

      if (!is_identifier(name))
      {
         throw new ManifestError($"{place}: a stat name is a lower-case identifier");
      }

      if (entry.text("formula") is not string formula || !ruleset.stat_formulas.ContainsKey(formula))
      {
         throw new ManifestError($"{place}.formula: names a stat formula of {ruleset_name} " +
                                 $"({listed(ruleset.stat_formulas.Keys, "it has none")}), got " +
                                 quote(entry.get("formula")));
      }

      bool pool = flag(entry, "pool", false, place);

      if (entry.get("transfer", name) is not string { Length: > 0 } transfer ||
          others.Any(other => other.transfer == transfer))
      {
         throw new ManifestError($"{place}.transfer: a key no other stat uses");
      }

      return new StatInfo
      {
         name = name, label = texts.text(entry.get("label", name), $"{place}.label"), formula = formula, pool = pool,
         order = flag(entry, "order", false, place), odds = flag(entry, "odds", false, place),
         trait = flag(entry, "trait", !pool, place), transfer = transfer,
      };
   }

   private static StageInfo stage(JsonObject entry, List<StageInfo> others, List<StatInfo> stats, Ruleset ruleset,
                                  string ruleset_name, Dictionary<string, int> formula_ids, string place,
                                  BattleTexts texts)
   {
      object? given_kind = entry.get("kind", entry.ContainsKey(STAT_KIND) ? STAT_KIND : null);

      if (given_kind is not string kind || !STAGE_KINDS.Contains(kind))
      {
         throw new ManifestError($"{place}.kind: one of {string.Join(", ", STAGE_KINDS)} (\"stat\" with \"stat\": a " +
                                 "stat name)");
      }

      int stat = stage_stat(entry, kind, others, stats, place);

      if (entry.get("name", stat != NONE8 ? stats[stat].name : null) is not string name || !is_identifier(name) ||
          others.Any(other => other.name == name))
      {
         throw new ManifestError($"{place}.name: a lower-case identifier no other stage uses (a stat's stage " +
                                 "defaults to the stat's name)");
      }

      Bounds range = stage_range(entry.get("range"), $"{place}.range ({name})");
      List<(long, long)>? table = null;
      string? formula = null;

      if (entry.ContainsKey("table"))
      {
         if (entry.get("formula") is not null)
         {
            throw new ManifestError($"{place} ({name}): a table or a formula, not both");
         }

         table = stage_table(entry["table"], kind, (int)(range.high - range.low) + 1, $"{place}.table ({name})");
      }

      if (entry.get("formula") is object given_formula)
      {
         formula = given_formula as string;

         if (kind == CRIT_KIND || formula is null ||
             ruleset.named_formulas.GetValueOrDefault(formula)?.inputs.Count != STAGE_FORMULA_ARGUMENTS)
         {
            throw new ManifestError($"{place}.formula ({name}): a named formula of {ruleset_name} with two args (the " +
                                    "value and the stage value); the crit stage takes odds instead");
         }

         formula_ids.TryAdd(formula, formula_ids.Count);
      }

      List<int> label = entry.ContainsKey("label") ? texts.text(entry["label"], $"{place}.label")
         : stat != NONE8 ? stats[stat].label
         : texts.text(name, $"{place}.name");
      return new StageInfo
      {
         name = name, label = label, stat = stat, formula_id = formula is null ? NONE8 : formula_ids[formula],
         scale = new StageScale
         {
            kind = kind, range = range, table = kind == CRIT_KIND ? null : table,
            odds = kind == CRIT_KIND ? table : null, formula = formula,
         },
      };
   }

   private static int stage_stat(JsonObject entry, string kind, List<StageInfo> others, List<StatInfo> stats,
                                 string place)
   {
      if (kind != STAT_KIND)
      {
         return entry.ContainsKey(STAT_KIND)
            ? throw new ManifestError($"{place}.stat: only a stage of kind stat names a stat")
            : others.Any(other => other.scale.kind == kind)
               ? throw new ManifestError($"{place}: a second {kind} stage (at most one)")
               : NONE8;
      }

      int stat = index_of(stats, entry.get(STAT_KIND));

      if (stat < 0 || stats[stat].pool)
      {
         throw new ManifestError($"{place}.stat: one of " +
                                 $"{string.Join(", ", stats.Where(s => !s.pool).Select(s => s.name))} (a stat other " +
                                 "than the pool stat)");
      }

      return stats[stat].stage == NONE8
         ? stat
         : throw new ManifestError($"{place}.stat: {stats[stat].name} already has a stage");
   }

   private static Bounds stage_range(object? value, string where)
   {
      return value is JsonArray { Count: PAIR } ends
         ? new Bounds(integer(ends[0], -RulesetLimits.STAGE_LIMIT, 0, where),
                      integer(ends[1], 0, RulesetLimits.STAGE_LIMIT, where))
         : throw new ManifestError($"{where}: [lo, hi] with lo <= 0 <= hi");
   }

   private static List<(long, long)> stage_table(object? value, string kind, int count, string where)
   {
      ManifestError wrong = new($"{where}: {count} {(kind == CRIT_KIND ? "odds" : "[num, den] pairs")}, one per " +
                                "stage of the range (lowest first)");

      if (value is not JsonArray rows || rows.Count != count)
      {
         throw wrong;
      }

      if (kind == CRIT_KIND)
      {
         return rows.Select(row => ((long, long))odds(row, where)).ToList();
      }

      return rows.Any(row => row is not JsonArray { Count: PAIR })
         ? throw wrong
         : rows.Cast<JsonArray>().Select(row => ((long)integer(row[0], 1, U8_MAX, where),
                                                 (long)integer(row[1], 1, U8_MAX, where))).ToList();
   }

   private static TraitInfo trait(JsonObject entry, IReadOnlyList<StatInfo> stats, List<string> usable, string place,
                                  BattleTexts texts)
   {
      object? up = entry.get("up");
      object? down = entry.get("down");
      List<int> percent = Enumerable.Repeat(PERCENT, stats.Count).ToList();
      JsonArray changes = [(long)PERCENT, (long)PERCENT];

      if (up is not null || down is not null)
      {
         changes = entry.get("pct") is JsonArray { Count: PAIR } given
            ? given
            : throw new ManifestError($"{place}.pct: [raised %, lowered %] (a trait with \"up\" or \"down\" states " +
                                      "its percentages)");
      }

      foreach ((string key, object? stat, object? change) in new[] { ("up", up, changes[0]),
                                                                     ("down", down, changes[1]) })
      {
         if (stat is null)
         {
            continue;
         }

         if (position(usable, stat) < 0)
         {
            throw new ManifestError($"{place}.{key}: one of {string.Join(", ", usable)} (a stat with the trait flag)");
         }

         percent[index_of(stats, stat)] = integer(change, 1, U8_MAX, $"{place}.pct");
      }

      if (up is not null && Equals(up, down))
      {
         percent[index_of(stats, up)] = PERCENT;
      }

      return new TraitInfo(texts.text(entry.get("name"), $"{place}.name"), percent);
   }
}
