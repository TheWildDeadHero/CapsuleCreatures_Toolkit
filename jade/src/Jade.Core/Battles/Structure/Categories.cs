using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>One move category as the Categories page shows it.</summary>
internal sealed record CategoryRow(int index, string name, string? offense, string? defense, bool is_damaging,
                                   int moves, bool is_self_hit, IReadOnlyList<string> types);

/// <summary>The damaging category of a type.</summary>
internal sealed record TypeCategoryRow(string type, string? category, int moves);

/// <summary>The move categories, named by the moves or given by their types.</summary>
internal static class Categories
{
   public const string KEY = "categories";
   public const string BY_MOVE = "move";
   public const string BY_TYPE = "type";
   public const string HIT_KEY = StatCompiler.HIT_CATEGORY_KEY;
   public const string OFFENSE = "offense";
   public const string DEFENSE = "defense";
   public const string CATEGORY = "category";
   public const int MOST = 4;
   private const string TYPE_KEY = StatCompiler.CATEGORY_BY_TYPE_KEY;
   private const string MOVES = BattleKinds.MOVES;
   private const string TYPES = "types";
   private const string TYPE = "type";

   /// <summary>Where a damaging move's category comes from.</summary>
   public static readonly IReadOnlyList<string> MODES = [BY_MOVE, BY_TYPE];

   public static List<string> names(BattleProject project) => project.data_of(KEY).names(KEY);

   public static JsonObject? by_type(BattleProject project) => project.data_of(TYPE_KEY).child(TYPE_KEY);

   /// <summary>The categories of hits whose type is not their move's own.</summary>
   public static JsonObject? hit_table(BattleProject project) => project.data_of(HIT_KEY).child(HIT_KEY);

   public static string mode(BattleProject project) => by_type(project) is null ? BY_MOVE : BY_TYPE;

   public static List<string> damaging(BattleProject project)
   {
      List<JsonObject> listed = all(project);

      try
      {
         return compile(project, listed).Zip(listed).Where(one => one.First.is_damaging)
                                        .Select(one => one.Second.text(Given.NAME)!).ToList();
      }
      catch (ManifestError error)
      {
         throw new DocumentError(error.Message);
      }
   }

   /// <summary>The category a move has: its own, its type's, or the first.</summary>
   public static string? of(BattleProject project, JsonObject move)
   {
      return move.ContainsKey(CATEGORY) ? move.text(CATEGORY)
         : by_type(project) is JsonObject rule && move.text(TYPE) is string type && rule.ContainsKey(type)
            ? rule.text(type) : all(project).FirstOrDefault()?.text(Given.NAME);
   }

   public static List<CategoryRow> rows(BattleProject project)
   {
      List<string?> taken = moves(project).Select(move => of(project, move)).ToList();
      string? self_hit = project.merged().child("rules")?.child("self_hit")?.text(CATEGORY);
      JsonObject rule = by_type(project) ?? [];
      return all(project).Select((one, i) =>
      {
         string? name = one.text(Given.NAME);
         return new CategoryRow(i, name ?? "", one.text(OFFENSE), one.text(DEFENSE), one.ContainsKey(OFFENSE),
                                taken.Count(given => given == name), name is not null && self_hit == name,
                                rule.Keys.Where(type => rule.text(type) == name).ToList());
      }).ToList();
   }

   public static List<TypeCategoryRow> type_rows(BattleProject project)
   {
      if (by_type(project) is not JsonObject rule)
      {
         return [];
      }

      List<string> counted = damaging(project);
      return type_names(project).Select(type => new TypeCategoryRow(
         type, rule.text(type),
         moves(project).Count(move => move.text(TYPE) == type && of(project, move) is string given &&
                                      counted.Contains(given)))).ToList();
   }

   public static List<TypeCategoryRow> hit_rows(BattleProject project)
   {
      return hit_table(project) is JsonObject rule
         ? type_names(project).Select(type => new TypeCategoryRow(type, rule.text(type), 0)).ToList() : [];
   }

