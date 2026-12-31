using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <content>Encounter tables of maps from another world.</content>
public static partial class Encounters
{
   private const int FIRST_COPY = 2;

   /// <summary>
   /// Brings the tables of maps from another world: shared ones become the maps' own, and the methods, conditions and
   /// battle data they need come along.
   /// </summary>
   /// <param name="world">The world they come into.</param>
   /// <param name="source">The world they are from.</param>
   /// <param name="parts">The maps' names there and here.</param>
   /// <param name="maps">The maps' copies by their new names; they name their new files afterwards.</param>
   /// <returns>What came along, in lines.</returns>
   internal static List<string> import(World world, World source, IReadOnlyList<ImportedPart> parts,
                                       IReadOnlyDictionary<string, JsonObject> maps)
   {
      OrderedDictionary<string, JsonArray> files = [];

      foreach (ImportedPart part in parts)
      {
         maps[part.new_name].Remove(MAP_FILE);

         if (map_file(source, part.name) is Document file)
         {
            files[part.new_name] = new JsonArray(tables(file.data).Select(table => own_table(source, table)));
         }
      }

      if (files.Count == 0)
      {
         return [];
      }

      List<JsonObject> all = files.Values.SelectMany(file => file.objects()).ToList();
      List<string> lines = import_world(world, source, all);

      foreach ((string name, JsonArray own) in files)
      {
         string path = world.full_path($"{FOLDER}/{name}.json");

         for (int number = FIRST_COPY; world.is_taken(path); number++)
         {
            path = world.full_path($"{FOLDER}/{name}_{number}.json");
         }

         maps[name][MAP_FILE] = PathText.relative(path, Path.GetDirectoryName(world.map_path(name))!);
         open(world, path).data[TABLES] = own;
      }

      return [$"encounters: tables of {string.Join("; ", lines.Prepend(string.Join(", ", files.Keys)))}"];
   }

   /// <summary>A table's copy with entries of its own.</summary>
   private static JsonObject own_table(World source, JsonObject table)
   {
      JsonObject copy = JsonValues.copy_object(table);

      if (copy.Remove(SHARED))
      {
         (object? rate, List<JsonObject> entries) = resolved(source, table);
         copy["rate"] = JsonValues.copy(rate ?? DEFAULT_RATE);
         copy[ENTRIES] = new JsonArray(entries.Select(JsonValues.copy_object));
      }

      return copy;
   }

   /// <summary>Gives the world the methods, conditions and battle data some tables need.</summary>
   private static List<string> import_world(World world, World source, List<JsonObject> all)
   {
      List<string> new_methods =
         all.Select(t => t.text("method") ?? "").Distinct().Except(method_names(world)).ToList();
      List<string> new_conditions = all.SelectMany(t => t.array(ENTRIES)?.objects() ?? []).SelectMany(conditions_of)
                                       .Distinct().Except(conditions(world)).ToList();

      if (methods(world).Count + new_methods.Count > EncounterCompiler.MAX_METHODS)
      {
         throw new DocumentError($"the world would have more than {EncounterCompiler.MAX_METHODS} encounter methods");
      }

      if (conditions(world).Count + new_conditions.Count > EncounterCompiler.MAX_CONDITIONS)
      {
         throw new DocumentError($"the world would have more than {EncounterCompiler.MAX_CONDITIONS} encounter " +
                                 "conditions");
      }

      List<string> lines = [];
      string? theirs = source.file.data.text("battle") is string there ? PathText.real(source.full_path(there)) : null;
      string? ours = world.file.data.text("battle") is string here ? PathText.real(world.full_path(here)) : null;
      string? battle = theirs is not null && ours is null ? PathText.relative(theirs, world.file.folder) : null;

      if (theirs is not null && ours is not null && theirs != ours)
      {
         lines.Add("encounters: species are checked against this world's battle data (the source names other)");
      }

      if (new_methods.Count > 0 || new_conditions.Count > 0 || battle is not null)
      {
         world.file.edit("Import encounters", () => add_all(world, source, new_methods, new_conditions, battle));
      }

      lines.AddRange(ImportPlan.listed("encounter methods ", new_methods));
      lines.AddRange(ImportPlan.listed("encounter conditions ", new_conditions));

      if (battle is not null)
      {
         lines.Add($"battle data {battle} (from the source world)");
      }

      return lines;
   }

   private static void add_all(World world, World source, List<string> new_methods, List<string> new_conditions,
                               string? battle)
   {
      JsonObject data = world.file.data;
      List<string> modes = MovementModes.names(data);

      foreach (string name in new_methods)
      {
         JsonObject? method = methods(source).Find(m => m.text("name") == name);
         List<string> vehicles = method?.array("vehicles")?.OfType<string>().Where(modes.Contains).ToList() ?? [];
         add_method(data, name, method?.text("trigger") ?? STEP, vehicles.Count > 0 ? vehicles : null);
      }

      foreach (string name in new_conditions)
      {
         add_condition(data, name);
      }

      if (battle is not null)
      {
         set_battle(data, battle);
      }
   }

   /// <summary>The conditions an entry names.</summary>
   private static IEnumerable<string> conditions_of(JsonObject entry)
   {
      return (entry.array(REQUIRES) ?? []).Concat(entry.array(EXCLUDES) ?? [])
             .Concat(entry.array(MODIFIERS)?.objects().Select(m => m.get("when")) ?? []).OfType<string>();
   }
}
