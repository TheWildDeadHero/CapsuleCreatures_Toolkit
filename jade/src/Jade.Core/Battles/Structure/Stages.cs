using System.Globalization;
using System.Text.RegularExpressions;
using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>A stage as the page lists it.</summary>
internal sealed record StageRow(int index, string? name, bool is_named, string? kind, string? stat, string? label,
                                bool is_labelled, (long low, long high)? range, string mode, JsonArray? table,
                                string? formula);

/// <summary>What a stage makes of a value.</summary>
internal sealed record StagePreview(int stage, string how, string result);

/// <summary>The stages of the structure: how much a stat, the accuracy or the critical odds are raised.</summary>
internal static partial class Stages
{
   public const string STAT = "stat";
   public const string CRIT = "crit";
   public const string TABLE = "table";
   public const string FORMULA = "formula";
   public const string NONE = "none";
   public const string RANGE = "range";
   private const string KEY = "stages";
   private const string KIND = "kind";
   private const string LABEL = "label";

   /// <summary>How a stage can change a value.</summary>
   public static readonly IReadOnlyList<string> MODES = [TABLE, FORMULA, NONE];

   /// <summary>The names in a structure.</summary>
   public static List<string> names(JsonObject data) => data.objects(KEY).Select(name_of).OfType<string>().ToList();

   /// <summary>Most stages on some platforms.</summary>
   public static int most(IReadOnlyList<string>? targets) =>
      StatCompiler.STAGE_KINDS.Count - 1 + Stats.most(targets) - 1;

   /// <summary>What a stage is of: a stat, the accuracy, the evasion or the critical odds.</summary>
   public static string? kind_of(JsonObject one)
   {
      return one.ContainsKey(KIND) ? one.text(KIND) : one.ContainsKey(STAT) ? STAT : null;
   }

   /// <summary>A stage's name; a stat's own when it states none.</summary>
   public static string? name_of(JsonObject one)
   {
      return one.ContainsKey(Given.NAME) ? one.text(Given.NAME) : kind_of(one) == STAT ? one.text(STAT) : null;
   }

   /// <summary>The stage with a name.</summary>
   public static JsonObject entry(BattleProject project, string name)
   {
      return all(project).FirstOrDefault(one => name_of(one) == name) ?? throw new DocumentError(
         $"no stage {JsonText.repr(name)} (stages: {NamedList.or_none(names(project.merged()))})");
   }

   /// <summary>The stage of a stat, or null.</summary>
   public static JsonObject? of_stat(BattleProject project, string? stat)
   {
      return all(project).FirstOrDefault(one => kind_of(one) == STAT && one.text(STAT) == stat);
   }

   /// <summary>The rows of the page.</summary>
   public static List<StageRow> rows(BattleProject project)
   {
      return all(project).Select((one, i) =>
      {
         string? kind = kind_of(one);
         string? name = name_of(one);
         string? stat = kind == STAT ? one.text(STAT) : null;
         JsonObject? of = project.data_of(Stats.KEY).objects(Stats.KEY)
                                 .FirstOrDefault(given => stat is not null && given.text(Given.NAME) == stat);
         string? label = one.text(LABEL) ?? (of is null ? name : of.text(LABEL) ?? stat);
         return new StageRow(i, name, one.ContainsKey(Given.NAME), kind, stat, label, one.ContainsKey(LABEL),
                             Given.is_pair(one.get(RANGE), out long low, out long high) ? (low, high) : null,
                             one.ContainsKey(TABLE) ? TABLE : one.get(FORMULA) is null ? NONE : FORMULA,
                             one.array(TABLE), one.text(FORMULA));
      }).ToList();
   }

   /// <summary>The formulas a stage can use: those of two arguments.</summary>
   public static List<string> formula_choices(BattleProject project)
   {
      return Formulas.named(project).Where(name => Formulas.arguments_of(project, name)?.Count == 2).ToList();
   }

