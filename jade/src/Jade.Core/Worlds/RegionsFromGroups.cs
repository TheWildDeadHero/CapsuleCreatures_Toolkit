using System.Text;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>Makes a worlds tree from a world's map groups.</summary>
public static class RegionsFromGroups
{
   /// <summary>What the region and the subregion of the maps in no group are called.</summary>
   private const string UNGROUPED = "other";

   /// <summary>The first number added to a name in use ("park_2").</summary>
   private const int FIRST_SUFFIX = 2;

   /// <summary>
   /// Builds the tree: one world, and a region for each group at the top. A region has a subregion of the group's
   /// name for the group's own maps, and one for each group inside it with everything below. Maps in no group go to
   /// "other". The map groups stay. Belongs inside the edit() of the world's document.
   /// </summary>
   /// <param name="world">The world.</param>
   public static void build(JsonObject world)
   {
      if (WorldRegions.has_tree(world))
      {
         throw new DocumentError("the world has a worlds tree already");
      }

      List<string> waiting = world.child("maps")?.Keys.ToList() ?? [];

      if (waiting.Count == 0)
      {
         throw new DocumentError("the world has no maps to place");
      }

      string id = world.text("id") is { Length: > 0 } given ? given : WorldRegions.WORLD;
      HashSet<string> regions = [];
      HashSet<string> subregions = [];
      JsonArray made = [];

      foreach (JsonObject group in world.array(MapGroups.KEY)?.objects() ?? [])
      {
         JsonObject region = level(name_of(group), regions, "subregions");
         JsonArray inside = region.array("subregions")!;

         if (taken_from(waiting, group) is { Count: > 0 } own)
         {
            inside.Add(level(name_of(group), subregions, "maps", own));
         }

         foreach (JsonObject inner in group.array("groups")?.objects() ?? [])
         {
            inside.Add(level(name_of(inner), subregions, "maps", all_taken_from(waiting, inner)));
         }

         if (inside.Count > 0)
         {
            made.Add(region);
         }
      }

      if (waiting.Count > 0 || made.Count == 0)
      {
         made.Add(level(UNGROUPED, regions, "subregions",
                        [level(UNGROUPED, subregions, "maps", new JsonArray(waiting))]));
      }

      world[WorldTree.KEY] = new JsonArray([level(id, [], "regions", made)]);
   }

   private static string name_of(JsonObject group) => group.text("name") ?? "None";

   private static JsonObject level(string name, HashSet<string> taken, string key, JsonArray? inside = null)
   {
      return new JsonObject { ["name"] = unique(name, taken), [key] = inside ?? [] };
   }

   /// <summary>A group's own maps, taken off those waiting for a place.</summary>
   private static JsonArray taken_from(List<string> waiting, JsonObject group)
   {
      JsonArray maps = new(group.array("maps")?.OfType<string>().Where(waiting.Contains).Distinct() ?? []);
      waiting.RemoveAll(maps.Contains);
      return maps;
   }

   /// <summary>The maps of a group and of the groups inside it.</summary>
   private static JsonArray all_taken_from(List<string> waiting, JsonObject group)
   {
      JsonArray maps = taken_from(waiting, group);

      foreach (JsonObject inner in group.array("groups")?.objects() ?? [])
      {
         maps.AddRange(all_taken_from(waiting, inner));
      }

      return maps;
   }

   /// <summary>A level's name made from any text, with a number when it is taken.</summary>
   private static string unique(string text, HashSet<string> taken)
   {
      StringBuilder letters = new();

      foreach (Rune rune in text.Trim().EnumerateRunes())
      {
         letters.Append(rune.IsAscii && (Rune.IsLetterOrDigit(rune) || rune.Value == '_') ? (char)rune.Value : '_');
      }

      string name = letters.Length > 0 ? letters.ToString() : "level";
      string start = char.IsAsciiLetter(name[0]) ? name : $"level_{name}";
      string found = start;

      for (int number = FIRST_SUFFIX; !taken.Add(found); number++)
      {
         found = $"{start}_{number}";
      }

      return found;
   }
}
