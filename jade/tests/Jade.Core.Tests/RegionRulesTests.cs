using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>The levels of the worlds tree and the rules they give, without the tab.</summary>
public sealed class RegionRulesTests
{
   private static JsonObject new_world()
   {
      return (JsonObject)JsonText.parse("""
         {
            "maps": {"a": "a.json", "b": "b.json", "c": "c.json"}, "map_kinds": ["town", "cave"],
            "map_groups": [{"name": "Low lands", "maps": ["b"], "groups": [{"name": "Inner", "maps": ["c"]}]}],
            "worlds": [{"name": "land", "rules": {"field": {"tags": ["dark"]}}, "regions": [
               {"name": "north", "rules": {"field": {"tags": {"replace": ["dark", "wet"]}}}, "subregions": [
                  {"name": "coast", "maps": ["a", "b", "c"],
                   "rules": {"presentation": {"fade_rules": [{"from": "town", "out": "white"}]}}}]}]}]
         }
         """)!;
   }

   [Fact]
   public void users_of_a_name_are_told_and_follow_its_rename()
   {
      JsonObject world = new_world();
      Assert.Equal(2, RegionRules.users(world, ["tags"], "dark").Count);
      RegionRules.rename(world, ["tags"], "dark", "dim");
      Assert.Empty(RegionRules.users(world, ["tags"], "dark"));
      Assert.Equal("""{"replace": ["dim", "wet"]}""", JsonText.format_flat(
         RegionRules.rule_of(WorldRegions.find(world, WorldRegions.REGION, "north")!, "tags")));
   }

   [Fact]
   public void a_cleared_rule_leaves_no_empty_groups()
   {
      JsonObject world = new_world();
      RegionRules.set_rule(world, WorldRegions.WORLD, "land", "tags", null);
      Assert.False(WorldRegions.find(world, WorldRegions.WORLD, "land")!.ContainsKey("rules"));
      Assert.Throws<DocumentError>(() => RegionRules.set_rule(world, WorldRegions.WORLD, "land", "weather", 1L));
      Assert.Throws<DocumentError>(() => RegionRules.set_rule(world, WorldRegions.REGION, "land", "tags", null));
   }

   [Theory]
   [InlineData("2", 2L)]
   [InlineData("true", true)]
   [InlineData("\"cave\"", "cave")]
   [InlineData(" cave ", "cave")]
   public void a_bare_word_is_a_name(string text, object expected)
   {
      Assert.Equal(expected, RegionRules.value_of(text));
   }

   [Theory]
   [InlineData(WorldRegions.REGION, "north")]
   [InlineData(WorldRegions.SUBREGION, "coast")]
   public void a_level_that_holds_maps_stays(string kind, string name)
   {
      JsonObject world = new_world();
      Assert.Throws<DocumentError>(() => WorldRegions.remove_level(world, kind, name));
      Assert.NotNull(WorldRegions.find(world, kind, name));
   }

   [Theory]
   [InlineData("north")]
   [InlineData("two words")]
   [InlineData("")]
   public void a_level_needs_a_name_of_its_own(string name)
   {
      Assert.Throws<DocumentError>(() => WorldRegions.add_level(new_world(), WorldRegions.REGION, name, "land"));
   }

   [Fact]
   public void every_map_is_in_the_tree_made_of_the_groups()
   {
      JsonObject world = new_world();
      Assert.Throws<DocumentError>(() => RegionsFromGroups.build(world));
      world.Remove("worlds");
      RegionsFromGroups.build(world);
      Assert.All(["a", "b", "c"], map => Assert.NotNull(WorldRegions.subregion_of(world, map)));
      Assert.Equal(WorldRegions.place_of(world, "b").region, WorldRegions.place_of(world, "c").region);
      Assert.NotEqual(WorldRegions.place_of(world, "a").region, WorldRegions.place_of(world, "b").region);
   }
}