   /// <summary>Adds a stage.</summary>
   public static void add(BattleProject project, string kind, string? name = null, string? stat = null,
                          (long low, long high)? range = null, int? at = null, string? label = null,
                          IReadOnlyList<string>? targets = null)
   {
      if (!StatCompiler.STAGE_KINDS.Contains(kind))
      {
         throw new DocumentError($"a stage kind is one of {string.Join(", ", StatCompiler.STAGE_KINDS)} (got " +
                                 $"{JsonText.repr(kind)})");
      }

      List<StageRow> before = rows(project);

      if (before.Count >= most(targets))
      {
         throw new DocumentError($"at most {most(targets)} stages on " +
                                 string.Join(", ", targets ?? ["the default targets"]));
      }

      JsonObject one = [];
      StageRow? model = null;

      if (kind == STAT)
      {
         check_stat(project, stat, null);
         one[STAT] = stat;
         model = shared(before);
      }
      else
      {
         if (stat is not null)
         {
            throw new DocumentError("only a stage of kind stat names a stat");
         }

         if (before.Any(row => row.kind == kind))
         {
            throw new DocumentError($"there is already a stage of kind {kind} (at most one)");
         }

         one[KIND] = kind;
      }

      string wanted = check_name(project, name ?? stat ?? kind, null);

      if (kind != STAT || wanted != stat)
      {
         one.put_first(Given.NAME, wanted);
      }

      if (label is not null)
      {
         one[LABEL] = Given.is_filled(label) ? label.Trim()
            : throw new DocumentError("a stage label can't be empty");
      }

      (long low, long high) = range is var (a, b) ? check_range(new JsonArray([a, b]))
         : model?.range ?? usual_range(kind);
      one[RANGE] = new JsonArray([low, high]);

      if (model?.table is not null && range is null)
      {
         one[TABLE] = JsonValues.copy(model.table);
      }
      else if (model?.formula is not null)
      {
         one[FORMULA] = model.formula;
      }
      else if (kind == CRIT)
      {
         one[TABLE] = blank_table(kind, low, high);
      }

      live(project).insert(one, at);
   }

   /// <summary>Takes a stage away.</summary>
   public static void remove(BattleProject project, string name)
   {
      JsonObject one = entry(project, name);

      if (logic_users(project, name) is { Count: > 0 } found)
      {
         throw new DocumentError($"stage {JsonText.repr(name)} is still used by: {Given.users(found)}");
      }

      string? before = project.ruleset_problem();
      live(project).take(one);
      project.check_ruleset_kept($"stage {JsonText.repr(name)}", before);
   }

   /// <summary>Exchanges a stage with a neighbour.</summary>
   public static void move(BattleProject project, string name, int by)
   {
      live(project).move(entry(project, name), by);
   }

   /// <summary>Renames a stage; logic follows.</summary>
   /// <returns>How many owners did.</returns>
   public static int rename(BattleProject project, string old, string name)
   {
      JsonObject one = entry(project, old);
      name = check_name(project, name, old);

      if (name == old)
      {
         return 0;
      }

      int count = LogicReferences.per_owner(LogicReferences.follow(project, [KEY], old, name)).Count;
      put_name(one, name);
      return count;
   }

   /// <summary>Changes a stage's label; null puts the usual one back.</summary>
   public static void set_label(BattleProject project, string name, string? label)
   {
      entry(project, name).put(LABEL, label is null || Given.is_filled(label) ? label?.Trim()
                                  : throw new DocumentError(
                                     "a stage label can't be empty (None puts the default back)"));
   }

   /// <summary>Changes the stat of a stage.</summary>
   public static void set_stat(BattleProject project, string name, string stat)
   {
      JsonObject one = entry(project, name);

      if (kind_of(one) != STAT)
      {
         throw new DocumentError("only a stage of kind stat names a stat");
      }

      check_stat(project, stat, one);
      bool is_named = one.ContainsKey(Given.NAME);
      one[STAT] = stat;

      if (!is_named)
      {
         put_name(one, name);
      }
   }

