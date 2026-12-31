using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>One stat as the Stats page shows it.</summary>
internal sealed record StatRow(int index, string name, string label, string? formula, bool pool, bool order, bool odds,
                               bool trait, string transfer, string? shorter, int? stage_index)
{
   /// <summary>Whether the stat has a stage of its own.</summary>
   public bool stage => stage_index is not null;
}

/// <summary>The structure's stats, which the species' base values follow.</summary>
internal static class Stats
{
   public const string KEY = "stats";
   public const string FORMULA = "formula";
   public const string POOL = "pool";
   public const string ORDER = "order";
   public const string ODDS = "odds";
   public const string STAGE = "stage";
   public const string TRAIT = "trait";
   public const string TRANSFER = "transfer";
   public const string LABEL = "label";
   public const string SHORT = "short";
   private const string SPECIES = "species";
   private const string TRAITS = "traits";
   private const string BASE = "base";
   private const string TRAINING = "training";
   private const string YIELDS = "yields";

   /// <summary>The flags of a stat.</summary>
   public static readonly IReadOnlyList<string> FLAGS = [POOL, ORDER, ODDS, STAGE, TRAIT];

   private static readonly string[] exactly_one = [POOL, ORDER];
   private static readonly string[] single = [POOL, ORDER, ODDS];

   public static List<string> names(BattleProject project) => project.data_of(KEY).names(KEY);

   public static JsonObject entry(BattleProject project, string name)
   {
      return project.data_of(KEY).named(KEY, name) ?? throw new DocumentError(
         $"no stat {JsonText.repr(name)} (stats: {NamedList.or_none(names(project))})");
   }

   public static List<StatRow> rows(BattleProject project)
   {
      Dictionary<string, int> staged = Stages.rows(project).Where(row => row.stat is not null)
         .GroupBy(row => row.stat!).ToDictionary(rows => rows.Key, rows => rows.Last().index);
      return project.data_of(KEY).objects(KEY).Select((one, i) =>
      {
         string name = one.text(Given.NAME) ?? "";
         bool pool = one.get(POOL) is true;
         return new StatRow(i, name, one.text(LABEL) ?? name, one.text(FORMULA), pool, one.get(ORDER) is true,
                            one.get(ODDS) is true, one.get(TRAIT, !pool) is true, one.text(TRANSFER) ?? name,
                            one.note(SHORT), staged.TryGetValue(name, out int at) ? at : null);
      }).ToList();
   }

   /// <summary>The most stats on the given platforms.</summary>
   public static int most(IReadOnlyList<string>? targets) => Targets.least(targets, limits => limits.max_stats);

   /// <summary>The stats a hit can compare: every one but the pool stat.</summary>
   public static List<string> damage_stats(BattleProject project)
   {
      return project.data_of(KEY).objects(KEY).Where(one => one.get(POOL) is not true)
                    .Select(one => one.text(Given.NAME)).OfType<string>().ToList();
   }

   public static string? pool_stat(BattleProject project)
   {
      return project.data_of(KEY).objects(KEY).FirstOrDefault(one => one.get(POOL) is true)?.text(Given.NAME);
   }

   /// <summary>What does not fit a platform: too many stats, too many stages.</summary>
   public static List<string> limit_problems(BattleProject project, IReadOnlyList<string> targets)
   {
      int stats = rows(project).Count;
      int stages = Stages.rows(project).Count;
      List<string> found = [];

      foreach (string target in targets)
      {
         if (stats > most([target]))
         {
            found.Add($"{target}: {stats} stats, the engine takes at most {most([target])}");
         }

         if (stages > Stages.most([target]))
         {
            found.Add($"{target}: {stages} stages, the engine takes at most {Stages.most([target])}");
         }
      }

      return found;
   }

