using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Cli.Probes;

/// <summary>Locations and their banners (the Python editor's core module locations).</summary>
internal static class LocationProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table) => table.add("placed.locations", locations);

   private static JsonArray locations(JsonObject request)
   {
      World world = World.open(request.text("path")!);
      world.file.edit("conditions", () => world.file.data["encounter_conditions"] = request.array("conditions"));
      JsonArray outcome =
         EditRunner.run(world.file, request.array("edits")!, (name, given) => edit(world, name, given));
      JsonObject data = world.file.data;
      outcome.Add(WorldDump.list(Locations.styles(data).Values, Locations.describe_style));
      outcome.Add(WorldDump.list(Locations.all(data), l => WorldDump.row(
         Locations.describe(l.Value), WorldDump.list(Locations.sequences(data, l.Key), Locations.describe_sequence))));
      outcome.Add(PlacedProbes.notices(Locations.notices(world, null)));
      outcome.Add(PlacedProbes.notices(Locations.notices(world, world.map_names[0])));
      world.save_all();
      return outcome;
   }

   private static object? edit(World world, string name, EditArguments given)
   {
      JsonObject data = world.file.data;
      string folder = world.file.folder;

      switch (name)
      {
         case "transition":
            Locations.set_transition(data, given.name(0));
            return null;
         case "add_style":
            Locations.add_style(data, given.text(0));
            return null;
         case "set_style":
            Locations.set_style(data, folder, given.text(0), given.fields(1)!);
            return null;
         case "rename_style":
            Locations.rename_style(data, given.text(0), given.text(1));
            return null;
         case "remove_style":
            Locations.remove_style(data, given.text(0));
            return null;
         case "add":
            Locations.add(data, given.text(0), given.text(1), given.name(2));
            return null;
         case "set_name":
            Locations.set_name(data, given.text(0), given.text(1));
            return null;
         case "set_banner":
            Locations.set_banner(data, given.text(0), given.name(1));
            return null;
         case "rename":
            Locations.rename(world, given.text(0), given.text(1));
            return null;
         case "remove":
            return new JsonArray(Locations.remove(world, given.text(0)));
         case "set_map":
            world.map(given.text(0)).edit(name,
                                          () => Locations.set_map(data, world.map(given.text(0)).data, given.name(1)));
            return null;
         case "preview":
            Locations.set_preview(data, given.text(0), given.name(1));
            return null;
         case "add_sequence":
            return (long)Locations.add_sequence(data, folder, given.text(0), given.text(1), given.texts(2));
         case "set_sequence":
            Locations.set_sequence(data, folder, given.text(0), given.number(1), given.text(2));
            return null;
         case "set_when":
            Locations.set_when(data, given.text(0), given.number(1), given.texts(2));
            return null;
         default:
            Locations.remove_sequence(data, given.text(0), given.number(1));
            return null;
      }
   }
}
