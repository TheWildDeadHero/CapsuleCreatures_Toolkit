using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Cli.Probes;

/// <summary>The worlds tree and its levels' rules (the Python editor's core module world_regions).</summary>
internal static class RegionProbes
{
   private static readonly string[] name_rules = ["tags", "kind", "fade_rules", "location"];

   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table) => table.add("regions.edit", edit);

   private static JsonArray edit(JsonObject request)
   {
      World world = World.open(request.text("path")!);
      string map = request.text("map")!;
      JsonArray outcome = [];

      foreach (JsonArray one in request.array("edits")!.OfType<JsonArray>())
      {
         Document target = one[0] is "set_map_rule" ? world.map(map) : world.file;
         outcome.AddRange(EditRunner.run(target, new JsonArray([one]), (name, given) =>
         {
            change(world, target.data, name, given);
            return null;
         }));
         // A copy: later edits change the rules it shows.
         outcome.Add(JsonValues.copy(shown(world, map, request.array("names")!.OfType<string>())));
      }

      outcome.Add(world.validate());
      world.save_all();
      return outcome;
   }

   private static void change(World world, JsonObject data, string name, EditArguments given)
   {
      switch (name)
      {
         case "add":
            WorldRegions.add_level(data, given.text(0), given.text(1), given.name(2));
            break;
         case "rename":
            WorldRegions.rename_level(data, given.text(0), given.text(1), given.text(2));
            break;
         case "remove":
            WorldRegions.remove_level(data, given.text(0), given.text(1));
            break;
         case "move":
            WorldRegions.move_map(data, given.text(0), given.text(1), given.index(2));
            break;
         case "set_rule":
            RegionRules.set_rule(data, given.text(0), given.text(1), given.text(2), given[3]);
            break;
         case "set_label":
            RegionRules.set_label(data, given.text(0), given.text(1), given.name(2));
            break;
         case "duplicates":
            RegionRules.set_duplicates_allowed(data, given[0] is true);
            break;
         case "set_map_rule":
            RegionRules.set_map_rule(data, given.text(0), given[1]);
            break;
         case "from_groups":
            RegionsFromGroups.build(data);
            break;
         case "new_map":
            world.add_map(given.text(0), [], [], given.name(1));
            break;
         case "rename_name":
            MapField.rename_name(world, given.text(0), given.text(1), given.text(2));
            break;
         case "remove_name":
            MapField.remove_name(world, given.text(0), given.text(1));
            break;
         case "rename_location":
            Locations.rename(world, given.text(0), given.text(1));
            break;
         default:
            Locations.remove(world, given.text(0));
            break;
      }
   }

   private static JsonArray shown(World world, string map, IEnumerable<string> names)
   {
      JsonObject data = world.file.data;
      return WorldDump.row(
         WorldRegions.has_tree(data) ? WorldDump.list(WorldRegions.map_list(data, world.map_names), node) : null,
         WorldDump.list(world.map_names, name => WorldRegions.place_of(data, name) is var place
                                                    ? WorldDump.row(place.world, place.region, place.subregion)
                                                    : null),
         WorldDump.list(WorldRegions.kinds.SelectMany(kind => WorldRegions.levels(data, kind).Select(
            found => (kind, found.level))), found => WorldDump.row(
               found.kind, RegionRules.label_of(found.level),
               WorldDump.list(RegionRules.level_rows(data, found.kind, found.level.text("name")!),
                              row => level_row(data, row)))),
         map_rows(world, map),
         RegionRules.duplicates_allowed(data),
         WorldDump.list(names, name => new JsonArray(RegionRules.users(data, name_rules, name))));
   }

   private static JsonArray node(MapNode node)
   {
      return node.is_map ? WorldDump.row("map", node.name)
                         : WorldDump.row(node.level, node.name, WorldDump.list(node.children, RegionProbes.node));
   }

   private static JsonArray level_row(JsonObject world, RegionRow row)
   {
      // The Python editor can't show the fade rules of a level.
      return WorldDump.row(row.group, row.key, row.value, row.source,
                           row.key == "fade_rules" ? null : RegionRules.shown(world, row));
   }

   private static object? map_rows(World world, string map)
   {
      try
      {
         return WorldDump.list(RegionRules.map_rows(world, map), row => WorldDump.row(
            row.group, row.key, row.source, RegionRules.shown(world.file.data, row)));
      }
      catch (ManifestError e)
      {
         return e.Message;
      }
   }
}