   /// <summary>What names a stat; with a name, all of it follows.</summary>
   public static List<string> follow(BattleProject project, string old, string? name = null)
   {
      List<string> found = [];

      foreach ((string list, string kind, string[] keys) in new[]
               {
                  ("categories", "category", new[] { "offense", "defense" }), (TRAITS, TRAIT, ["up", "down"]),
                  ("resources", "resource", ["stat"]),
               })
      {
         foreach (JsonObject one in project.data_of(list).objects(list))
         {
            foreach (string key in keys)
            {
               one.follow(key, old, name, $"{kind} {StructureWords.shown(one.get(Given.NAME))}", found);
            }
         }
      }

      bool has_stage = Stages.of_stat(project, old) is JsonObject stage && Stages.name_of(stage) == old;
      found.AddRange(StructureWords.follow_stat(project.merged(), old, name));
      found.AddRange(LogicReferences.per_owner(
         LogicReferences.follow(project, has_stage ? [KEY, "stages"] : [KEY], old, name)));
      return found;
   }

   public static void add(BattleProject project, string name, string? label = null, string? formula = null,
                          int? at = null, IReadOnlyList<string>? targets = null)
   {
      name = check_name(project, name, null);
      JsonArray list = live(project);

      if (list.Count >= most(targets))
      {
         throw new DocumentError($"at most {most(targets)} stats on {string.Join(", ", targets ?? Targets.USUAL)}");
      }

      if (formula is not null)
      {
         check_formula(project, formula);
      }
      else
      {
         List<StatRow> before = rows(project);
         formula = (before.FirstOrDefault(row => !row.pool) ?? before.FirstOrDefault())?.formula ??
            throw new DocumentError("name the stat's formula (a stat formula of the ruleset)");
      }

      int place = list.insert(new JsonObject
      {
         [Given.NAME] = name, [LABEL] = Given.is_filled(label) ? label.Trim() : name, [FORMULA] = formula,
      }, at);

      foreach (JsonArray row in species_rows(project))
      {
         row.insert(BattleKinds.NEW_BASE_STAT, place);
      }

      Stages.add(project, Stages.STAT, stat: name, at: Stages.next_stat_index(project), targets: targets);
   }

   public static void remove(BattleProject project, string name)
   {
      JsonObject one = entry(project, name);

      if (exactly_one.FirstOrDefault(flag => one.get(flag) is true) is string held)
      {
         throw new DocumentError($"{name} is the {held} stat: make another stat the {held} stat first");
      }

      List<string> found = follow(project, name).Where(
         user => !user.StartsWith("trait ", StringComparison.Ordinal)).ToList();

      if (found.Count > 0)
      {
         throw new DocumentError($"stat {JsonText.repr(name)} is still used by: {Given.users(found)}");
      }

      string? before = project.ruleset_problem();
      int at = live(project).position_of(one);

      foreach (JsonObject trait in project.data_of(TRAITS).objects(TRAITS))
      {
         foreach (string key in new[] { "up", "down" }.Where(key => trait.text(key) == name))
         {
            trait.Remove(key);
         }
      }

      foreach (JsonArray row in species_rows(project).Where(row => at < row.Count))
      {
         row.RemoveAt(at);
      }

      yields(project)?.Remove(name);
      Stages.drop_stat(project, name);
      RecordTransfer.drop_stat(project, name);
      live(project).take(one);
      project.check_ruleset_kept($"stat {JsonText.repr(name)}", before);
   }

   public static void move(BattleProject project, string name, int by)
   {
      JsonObject one = entry(project, name);
      int from = live(project).position_of(one);

      if (!live(project).move(one, by))
      {
         return;
      }

      foreach (JsonArray row in species_rows(project).Where(row => Math.Max(from, from + by) < row.Count))
      {
         (row[from], row[from + by]) = (row[from + by], row[from]);
      }
   }

   /// <returns>How many places followed.</returns>
   public static int rename(BattleProject project, string old, string name)
   {
      JsonObject one = entry(project, old);
      name = check_name(project, name, old);

      if (name == old)
      {
         return 0;
      }

      int count = follow(project, old, name).Count;
      one[Given.NAME] = name;

      if (yields(project) is JsonObject given && given.ContainsKey(old))
      {
         given.rename_key(old, name);
         count++;
      }

      Stages.rename_stat(project, old, name);
      RecordTransfer.rename_stat(project, old, name);
      // Transfers find the stat by its former name, unless it takes that name back.
      string transfer = one.text(TRANSFER) ?? old;
      one.put(TRANSFER, transfer == name ? null : transfer);
      return count;
   }