   /// <summary>Changes how far a stage goes down and up; the table keeps what stays.</summary>
   public static void set_range(BattleProject project, string name, long low, long high)
   {
      JsonObject one = entry(project, name);
      check_range(new JsonArray([low, high]));

      if (one.ContainsKey(TABLE))
      {
         JsonArray? old = one.array(TABLE);
         long old_low = one.array(RANGE) is [long start, ..] ? start : low;
         JsonArray table = blank_table(kind_of(one), low, high);

         for (int i = 0; i < table.Count; i++)
         {
            long at = low + i - old_low;
            table[i] = old is not null && at >= 0 && at < old.Count ? JsonValues.copy(old[(int)at]) : table[i];
         }

         one[TABLE] = table;
      }

      one[RANGE] = new JsonArray([low, high]);
   }

   /// <summary>Changes how a stage changes a value.</summary>
   public static void set_mode(BattleProject project, string name, string mode, string? formula = null)
   {
      JsonObject one = entry(project, name);

      switch (mode)
      {
         case TABLE:
            if (!one.ContainsKey(TABLE))
            {
               (long low, long high) = check_range(one.get(RANGE));
               one[TABLE] = blank_table(kind_of(one), low, high);
            }

            one.Remove(FORMULA);
            break;
         case FORMULA:
            if (kind_of(one) == CRIT)
            {
               throw new DocumentError("the crit stage takes odds (a table), not a formula");
            }

            one[FORMULA] = Given.is_filled(formula) ? formula.Trim()
               : throw new DocumentError("name the formula (a named ruleset formula of two arguments)");
            one.Remove(TABLE);
            break;
         case NONE:
            one.Remove(TABLE);
            one.Remove(FORMULA);
            break;
         default:
            throw new DocumentError($"a stage scales by one of {string.Join(", ", MODES)} (got {JsonText.repr(mode)})");
      }
   }

   /// <summary>Changes the entry of a table: a factor or odds, as n/m.</summary>
   public static void set_entry(BattleProject project, string name, long stage, string text)
   {
      JsonObject one = entry(project, name);
      (long low, long high) = check_range(one.get(RANGE));

      if (stage < low || stage > high)
      {
         throw new DocumentError($"{name}'s stages run from {low} to {high} (got {stage})");
      }

      object value = parse_entry(text, kind_of(one));
      set_mode(project, name, TABLE);
      one.array(TABLE)![(int)(stage - low)] = value;
   }

   /// <summary>A table's entry as text.</summary>
   public static string entry_text(object? value)
   {
      return value is JsonArray { Count: 2 } pair ? $"{pair[0]}/{pair[1]}" : StructureWords.shown(value);
   }

   /// <summary>Lets the stage of a stat follow its new name.</summary>
   public static void rename_stat(BattleProject project, string old, string name)
   {
      if (of_stat(project, old) is JsonObject one)
      {
         bool follows = name_of(one) == old;
         one[STAT] = name;

         if (follows)
         {
            one.Remove(Given.NAME);
         }
      }
   }

   /// <summary>Takes the stage of a stat away.</summary>
   public static void drop_stat(BattleProject project, string stat)
   {
      if (of_stat(project, stat) is JsonObject one)
      {
         live(project).take(one);
      }
   }

   /// <summary>Where the stage of one more stat goes: behind the last one's.</summary>
   public static int next_stat_index(BattleProject project)
   {
      List<StageRow> all = rows(project);
      return all.LastOrDefault(row => row.kind == STAT) is StageRow last ? last.index + 1 : all.Count;
   }

   /// <summary>What each stage makes of a value.</summary>
   public static List<StagePreview> preview(BattleProject project, string name, long value)
   {
      BattleInfo battle = project.compiled_or_throw();
      int index = battle.stages.FindIndex(one => one.name == name);

      if (index < 0)
      {
         throw new DocumentError($"no stage {JsonText.repr(name)}");
      }

      StageScale scale = battle.stages[index].scale;
      return Enumerable.Range((int)scale.range.low, (int)scale.range.high - (int)scale.range.low + 1).Select(stage =>
      {
         int at = stage - (int)scale.range.low;

         if (scale.odds is not null)
         {
            (long number, long of) = scale.odds[at];
            return new StagePreview(stage, $"{number}/{of}", $"{hundredths((double)number * Checks.PERCENT / of)} %");
         }

         string result = FormulaMath.stage_value(battle.pipelines.scope, index, value,
                                                 stage).ToString(CultureInfo.InvariantCulture);
         return scale.table is null
            ? new StagePreview(stage, scale.formula is null ? "x1" : $"formula {scale.formula}", result)
            : new StagePreview(stage, $"x{hundredths((double)scale.table[at].number / scale.table[at].of)} " +
                                      $"({scale.table[at].number}/{scale.table[at].of})", result);
      }).ToList();

      static string hundredths(double number) => number.ToString("0.00", CultureInfo.InvariantCulture);
   }

