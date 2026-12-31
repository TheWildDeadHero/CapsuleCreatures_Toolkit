using Jade.Core.Compilers;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>
/// Edits of the world's worlds tree (worlds, regions, subregions). In a world with a tree every map is in exactly one
/// subregion. Functions that change the world belong inside its document's edit().
/// </summary>
public static class WorldRegions
{
   /// <summary>
   /// Puts a new map into the subregion of the world's start map, or into the first one when the start map is in none.
   /// A world without a tree stays as it is.
   /// </summary>
   public static void place_new_map(JsonObject world, string map_name)
   {
      List<JsonObject> subregions = (world.array(WorldTree.TREE_KEY)?.objects() ?? [])
         .SelectMany(top => top.array("regions")?.objects() ?? [])
         .SelectMany(region => region.array("subregions")?.objects() ?? []).ToList();
      string? start = world.child("start")?.text("map");
      JsonObject? target = subregions.Find(s => s.array("maps")?.Contains(start) == true) ??
                           subregions.FirstOrDefault();

      // The tree may still list a map of this name that the world lost.
      foreach (JsonObject subregion in subregions)
      {
         subregion.array("maps")?.Remove(map_name);
      }

      target?.array_or_new("maps").Add(map_name);
   }
}
