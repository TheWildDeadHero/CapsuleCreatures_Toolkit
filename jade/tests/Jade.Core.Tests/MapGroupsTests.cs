using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>Moving maps and groups in the list of maps.</summary>
public sealed class MapGroupsTests
{
   private static readonly string[] MAPS = ["a", "b", "c", "d"];

   private static JsonObject new_world()
   {
      JsonObject world = new() { ["maps"] = new JsonObject() };

      foreach (string map in MAPS)
      {
         world.child("maps")![map] = map + ".json";
      }

      foreach (string group in new[] { "One", "Two", "Three" })
      {
         MapGroups.add(world, [], group);
      }

      MapGroups.add(world, ["One"], "Inner");

      foreach (string map in new[] { "a", "b", "c" })
      {
         MapGroups.move_map(world, map, ["One"]);
      }

      return world;
   }

   private static MapNode node_of(JsonObject world, params string[] path)
   {
      IReadOnlyList<MapNode> level = MapGroups.tree(world, MAPS);
      MapNode found = level[0];

      foreach (string name in path)
      {
         found = level.First(node => node.name == name);
         level = found.children;
      }

      return found;
   }

   private static string names(JsonObject world, params string[] path)
   {
      IReadOnlyList<MapNode> nodes = path.Length == 0 ? MapGroups.tree(world, MAPS) : node_of(world, path).children;
      return string.Join(' ', nodes.Select(node => node.name));
   }

   [Theory]
   [InlineData("a", "c", true, "Inner b c a")]
   [InlineData("a", "b", false, "Inner a b c")]
   [InlineData("c", "a", false, "Inner c a b")]
   [InlineData("d", "b", true, "Inner a b d c")]
   public void a_map_goes_next_to_another(string moved, string neighbor, bool is_after, string expected)
   {
      JsonObject world = new_world();
      MapNode map = moved == "d" ? node_of(world, moved) : node_of(world, "One", moved);
      MapGroups.drop(world, map, node_of(world, "One", neighbor), is_after ? DropPlace.After : DropPlace.Before);
      Assert.Equal(expected, names(world, "One"));
   }

   [Theory]
   [InlineData("One", "Three", true, "Two Three One d")]
   [InlineData("One", "Three", false, "Two One Three d")]
   [InlineData("Three", "One", false, "Three One Two d")]
   [InlineData("Three", "One", true, "One Three Two d")]
   public void a_group_goes_next_to_another(string moved, string neighbor, bool is_after, string expected)
   {
      JsonObject world = new_world();
      MapGroups.drop(world, node_of(world, moved), node_of(world, neighbor),
                     is_after ? DropPlace.After : DropPlace.Before);
      Assert.Equal(expected, names(world));
   }

   [Fact]
   public void a_group_takes_all_that_is_in_it_along()
   {
      JsonObject world = new_world();
      MapGroups.drop(world, node_of(world, "One"), node_of(world, "Two"), DropPlace.Into);
      Assert.Equal("Two Three d", names(world));
      Assert.Equal("Inner a b c", names(world, "Two", "One"));
   }

   [Fact]
   public void a_map_leaves_its_group_at_the_top_level()
   {
      JsonObject world = new_world();
      MapGroups.drop(world, node_of(world, "One", "b"), node_of(world, "d"), DropPlace.After);
      Assert.Equal("Inner a c", names(world, "One"));
      Assert.Equal("One Two Three b d", names(world));
   }

   [Fact]
   public void a_group_cannot_go_inside_itself()
   {
      JsonObject world = new_world();
      Assert.Throws<DocumentError>(() => MapGroups.move_group(world, ["One"], ["One", "Inner"]));
      Assert.Throws<DocumentError>(() => MapGroups.move_group(world, ["One"], ["One"]));
   }

   [Fact]
   public void a_group_cannot_go_where_its_name_is_taken()
   {
      JsonObject world = new_world();
      MapGroups.add(world, ["Two"], "Inner");
      Assert.Throws<DocumentError>(() => MapGroups.move_group(world, ["One", "Inner"], ["Two"]));
      Assert.Equal("Inner a b c", names(world, "One"));
   }
}