   private static List<JsonObject> all(BattleProject project) => [.. project.data_of(KEY).objects(KEY)];

   private static JsonArray live(BattleProject project) => project.data_of(KEY).array_or_new(KEY);

   private static List<string> logic_users(BattleProject project, string name)
   {
      return LogicReferences.users(project, KEY, name);
   }

   // A new stat's stage is like the others' when they are all alike.
   private static StageRow? shared(List<StageRow> rows)
   {
      List<StageRow> stats = rows.Where(row => row.kind == STAT).ToList();
      return stats.Count > 0 && stats.All(row => row.range == stats[0].range && row.formula == stats[0].formula &&
                                                 JsonValues.same(row.table, stats[0].table)) ? stats[0] : null;
   }

   private static (long low, long high) usual_range(string kind) => kind == CRIT ? (0, 4) : (-6, 6);

   private static JsonArray blank_table(string? kind, long low, long high)
   {
      return new JsonArray(Enumerable.Range(0, (int)(high - low + 1))
                                     .Select(_ => kind == CRIT ? (object)"0/1" : new JsonArray([1L, 1L])));
   }

   private static void put_name(JsonObject one, string name)
   {
      if (kind_of(one) == STAT && one.text(STAT) == name)
      {
         one.Remove(Given.NAME);
      }
      else
      {
         one.put_first(Given.NAME, name);
      }
   }

   private static object parse_entry(string text, string? kind)
   {
      Match match = quotient().Match(text);
      (long number, long of) = match.Success && long.TryParse(match.Groups[1].Value, out long a) &&
                               long.TryParse(match.Groups[2].Value, out long b) ? (a, b) : (-1, -1);
      return kind == CRIT
         ? number >= 0 && of >= 1 && number <= of ? $"{number}/{of}" : throw new DocumentError(
            $"crit odds are n/m with 0 <= n <= m and m >= 1 (got {JsonText.repr(text)})")
         : number >= 1 && of >= 1 ? new JsonArray([number, of]) : throw new DocumentError(
            $"a stage multiplier is num/den with both at least 1 (got {JsonText.repr(text)})");
   }

   private static (long low, long high) check_range(object? value)
   {
      const int LIMIT = RulesetLimits.STAGE_LIMIT;
      return Given.is_pair(value, out long low, out long high) && low is >= -LIMIT and <= 0 && high is >= 0 and <= LIMIT
         ? (low, high) : throw new DocumentError(
            $"a stage range is [lo, hi] with -{LIMIT} <= lo <= 0 <= hi <= {LIMIT} (got {JsonText.repr(value)})");
   }

   private static string check_name(BattleProject project, string name, string? current)
   {
      string given = name.Trim();
      return !Checks.is_identifier(given)
         ? throw new DocumentError($"a stage name is a lower-case identifier (got {JsonText.repr(name)})")
         : given != current && names(project.merged()).Contains(given)
            ? throw new DocumentError($"there is already a stage {JsonText.repr(given)}") : given;
   }

   private static void check_stat(BattleProject project, string? stat, JsonObject? current)
   {
      List<string> allowed = Stats.damage_stats(project);

      if (stat is null || !allowed.Contains(stat))
      {
         throw new DocumentError($"a stat's stage names a stat other than the pool stat " +
                                 $"({string.Join(", ", allowed)}; " +
                                 $"got {JsonText.repr(stat)})");
      }

      if (of_stat(project, stat) is JsonObject held && !ReferenceEquals(held, current))
      {
         throw new DocumentError($"{stat} already has a stage ({name_of(held)})");
      }
   }

   [GeneratedRegex(@"^\s*(\d+)\s*/\s*(\d+)\s*\z")]
   private static partial Regex quotient();
}
