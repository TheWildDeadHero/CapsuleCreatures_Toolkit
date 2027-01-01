using Jade.Core.Compilers.Overworld;
using Jade.Core.Compilers;
using Jade.Core.Json;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

public sealed class WorldTreeTests : IDisposable
{
   private const string TREE_WORLD = """
      {"schema": "capsule.world/1", "id": "test", "start": {"map": "cave", "x": 0, "y": 0},
       "maps": {"field": "field.json", "cave": "maps/cave.json"},
       "map_tags": ["dark", "wet", "quiet"], "map_kinds": ["town", "cave"], "locations": {"harbor": {"name": "Harbor"}},
       "advanced": {"duplicate_display_names": true},
       "worlds": [{"name": "land", "label": "Land",
         "rules": {"field": {"tags": ["quiet"], "can_run": false}, "presentation": {"kind": "town"}},
         "regions": [{"name": "north", "rules": {"field": {"darkness": 1, "tags": ["wet"]}},
           "subregions": [
             {"name": "fields", "label": "Coast", "maps": ["field"]},
             {"name": "caves", "label": "Coast", "maps": ["cave"],
              "rules": {"field": {"darkness": 2, "flight_menu": "region"}, "encounters": {"encounters": "wild.json"},
                        "battle": {"rule_modules": ["night"]},
                        "presentation": {"location": "harbor", "transition": "white",
                                         "fade_rules": [{"from": "town", "out": "white"}]}}}]}]}]}
      """;

   private const string FIELD = """{"schema": "capsule.map/2", "id": "field"}""";

   private const string CAVE = """
      {"schema": "capsule.map/2", "id": "cave",
       "events": {"warps": [{"at": [0, 0], "to": "field", "warp": 0},
                            {"at": [1, 0], "to": "field", "warp": 0, "transition": "mosaic"}]}}
      """;

   private readonly TestWorld files = new();

   public WorldTreeTests()
   {
      Directory.CreateDirectory(files.path("maps"));
      File.WriteAllText(files.path("world.json"), TREE_WORLD);
      File.WriteAllText(files.path("field.json"), FIELD);
      File.WriteAllText(files.path("maps/cave.json"), CAVE);
   }

   public void Dispose() => files.Dispose();

   private static object? json(string text) => JsonText.parse(text);

   /// <summary>The world with one key of a map changed.</summary>
   private World with_map_key(string map, string key, string value)
   {
      World world = files.open();
      world.map(map).edit("Change", () => world.map(map).data[key] = json(value));
      return world;
   }

   /// <summary>The world with one piece of its file's text replaced.</summary>
   private World with_text(string old, string changed)
   {
      Assert.Contains(old, TREE_WORLD);
      File.WriteAllText(files.path("world.json"), TREE_WORLD.Replace(old, changed));
      return files.open();
   }

   [Fact]
   public void a_map_takes_the_values_of_its_nearest_level()
   {
      JsonObject cave = files.open().resolved_map("cave");
      Assert.Equal(2L, cave["darkness"]);
      Assert.Equal(false, cave["can_run"]);
      Assert.Equal("town", cave["kind"]);
      Assert.Equal("harbor", cave["location"]);
      Assert.Equal("../wild.json", cave["encounters"]);
      Assert.Equal(["quiet", "wet"], cave.array("tags")!);
   }

   [Fact]
   public void the_compiled_map_has_the_values_and_the_manifest_does_not()
   {
      World world = files.open();
      CompiledMap cave = world.compiled_map("cave").value!;
      const int WET_AND_QUIET = 0b110;
      Assert.Equal((2, WET_AND_QUIET), (cave.darkness, cave.tags));
      Assert.Equal(1, world.compiled_map("field").value!.darkness);
      Assert.False(world.dirty);
      Assert.True(JsonValues.same(json(CAVE), world.map("cave").data));
   }

   [Fact]
   public void a_maps_own_value_wins_and_its_tags_join_or_start_over()
   {
      Assert.Equal(0, with_map_key("cave", "darkness", "0").compiled_map("cave").value!.darkness);
      Assert.Equal(["quiet", "wet", "dark"],
                   with_map_key("cave", "tags", """["dark", "wet"]""").resolved_map("cave").array("tags")!);
      Assert.Equal(["dark"],
                   with_map_key("cave", "tags", """{"replace": ["dark"]}""").resolved_map("cave").array("tags")!);
   }

   [Fact]
   public void a_tag_a_map_repeats_counts_once()
   {
      World world = with_map_key("cave", "tags", """["dark", "dark"]""");
      Assert.Null(world.compiled_map("cave").error);
      Assert.Equal(["quiet", "wet", "dark"], world.resolved_map("cave").array("tags")!);
   }