   /// <returns>How many moves changed their category.</returns>
   public static int set_mode(BattleProject project, string wanted, string? usual = null)
   {
      Asked.choice(wanted, MODES, "mode");

      if (wanted == mode(project))
      {
         return 0;
      }

      List<JsonObject> all_moves = moves(project);

      if (wanted == BY_MOVE)
      {
         string? first = all(project).FirstOrDefault()?.text(Given.NAME);

         foreach (JsonObject move in all_moves.Where(move => !move.ContainsKey(CATEGORY)))
         {
            string? taken = of(project, move);

            if (taken != first)
            {
               move[CATEGORY] = taken;
            }
         }

         project.data_of(TYPE_KEY).Remove(TYPE_KEY);
         return 0;
      }

      List<string> usable = usable_categories(project, usual);
      JsonObject rule = majority(project, usable, usual);
      project.data_of(HIT_KEY).Remove(HIT_KEY);
      int changed = 0;

      foreach (JsonObject move in all_moves)
      {
         string? taken = of(project, move);

         if (taken is not null && usable.Contains(taken))
         {
            changed += move.text(TYPE) is string type && rule.text(type) == taken ? 0 : 1;
            move.Remove(CATEGORY);
         }
         else
         {
            // A status move names its category: none would take its type's.
            move[CATEGORY] = taken;
         }
      }

      place(project, rule, TYPE_KEY);
      return changed;
   }

   /// <returns>How many moves changed their category.</returns>
   public static int set_type(BattleProject project, string type, string category)
   {
      JsonObject rule = by_type(project) ??
         throw new DocumentError($"moves name their category: switch to the {BY_TYPE} mode first");
      List<string> usable = check_type(project, type, category);
      rule[type] = category;
      int changed = 0;

      foreach (JsonObject move in moves(project).Where(move => move.text(TYPE) == type &&
                                                               move.text(CATEGORY) is string own &&
                                                               usable.Contains(own)))
      {
         changed += move.text(CATEGORY) == category ? 0 : 1;
         move.Remove(CATEGORY);
      }

      return changed;
   }

   /// <summary>Gives a new type its category where the types have one.</summary>
   public static void type_added(BattleProject project, string type)
   {
      foreach (JsonObject? rule in new[] { by_type(project), hit_table(project) })
      {
         if (rule?.ContainsKey(type) == false && damaging(project) is [string first, ..])
         {
            rule[type] = first;
         }
      }
   }

   public static void set_hit(BattleProject project, bool on, string? usual = null)
   {
      if (!on)
      {
         project.data_of(HIT_KEY).Remove(HIT_KEY);
         return;
      }

      if (hit_table(project) is not null)
      {
         return;
      }

      if (mode(project) == BY_TYPE)
      {
         throw new DocumentError($"{TYPE_KEY} already gives the hit types' categories (the category comes from the " +
                                 "type)");
      }

      place(project, majority(project, usable_categories(project, usual), usual), HIT_KEY);
   }

   public static void set_hit_type(BattleProject project, string type, string category)
   {
      JsonObject rule = hit_table(project) ??
         throw new DocumentError("the structure gives no hit types' categories: turn them on first");
      check_type(project, type, category);
      rule[type] = category;
   }

   public static void add(BattleProject project, string name, string? offense = null, string? defense = null,
                          int? at = null)
   {
      name = Given.is_filled(name) ? name.Trim() : throw new DocumentError("names can't be empty");

      if (names(project).Contains(name))
      {
         throw new DocumentError($"there is already a category {JsonText.repr(name)}");
      }

      if (all(project).Count >= MOST)
      {
         throw new DocumentError($"at most {MOST} categories (the engine's limit)");
      }

      check_stats(project, offense, defense);
      JsonObject made = new() { [Given.NAME] = name };
      made.put(OFFENSE, offense);
      made.put(DEFENSE, defense);
      project.data_of(KEY).array_or_new(KEY).insert(made, at);
   }

   public static void set_damage(BattleProject project, string name, string? offense, string? defense)
   {
      JsonObject one = BattleEntries.entry(project, KEY, name);
      check_stats(project, offense, defense);

      foreach ((string key, JsonObject? rule) in new[] { (TYPE_KEY, by_type(project)), (HIT_KEY, hit_table(project)) })
      {
         List<string> users = (rule ?? []).Where(given => given.Value as string == name).Select(given => given.Key)
                                          .ToList();

         if (offense is null && users.Count > 0)
         {
            throw new DocumentError($"category {JsonText.repr(name)} is the damaging category of type(s) " +
                                    $"{string.Join(", ", users)} ({key})");
         }
      }

      one.put(OFFENSE, offense);
      one.put(DEFENSE, defense);
   }

