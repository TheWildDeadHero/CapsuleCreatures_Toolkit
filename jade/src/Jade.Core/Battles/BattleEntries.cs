using Jade.Core.Battles.Content;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles;

/// <summary>The named entries of a battle: adding, renaming with everything that names them, removing.</summary>
internal static class BattleEntries
{
   private const string TYPE = "type";
   private const string CATEGORY = "category";
   private const string BASE = "base";
   private const string AI = "ai";
   private const string RESOURCES = "resources";
   private const string PCT = "pct";
   private const int FIRST_COPY = 2;

   private static readonly string[] type_tables = [StatCompiler.CATEGORY_BY_TYPE_KEY, Categories.HIT_KEY];
   private static readonly string[] trait_stats = ["up", "down"];

   /// <summary>The entries of a kind; the list is made when the battle has none.</summary>
   public static JsonArray entries(BattleProject project, string kind)
   {
      return project.data_of(BattleKinds.of(kind).key).array_or_new(kind);
   }

   /// <summary>An entry.</summary>
   /// <exception cref="DocumentError">There is none.</exception>
   public static JsonObject entry(BattleProject project, string kind, string name)
   {
      return project.data_of(BattleKinds.of(kind).key).named(kind, name) ?? throw new DocumentError(
         $"no {BattleKinds.singular(kind)} {JsonText.repr(name)}");
   }

   /// <summary>A name that is still free: the wanted one, or with a number behind it.</summary>
   public static string unique_name(BattleProject project, string kind, string wanted)
   {
      List<string> names = project.names(kind);
      return !names.Contains(wanted) ? wanted
         : Enumerable.Range(FIRST_COPY, int.MaxValue - FIRST_COPY).Select(i => $"{wanted} {i}")
                     .First(name => !names.Contains(name));
   }

   /// <summary>The fields in which moves give what they have of a resource.</summary>
   public static List<string> move_base_fields(BattleProject project)
   {
      return project.data_of(RESOURCES).objects(RESOURCES)
                    .Where(one => one.text("scope") == ResourceInfo.MOVE).Select(one => one.text(BASE))
                    .OfType<string>().ToList();
   }

   /// <summary>Adds an entry.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="kind">Its kind.</param>
   /// <param name="name">Its name.</param>
   /// <param name="copy_of">The entry it starts as a copy of, or null.</param>
   /// <param name="is_unique">Whether a taken name gets a number.</param>
   /// <returns>The name it has.</returns>
   public static string add(BattleProject project, string kind, string name, string? copy_of = null,
                            bool is_unique = false)
   {
      name = filled(name);

      if (is_unique)
      {
         name = unique_name(project, kind, name);
      }
      else if (project.names(BattleKinds.of(kind).key).Contains(name))
      {
         throw new DocumentError($"there is already a {BattleKinds.singular(kind)} {JsonText.repr(name)}");
      }

      JsonObject made = copy_of is null ? started(project, kind)
         : JsonValues.copy_object(entry(project, kind, copy_of));
      made[Given.NAME] = name;
      entries(project, kind).Add(made);

      if (kind == BattleKinds.TYPES)
      {
         Categories.type_added(project, name);
      }

      return name;
   }

   /// <summary>Renames an entry; what names it follows.</summary>
   /// <returns>How many places followed.</returns>
   public static int rename(BattleProject project, string kind, string old, string name)
   {
      name = filled(name);

      if (name == old)
      {
         return 0;
      }

      if (project.names(BattleKinds.of(kind).key).Contains(name))
      {
         throw new DocumentError($"there is already a {BattleKinds.singular(kind)} {JsonText.repr(name)}");
      }

      JsonObject one = entry(project, kind, old);
      int count = BattleReferences.follow(project, kind, old, name).Count;

      if (!BattleKinds.of(kind).is_logic)
      {
         count += Bench.ScenarioFiles.follow(project, kind, old, name, "Rename " + BattleKinds.singular(kind)).Count;
      }

      one[Given.NAME] = name;
      return count;
   }

   /// <summary>Removes an entry nothing uses.</summary>
   public static void remove(BattleProject project, string kind, string name)
   {
      JsonObject one = entry(project, kind, name);
      List<string> users = BattleReferences.follow(project, kind, name);

      if (kind == BattleKinds.TYPES)
      {
         users.RemoveAll(user => user == Chart.KEY || type_tables.Contains(user));
      }

      if (users.Count > 0)
      {
         throw new DocumentError(
            $"{BattleKinds.singular(kind)} {JsonText.repr(name)} is still used by: {Given.users(users)}");
      }

      string? before = project.ruleset_problem();

      if (kind == BattleKinds.TYPES)
      {
         Chart.drop_type(project.data_of(Chart.KEY), name);

         foreach (string table in type_tables)
         {
            project.data_of(table).child(table)?.Remove(name);
         }
      }

      entries(project, kind).take(one);
      project.check_ruleset_kept($"{BattleKinds.singular(kind)} {JsonText.repr(name)}", before);
   }

   /// <summary>Moves an entry in its list.</summary>
   public static bool move(BattleProject project, string kind, string name, int by)
   {
      JsonArray list = entries(project, kind);
      JsonObject one = entry(project, kind, name);
      string? first = (list[0] as JsonObject)?.text(Given.NAME);

      if (!list.move(one, by))
      {
         return false;
      }

      if (kind == BattleKinds.CATEGORIES)
      {
         Categories.keep_default(project, first);
      }

      return true;
   }

   /// <summary>Sets a field; null removes it.</summary>
   public static void set(BattleProject project, string kind, string name, string key, object? value)
   {
      if (key == Given.NAME)
      {
         throw new DocumentError("use rename to change a name");
      }

      JsonObject one = entry(project, kind, name);
      one.put(key, JsonValues.copy(value));

      if (kind == BattleKinds.TRAITS && trait_stats.Any(one.ContainsKey) && !one.ContainsKey(PCT))
      {
         one[PCT] = new JsonArray(trait_stats.Select(_ => (object?)(long)Checks.PERCENT));
      }
   }

   private static string filled(string name)
   {
      return Given.is_filled(name) ? name.Trim() : throw new DocumentError("names can't be empty");
   }

   private static JsonObject started(BattleProject project, string kind)
   {
      JsonObject made = BattleKinds.new_entry(kind);

      switch (kind)
      {
         case BattleKinds.MOVES:
            made[TYPE] = first(project, BattleKinds.TYPES);
            made[CATEGORY] = first(project, BattleKinds.CATEGORIES);

            if (Categories.by_type(project) is not null)
            {
               made.Remove(CATEGORY); // Each type names the category of its moves.
            }

            foreach (string field in move_base_fields(project))
            {
               made[field] = BattleKinds.NEW_RESOURCE_BASE;
            }

            break;

         case BattleKinds.SPECIES:
            made[BattleKinds.TYPES] = new JsonArray([first(project, BattleKinds.TYPES)]);
            made["growth"] = project.growth_names.FirstOrDefault() ??
                             BlankBattle.structure.child("growth")!.Keys.First();
            made[BASE] = new JsonArray(project.data_of("stats").names("stats")
                                              .Select(_ => (object?)BattleKinds.NEW_BASE_STAT));
            break;

         case BattleKinds.PARTIES when project.data_of(kind).objects(kind).FirstOrDefault()?.text(AI) is string profile:
            made[AI] = profile;
            break;

         default:
            break;
      }

      return made;
   }

   private static string first(BattleProject project, string kind)
   {
      return project.names(kind).FirstOrDefault() ??
             (kind == BattleKinds.TYPES ? BlankBattle.battle : BlankBattle.structure).names(kind)[0];
   }
}