   [Fact]
   public void warps_that_name_no_transition_take_the_maps()
   {
      static List<object?> transitions(World world)
      {
         return world.resolved_map("cave").child("events")!.array("warps")!.objects()
                     .Select(warp => warp.get("transition")).ToList();
      }

      Assert.Equal(["white", "mosaic"], transitions(files.open()));
      Assert.Equal(["box", "mosaic"], transitions(with_map_key("cave", "transition", "\"box\"")));
   }

   [Theory]
   [InlineData("flight_menu", "\"all\"")]
   [InlineData("transition", "\"wipe_v\"")]
   [InlineData("rule_modules", """["fishing"]""")]
   [InlineData("rule_modules", """{"replace": []}""")]
   [InlineData("fade_rules", """[{"to": "town", "out": "white", "in": "white"}]""")]
   public void a_map_may_give_tree_keys_only_in_a_world_with_a_tree(string key, string value)
   {
      World world = with_map_key("field", key, value);
      Assert.Null(world.compiled_map("field").error);
      Assert.False(world.resolved_map("field").ContainsKey(key));
      world.file.edit("Drop the tree", () => world.file.data.Remove(WorldTree.KEY));
      Assert.Equal($"map 'field': {key} needs the world's worlds tree", world.compiled_map("field").error);
   }

   [Theory]
   [InlineData("flight_menu", "\"sea\"", "one of all, world, region, subregion")]
   [InlineData("transition", "3", "one of none, fade, white, mosaic, wipe_h, wipe_v, box")]
   [InlineData("rule_modules", """["a", "a"]""", "a list of rule module names, each once, or {\"replace\": [...]}")]
   [InlineData("rule_modules", """["two words"]""",
               "'two words' is not a name (letters, digits and underscores, a letter first)")]
   [InlineData("fade_rules", """[{"to": "sea"}]""", "rule 0: to 'sea' is not one of the world's map_kinds")]
   [InlineData("fade_rules", """[{"in": "red"}]""", "rule 0: in must be one of black, white")]
   [InlineData("fade_rules", """[{"on": "town"}]""", "rule 0: an object with from, in, out, to")]
   public void a_bad_tree_key_is_refused_for_its_map_alone(string key, string value, string reason)
   {
      World world = with_map_key("field", key, value);
      Assert.Equal($"map 'field' {key}: {reason}", world.compiled_map("field").error);
      Assert.Null(world.compiled_map("cave").error);
   }

   [Theory]
   [InlineData("\"darkness\": 2", "\"darkness\": 5",
               "subregion 'caves' rules field darkness: a level from 0 to the world's darkest, 4")]
   [InlineData("\"darkness\": 2", "\"kind\": \"cave\"",
               "subregion 'caves' rules field: unknown rule 'kind' (the field rules: can_run, darkness, tags, " +
               "escape_point, flight_menu)")]
   [InlineData("[\"wet\"]}", "[\"dry\"]}",
               "region 'north' rules field tags: 'dry' is not one of the world's map_tags (dark, wet, quiet)")]
   [InlineData("\"name\": \"fields\"", "\"name\": \"caves\"",
               "region 'north' subregion 1: another subregion is named 'caves' (region 'north' subregion 0)")]
   [InlineData("\"maps\": [\"field\"]", "\"maps\": []",
               "world worlds: map(s) 'field' are in no subregion (with a tree, every map is in exactly one)")]
   [InlineData("\"maps\": [\"field\"]", "\"maps\": [\"field\", \"cave\"]",
               "subregion 'caves': map 'cave' is already in subregion 'fields' (a map is in exactly one subregion)")]
   [InlineData("\"duplicate_display_names\": true", "\"duplicate_display_names\": false",
               "world worlds: subregion 'caves' shows the same name 'Coast' as subregion 'fields' (shown names " +
               "repeat only with the world's \"advanced\": {\"duplicate_display_names\": true})")]
   [InlineData("\"duplicate_display_names\": true", "\"other\": true",
               "world advanced: unknown setting(s) other (the settings: duplicate_display_names)")]
   public void a_bad_tree_is_refused_for_every_map(string old, string changed, string reason)
   {
      World world = with_text(old, changed);
      Assert.All(world.map_names, map => Assert.Equal(reason, world.compiled_map(map).error));
   }

   [Fact]
   public void a_new_map_joins_the_start_maps_subregion_and_the_rest_of_the_tree_stays()
   {
      World world = files.open();
      world.add_map("den", [], []);
      world.save_all();
      World again = files.open();
      Assert.Null(again.compiled_map("den").error);
      Assert.Equal(2, again.compiled_map("den").value!.darkness);

      string grown = TREE_WORLD.Replace("\"maps\": [\"cave\"]", "\"maps\": [\"cave\", \"den\"]");
      JsonObject expected = (JsonObject)json(grown)!;
      Assert.True(JsonValues.same(expected[WorldTree.KEY], again.file.data[WorldTree.KEY]));
      Assert.True(JsonValues.same(expected["advanced"], again.file.data["advanced"]));
   }
}
