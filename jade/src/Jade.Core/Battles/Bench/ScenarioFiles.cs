using Jade.Core.Documents;
using Jade.Core.Games;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Battles.Bench;

/// <summary>A name in a bench scenario.</summary>
/// <param name="where">Where it stands.</param>
/// <param name="list">The list it belongs to.</param>
/// <param name="name">The name.</param>
/// <param name="put">Sets another one.</param>
internal sealed record ScenarioName(string where, string list, string name, Action<string> put);

/// <summary>The bench scenarios of a game and the battle's names in them.</summary>
internal static class ScenarioFiles
{
   public const string SCHEMA = "capsule.bench/1";
   public const string FOLDER = "bench";
   public const string SUFFIX = ".json";
   private const string MEMBER_SLOT = "passive_slot";
   private const string PARTIES = "parties";
   private const string MEMBERS = "members";
   private const string POKES = "pokes";

   /// <summary>Keys of a poke that have another name now.</summary>
   public static readonly IReadOnlyList<(string old, string now)> RETIRED_POKE_KEYS =
      [("status_turns", "status_counter"), ("escalation", "status_aux")];

   /// <summary>The lists scenarios name, with what one entry is called.</summary>
   public static readonly OrderedDictionary<string, string> LISTS = new()
   {
      ["formats"] = "format", ["weathers"] = "weather", [PARTIES] = "party", ["species"] = "species",
      ["moves"] = "move", ["traits"] = "trait", ["items"] = "item", ["statuses"] = "status",
      ["resources"] = "resource", ["volatiles"] = "volatile", ["stages"] = "stage", ["ai_profiles"] = "AI profile",
   };

   private static readonly (string key, string list)[] member_keys =
      [("species", "species"), ("trait", "traits"), ("item", "items"), ("status", "statuses")];

   /// <summary>The folder of the game.</summary>
   public static string game_folder(BattleProject project)
   {
      return Projects.GameProject.find(project.battle.path) is string found
         ? Path.GetDirectoryName(Path.GetDirectoryName(found))! : project.battle.folder;
   }

   public static string folder(BattleProject project) => Path.Combine(game_folder(project), FOLDER);

   /// <summary>A scenario's path from the game's folder.</summary>
   public static string relative(BattleProject project, string path)
   {
      string found = Path.GetRelativePath(PathText.real(game_folder(project)), PathText.real(path))
                         .Replace(Path.DirectorySeparatorChar, '/');
      return found.StartsWith("..", StringComparison.Ordinal) || Path.IsPathRooted(found) ? PathText.real(path) : found;
   }

   /// <summary>The scenarios; one that can't be read is listed too, so that it can be fixed.</summary>
   public static List<string> all(BattleProject project)
   {
      string from = folder(project);
      return !Directory.Exists(from) ? [] : Directory.EnumerateFiles(from, "*" + SUFFIX)
         .Order(PythonText.order).Where(path => read(path) is not JsonObject data || data.text("schema") == SCHEMA)
         .ToList();
   }

   /// <summary>A scenario open for editing.</summary>
   public static Document open(BattleProject project, string path) =>
      project.scenario(path, Document.open_keeping_layout);

   /// <summary>Every name of the battle in a scenario.</summary>
   public static List<ScenarioName> names_in(JsonObject scenario)
   {
      List<ScenarioName> found = [];
      value(scenario, "format", "formats", "format", found);
      value(scenario.child("field"), "weather", "weathers", "field.weather", found);

      foreach ((int i, object? one) in (scenario.array(PARTIES) ?? []).Index())
      {
         JsonObject? party = one as JsonObject;
         string where = $"{PARTIES}[{i}]";
         value(party, "data", PARTIES, $"{where}.data", found);
         value(party, "ai", "ai_profiles", $"{where}.ai", found);

         foreach ((int m, object? given) in (party?.array(MEMBERS) ?? []).Index())
         {
            JsonObject? member = given as JsonObject;
            string place = $"{where}.{MEMBERS}[{m}]";
            member_keys.ToList().ForEach(key => value(member, key.key, key.list, $"{place}.{key.key}", found));
            values(member, "moves", "moves", $"{place}.moves", found);
            keys(member, "resources", "resources", place, found);
         }
      }

      foreach ((int i, object? one) in (scenario.array(POKES) ?? []).Index())
      {
         JsonObject? poke = one as JsonObject;
         string where = $"{POKES}[{i}]";
         value(poke, "status", "statuses", $"{where}.status", found);
         value(poke, "item", "items", $"{where}.item", found);
         values(poke, "volatiles", "volatiles", $"{where}.volatiles", found);
         keys(poke, "counters", "volatiles", where, found);
         keys(poke, "stages", "stages", where, found);
         keys(poke, "resources", "resources", where, found);
      }

      foreach ((int i, object? turn) in (scenario.array("choices") ?? []).Index())
      {
         foreach ((int j, object? pick) in (turn as JsonArray ?? new JsonArray([turn])).Index())
         {
            value(pick as JsonObject, "move", "moves", $"choices[{i}]{(turn is JsonArray ? $"[{j}]" : "")}.move",
                  found);
         }
      }

      return found;
   }