   public static void remove(BattleProject project, string name)
   {
      if (rows(project).FirstOrDefault(row => row.name == name) is { index: 0, moves: > 0 } row)
      {
         throw new DocumentError($"category {JsonText.repr(name)} is the first: {row.moves} move(s) take it (by name " +
                                 "or by default)");
      }

      BattleEntries.remove(project, KEY, name);
   }

   /// <summary>Writes the former first category into the moves that took it by default.</summary>
   public static void keep_default(BattleProject project, string? first)
   {
      List<JsonObject> listed = all(project);

      if (mode(project) != BY_MOVE || first is null || listed.Count == 0 || listed[0].text(Given.NAME) == first)
      {
         return;
      }

      foreach (JsonObject move in moves(project).Where(move => !move.ContainsKey(CATEGORY)))
      {
         move[CATEGORY] = first;
      }
   }

   private static List<JsonObject> all(BattleProject project) => [.. project.data_of(KEY).objects(KEY)];

   private static List<JsonObject> moves(BattleProject project) => [.. project.data_of(MOVES).objects(MOVES)];

   private static List<string> type_names(BattleProject project) => project.data_of(TYPES).names(TYPES);

   private static List<CategoryInfo> compile(BattleProject project, List<JsonObject> listed)
   {
      List<StatInfo> stats = project.data_of(Stats.KEY).objects(Stats.KEY).Select(one => new StatInfo
      {
         name = one.text(Given.NAME) ?? "", label = [], formula = "", pool = one.get(Stats.POOL) is true,
         order = false, odds = false, trait = false, transfer = "",
      }).ToList();
      return StatCompiler.compile_categories(new JsonArray(listed), stats, BattleProject.STRUCTURE_FILE);
   }

   private static List<string> usable_categories(BattleProject project, string? usual)
   {
      List<string> usable = damaging(project);

      if (usable.Count == 0)
      {
         throw new DocumentError("no damaging category (one with offense and defense) for the types to name");
      }

      check_damaging(usable, usual ?? usable[0]);
      return usable;
   }

   private static List<string> check_type(BattleProject project, string type, string category)
   {
      if (!type_names(project).Contains(type))
      {
         throw new DocumentError($"no type {JsonText.repr(type)}");
      }

      List<string> usable = damaging(project);
      check_damaging(usable, category);
      return usable;
   }

   private static void check_damaging(List<string> usable, string category)
   {
      if (!usable.Contains(category))
      {
         throw new DocumentError($"{JsonText.repr(category)} is not a damaging category ({string.Join(", ", usable)})");
      }
   }

   // Each type gets the category most of its damaging moves have.
   private static JsonObject majority(BattleProject project, List<string> usable, string? usual)
   {
      JsonObject rule = [];
      List<JsonObject> all_moves = moves(project);

      foreach (string type in type_names(project))
      {
         List<int> counts = usable.Select(category => all_moves.Count(
            move => move.text(TYPE) == type && of(project, move) == category)).ToList();
         rule[type] = counts.Max() > 0 ? usable[counts.IndexOf(counts.Max())] : usual ?? usable[0];
      }

      return rule;
   }

   private static void place(BattleProject project, JsonObject rule, string key)
   {
      JsonObject data = project.data_of(key);
      data.Remove(key);
      int at = data.IndexOf(KEY);
      data.Insert(at < 0 ? data.Count : at + 1, key, rule);
   }

   private static void check_stats(BattleProject project, string? offense, string? defense)
   {
      if (offense is null != defense is null)
      {
         throw new DocumentError("a damaging category names both offense and defense (neither: non-damaging)");
      }

      List<string> usable = Stats.damage_stats(project);

      foreach ((string what, string? stat) in new[] { (OFFENSE, offense), (DEFENSE, defense) })
      {
         if (stat is not null && !usable.Contains(stat))
         {
            throw new DocumentError($"{what} is a stat other than the pool stat ({string.Join(", ", usable)}; got " +
                                    $"{JsonText.repr(stat)})");
         }
      }
   }
}
