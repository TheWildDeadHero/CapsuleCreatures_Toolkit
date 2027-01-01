using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>The list of maps in a world with a worlds tree.</summary>
public sealed class MapListTests
{
   private static readonly string[] MAPS = ["a", "b", "c", "d"];

   private static JsonObject new_world()
   {
      return (JsonObject)JsonText.parse("""
         {
            "maps": {"a": "a.json", "b": "b.json", "c": "c.json", "d": "d.json"},
            "map_groups": [{"name": "One", "maps": ["a"]}],
            "worlds": [{"name": "main", "regions": [{"name": "north", "subregions": [
               {"name": "coast", "maps": ["b", "a"]}, {"name": "hills"}]}]}]
         }
         """)!;
   }

   private static string shown(IEnumerable<MapNode> nodes)
   {
      return string.Join(' ', nodes.Select(n => n.is_map ? n.title : $"{n.title}[{shown(n.children)}]"));
   }

   [Fact]
   public void maps_are_listed_by_the_worlds_tree()
   {
      Assert.Equal("main (world)[north (region)[coast (subregion)[b a] hills (subregion)[]]] c d",
                   shown(WorldRegions.map_list(new_world(), MAPS)));
   }

   [Fact]
   public void without_a_tree_maps_are_listed_by_their_groups()
   {
      JsonObject world = new_world();
      world.Remove("worlds");
      Assert.Equal("One[a] b c d", shown(WorldRegions.map_list(world, MAPS)));
   }

   [Fact]
   public void a_moved_map_is_in_one_subregion_only()
   {
      JsonObject world = new_world();
      WorldRegions.move_map(world, "a", "hills");
      WorldRegions.move_map(world, "c", "hills");
      Assert.Equal("main (world)[north (region)[coast (subregion)[b] hills (subregion)[a c]]] d",
                   shown(WorldRegions.map_list(world, MAPS)));
      Assert.Equal("hills", WorldRegions.subregion_of(world, "a"));
   }

   [Fact]
   public void a_map_only_moves_to_a_subregion_there_is()
   {
      JsonObject world = new_world();
      Assert.Throws<DocumentError>(() => WorldRegions.move_map(world, "a", "north"));
      Assert.Throws<DocumentError>(() => WorldRegions.move_map(world, "missing", "coast"));
      Assert.Equal("coast", WorldRegions.subregion_of(world, "a"));
   }

   [Theory]
   [InlineData("c", "hills", DropPlace.Into, "coast[b a] hills[c]")]
   [InlineData("a", "hills", DropPlace.Before, "coast[b] hills[a]")]
   [InlineData("c", "a", DropPlace.Before, "coast[b c a] hills[]")]
   [InlineData("c", "a", DropPlace.After, "coast[b a c] hills[]")]
   [InlineData("b", "a", DropPlace.After, "coast[a b] hills[]")]
   [InlineData("a", "a", DropPlace.After, "coast[b a] hills[]")]
   [InlineData("a", "north", DropPlace.Into, "coast[b a] hills[]")]
   [InlineData("a", "d", DropPlace.Before, "coast[b a] hills[]")]
   [InlineData("a", null, DropPlace.Into, "coast[b a] hills[]")]
   [InlineData("coast", "hills", DropPlace.Into, "coast[b a] hills[]")]
   public void a_map_dropped_in_the_tree_goes_into_the_subregion_there(string moved, string? target, DropPlace place,
                                                                       string expected)
   {
      JsonObject world = new_world();
      List<MapNode> nodes = all(WorldRegions.map_list(world, MAPS)).ToList();
      WorldRegions.drop(world, nodes.Single(n => n.name == moved), nodes.Find(n => n.name == target), place);
      IEnumerable<string> subregions = all(WorldRegions.map_list(world, MAPS))
         .Where(n => n.level == WorldRegions.SUBREGION).Select(n => $"{n.name}[{shown(n.children)}]");
      Assert.Equal(expected, string.Join(' ', subregions));
   }

   [Fact]
   public void without_a_tree_a_drop_changes_the_groups()
   {
      JsonObject world = new_world();
      world.Remove("worlds");
      List<MapNode> nodes = WorldRegions.map_list(world, MAPS);
      WorldRegions.drop(world, nodes.Single(n => n.name == "b"), nodes[0], DropPlace.Into);
      Assert.Equal("One[a b] c d", shown(WorldRegions.map_list(world, MAPS)));
   }

   private static IEnumerable<MapNode> all(IEnumerable<MapNode> nodes)
   {
      return nodes.SelectMany(node => all(node.children).Prepend(node));
   }
}