   /// <summary>Lets the scenarios follow a new name.</summary>
   /// <returns>The places that followed.</returns>
   public static List<string> follow(BattleProject project, string list, string old, string name, string label)
   {
      if (!LISTS.ContainsKey(list) || old == name)
      {
         return [];
      }

      List<string> found = [];
      change(project, data => names_in(data).Any(is_it), label, (document, where) =>
      {
         foreach (ScenarioName one in names_in(document.data).Where(is_it).ToList())
         {
            one.put(name);
            found.Add($"{where}: {one.where}");
         }
      });
      return found;

      bool is_it(ScenarioName one) => one.list == list && one.name == old;
   }

   /// <summary>Lets the scenarios' members follow when passive slots move.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="moved">A slot's new place, or null when it is gone.</param>
   /// <param name="label">The label of the edit.</param>
   /// <returns>The places that followed.</returns>
   public static List<string> follow_slots(BattleProject project, Func<int, int?> moved, string label)
   {
      List<string> found = [];
      change(project, data => members(data).Any(is_moved), label, (document, where) =>
      {
         foreach ((int i, JsonObject member) in members(document.data).Index().Where(one =>
                                                                                     is_moved(one.Item)).ToList())
         {
            member.put(MEMBER_SLOT, moved((int)(long)member[MEMBER_SLOT]!) is int slot ? (long)slot : null);
            found.Add($"{where}: member {i}");
         }
      });
      return found;

      bool is_moved(JsonObject member) => member.get(MEMBER_SLOT) is long slot && moved((int)slot) != slot;
   }

   /// <summary>Whether a scenario still uses an old name of a poke's key.</summary>
   public static bool has_old_keys(BattleProject project)
   {
      return all(project).Select(PathText.real).Concat(project.scenarios.Keys)
         .Any(path => data_at(project, path) is JsonObject data && has_old_keys(data));
   }

   /// <summary>Gives the pokes' keys of every scenario their names of today.</summary>
   /// <returns>The places that changed.</returns>
   public static List<string> migrate(BattleProject project)
   {
      const string LABEL = "Migrate bench scenarios";
      List<string> found = [];
      EditGroup.run(LABEL, () => change(project, has_old_keys, LABEL, (document, where) =>
      {
         foreach ((int i, JsonObject poke) in document.data.objects(POKES).Index())
         {
            foreach ((string old, string now) in RETIRED_POKE_KEYS.Where(one => poke.ContainsKey(one.old)))
            {
               if (poke.ContainsKey(now))
               {
                  poke.Remove(old);
               }
               else
               {
                  poke.rename_key(old, now);
               }

               found.Add($"{where}: {POKES}[{i}].{old} -> {now}");
            }
         }
      }));
      return found;
   }

   private static bool has_old_keys(JsonObject scenario)
   {
      return scenario.objects(POKES).Any(poke => RETIRED_POKE_KEYS.Any(one => poke.ContainsKey(one.old)));
   }

   private static List<JsonObject> members(JsonObject scenario)
   {
      return scenario.objects(PARTIES).SelectMany(party => party.objects(MEMBERS)).ToList();
   }

   private static void change(BattleProject project, Func<JsonObject, bool> is_wanted, string label,
                              Action<Document, string> change)
   {
      foreach (string path in all(project).Select(PathText.real).Concat(project.scenarios.Keys).Distinct().ToList())
      {
         if (data_at(project, path) is JsonObject data && is_wanted(data))
         {
            Document document = open(project, path);
            document.edit(label, () => change(document, relative(project, path)));
         }
      }
   }

   private static JsonObject? data_at(BattleProject project, string path)
   {
      return project.scenarios.TryGetValue(path, out Document? opened) ? opened.data : read(path) as JsonObject;
   }

   private static object? read(string path)
   {
      try
      {
         return JsonText.load(path);
      }
      catch (Exception error) when (error is DocumentError or IOException or System.Text.Json.JsonException or
                                    UnauthorizedAccessException)
      {
         return null;
      }
   }

   private static void value(JsonObject? holder, string key, string list, string where, List<ScenarioName> found)
   {
      if (holder?.text(key) is string name)
      {
         found.Add(new ScenarioName(where, list, name, other => holder[key] = other));
      }
   }

   private static void values(JsonObject? holder, string key, string list, string where, List<ScenarioName> found)
   {
      JsonArray given = holder?.array(key) ?? [];

      foreach ((int i, object? one) in given.Index())
      {
         if (one is string name)
         {
            found.Add(new ScenarioName($"{where}[{i}]", list, name, other => given[i] = other));
         }
      }
   }

   private static void keys(JsonObject? holder, string key, string list, string where, List<ScenarioName> found)
   {
      JsonObject given = holder?.child(key) ?? [];
      found.AddRange(given.Keys.Select(
         name => new ScenarioName($"{where}.{key}.{name}", list, name, other => given.rename_key(name, other))));
   }
}
