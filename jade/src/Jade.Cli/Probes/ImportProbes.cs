using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Cli.Probes;

/// <summary>Imports from another world and map groups (the Python editor's core modules importer and
/// mapgroups).</summary>
internal static class ImportProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("import.run", import);
      table.add("import.groups", groups);
   }

   private static JsonArray import(JsonObject request)
   {
      World world = World.open(request.text("path")!);
      World source = World.open(request.text("source")!);
      List<string> names(string key) => request.array(key)!.OfType<string>().ToList();
      JsonArray outcome = [];

      try
      {
         ImportPlan plan = ImportPlan.of(world, source, names("maps"), names("tilesets"));
         outcome.Add(new JsonArray(plan.lines()));
         outcome.Add(new JsonArray(WorldImport.run(world, source, plan)));
      }
      catch (Jade.Core.Documents.DocumentError e)
      {
         outcome.Add(e.Message);
      }

      world.save_all();
      return outcome;
   }

   private static JsonArray groups(JsonObject request)
   {
      World world = World.open(request.text("path")!);
      JsonArray outcome =
         EditRunner.run(world.file, request.array("edits")!, (name, given) => edit(world.file.data, name, given));
      outcome.Add(WorldDump.list(world.map_names, name => MapGroups.group_of(world.file.data, name) is { } path
                                                             ? new JsonArray(path)
                                                             : null));
      world.save_all();
      return outcome;
   }

   private static object? edit(JsonObject world, string name, EditArguments given)
   {
      switch (name)
      {
         case "add":
            MapGroups.add(world, given.texts(0)!, given.text(1));
            break;
         case "rename":
            MapGroups.rename(world, given.texts(0)!, given.text(1));
            break;
         case "remove":
            MapGroups.remove(world, given.texts(0)!);
            break;
         case "move_map":
            MapGroups.move_map(world, given.text(0), given.texts(1)!, given.index(2));
            break;
         default:
            MapGroups.move_group(world, given.texts(0)!, given.texts(1)!, given.index(2));
            break;
      }

      return null;
   }
}
