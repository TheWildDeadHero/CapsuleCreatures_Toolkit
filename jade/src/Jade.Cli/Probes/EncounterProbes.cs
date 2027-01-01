using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Cli.Probes;

/// <summary>Encounter tables (the Python editor's core module encounters).</summary>
internal static class EncounterProbes
{
   private static readonly Dictionary<string, EncounterName> kinds = new()
   {
      ["method"] = EncounterName.Method, ["condition"] = EncounterName.Condition, ["shared"] = EncounterName.Shared,
   };

   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table) => table.add("placed.encounters", encounters);

   private static JsonArray encounters(JsonObject request)
   {
      World world = World.open(request.text("path")!);
      JsonArray outcome =
         EditRunner.run(world.file, request.array("edits")!, (name, given) => edit(world, name, given));

      foreach (string map in world.map_names)
      {
         outcome.Add(WorldDump.list(Encounters.slot_cells(world.map(map).data),
                                    s => WorldDump.row(s.Key, WorldDump.list(s.Value, c => c.json()))));
         outcome.Add(WorldDump.list(Enumerable.Range(0, 4), slot => Encounters.describe_slot(world, map, slot)));
         outcome.Add(PlacedProbes.notices(Encounters.notices(world, map)));
      }

      outcome.Add(PlacedProbes.notices(Encounters.notices(world)));
      List<string> active = request.array("active")!.OfType<string>().ToList();

      foreach ((string? map, Document file) in Encounters.files(world))
      {
         outcome.Add(WorldDump.row(map, WorldDump.list(Encounters.tables(file.data), t => WorldDump.row(
            Encounters.format_rate(Encounters.resolved(world, t).rate),
            WorldDump.list(Encounters.shares(world, t, active), s => WorldDump.row(
                              s.weight, s.share, Encounters.format_modifiers(s.entry.array("modifiers"))))))));
      }

      world.save_all();
      return outcome;
   }

   private static object? edit(World world, string name, EditArguments given)
   {
      JsonObject file() => (given.name(0) is string map ? Encounters.map_file_or_new(world, map)
                                                        : Encounters.shared_file_or_new(world)).data;
      JsonObject data = world.file.data;

      switch (name)
      {
         case "add_method":
            Encounters.add_method(data, given.text(0), given.text(1), given.texts(2));
            return null;
         case "set_method":
            Encounters.set_method(data, given.text(0), given.text(1), given.texts(2));
            return null;
         case "add_condition":
            Encounters.add_condition(data, given.text(0));
            return null;
         case "rename":
            return (long)Encounters.rename(world, kinds[given.text(0)], given.text(1), given.text(2));
         case "remove":
            Encounters.remove(world, kinds[given.text(0)], given.text(1));
            return null;
         case "add_table":
            return (long)Encounters.add_table(file(), given.number(1), given.text(2));
         case "add_shared":
            return (long)Encounters.add_shared(file(), given.text(1));
         case "remove_table":
            Encounters.remove_table(file(), given.number(1));
            return null;
         case "set_table":
            Encounters.set_table(file(), given.number(1), given.number(2), given.text(3), given.text(4));
            return null;
         case "set_rate":
            Encounters.set_rate(file(), given.number(1), given[2]);
            return null;
         case "link":
            Encounters.link_shared(file(), given.number(1), given.text(2));
            return null;
         case "unlink":
            Encounters.unlink_shared(world, file(), given.number(1));
            return null;
         case "add_entry":
            return (long)Encounters.add_entry(file(), given.number(1), given.text(2), given.number(3), given.number(4));
         case "set_entry":
            string key = given.text(3);
            Encounters.set_entry(file(), given.number(1), given.number(2), key,
                                 key == "modifiers" ? Encounters.parse_modifiers(given.text(4)) : given[4]!);
            return null;
         case "remove_entry":
            Encounters.remove_entry(file(), given.number(1), given.number(2));
            return null;
         case "move_entry":
            return (long)Encounters.move_entry(file(), given.number(1), given.number(2), given.number(3));
         default:
            throw new InvalidOperationException($"no edit {name}");
      }
   }
}