   public static void set_flag(BattleProject project, string name, string flag, bool on)
   {
      JsonObject one = entry(project, name);

      if (flag == STAGE)
      {
         set_stage(project, one, name, on);
         return;
      }

      if (flag == POOL && on && Stages.of_stat(project, name) is not null)
      {
         throw new DocumentError($"{name} has a stage, and the pool stat has none: take its stage off first");
      }

      if (!on && exactly_one.Contains(flag) && one.get(flag) is true)
      {
         throw new DocumentError($"{name} is the {flag} stat: set {flag} on another stat instead");
      }

      one.put(flag, flag == ODDS && !on ? null : on);

      if (on && single.Contains(flag))
      {
         foreach (JsonObject other in project.data_of(KEY).objects(KEY).Where(other => !ReferenceEquals(other, one)))
         {
            other.Remove(flag);
         }
      }
   }

   public static void set_text(BattleProject project, string name, string key, string? value)
   {
      JsonObject one = entry(project, name);

      if (value is not null && !Given.is_filled(value))
      {
         throw new DocumentError($"{key}: a non-empty text");
      }

      value = value?.Trim();

      switch (key)
      {
         case FORMULA when value is null:
            throw new DocumentError("a stat always names its formula");
         case FORMULA:
            check_formula(project, value);
            break;
         case TRANSFER when transfer_holder(project, value ?? name, name) is string holder:
            throw new DocumentError($"the transfer key {JsonText.repr(value ?? name)} is the stat " +
                                    $"{JsonText.repr(holder)}'s already (each stat needs its own key)");
         case SHORT:
            one.set_note(SHORT, value);
            return;
      }

      one.put(key, value);
   }

   private static void set_stage(BattleProject project, JsonObject one, string name, bool on)
   {
      JsonObject? stage = Stages.of_stat(project, name);

      if (on && stage is null)
      {
         if (one.get(POOL) is true)
         {
            throw new DocumentError($"{name} is the pool stat, which has no stage");
         }

         Stages.add(project, Stages.STAT, stat: name, at: Stages.next_stat_index(project), targets: project.targets());
      }
      else if (!on && stage is not null)
      {
         Stages.remove(project, Stages.name_of(stage)!);
      }
   }

   private static JsonArray live(BattleProject project) => project.data_of(KEY).array_or_new(KEY);

   private static JsonObject? yields(BattleProject project)
   {
      return project.data_of(TRAINING).child(TRAINING)?.child(YIELDS);
   }

   private static List<JsonArray> species_rows(BattleProject project)
   {
      List<JsonArray> rows = [];

      foreach (JsonObject one in project.data_of(SPECIES).objects(SPECIES))
      {
         rows.Add(one.array_or_new(BASE));
         rows.AddRange(one.objects("forms").Select(form => form.array(BASE)).OfType<JsonArray>());
      }

      return rows;
   }

   private static string? transfer_holder(BattleProject project, string key, string? current)
   {
      return rows(project).FirstOrDefault(row => row.name != current && row.transfer == key)?.name;
   }

   private static void check_formula(BattleProject project, string formula)
   {
      List<string> known = Formulas.of_stats(project);

      if (known.Count > 0 && !known.Contains(formula))
      {
         throw new DocumentError($"no stat formula {JsonText.repr(formula)} in the ruleset (stat formulas: " +
                                 $"{string.Join(", ", known)})");
      }
   }

   private static string check_name(BattleProject project, string name, string? current)
   {
      string given = name.Trim();

      if (!Checks.is_identifier(given))
      {
         throw new DocumentError($"a stat name is a lower-case identifier (got {JsonText.repr(name)})");
      }

      if (given != current && names(project).Contains(given))
      {
         throw new DocumentError($"there is already a stat {JsonText.repr(given)}");
      }

      return current is null && transfer_holder(project, given, null) is string holder
         ? throw new DocumentError($"{JsonText.repr(given)} is the transfer key of the stat {JsonText.repr(holder)} " +
                                   $"(transfers find that stat by it): pick another name, or change " +
                                   $"{JsonText.repr(holder)}'s transfer key first") : given;
   }
}
