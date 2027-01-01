using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>The Regions tab, in a world of two regions with a map each.</summary>
public sealed class RegionsPanelTests : IDisposable
{
   private const string WORLD = """
      {"schema": "capsule.world/1", "id": "test", "start": {"map": "field", "x": 0, "y": 0},
       "maps": {"field": "field.json", "cave": "cave.json"}, "map_tags": ["dark", "wet"],
       "map_kinds": ["town", "cave"], "map_groups": [{"name": "Low lands", "maps": ["cave"]}],
       "worlds": [{"name": "land", "regions": [
          {"name": "surface", "subregions": [{"name": "park", "maps": ["field"]}]},
          {"name": "underground", "rules": {"field": {"darkness": 3}, "presentation": {"transition": "white"}},
           "subregions": [{"name": "echo_cave", "maps": ["cave"]}]}]}]}
      """;

   private readonly TestWorld files = new();
   private readonly SilentHost host = new();
   private readonly WorldPage page;
   private readonly List<string> said = [];

   public RegionsPanelTests()
   {
      File.WriteAllText(files.path("world.json"), WORLD);
      File.WriteAllText(files.path("field.json"), """{"schema": "capsule.map/2", "id": "field"}""");
      File.WriteAllText(files.path("cave.json"), """{"schema": "capsule.map/2", "id": "cave", "kind": "cave"}""");
      page = new WorldPage { host = host };
      page.status += said.Add;
      page.open(files.path("world.json"));
      page.view();
      page.show_panel("regions");
   }

   public void Dispose() => files.Dispose();

   private Node view => page.panel.view();

   private JsonObject world => page.session!.world.file.data;

   private void choose(string id) => view.find<EntryList>("tree").select(id);

   private void choose_rule(string rule, string table = "rules")
   {
      Table shown = view.find<Table>(table);
      int column = table == "rules" ? 1 : 0;
      shown.select!(shown.rows.ToList().FindIndex(row => row[column].text == rule), 0);
   }

   /// <summary>What a table says of a rule: its value and where it comes from.</summary>
   private (string value, string source)? row_of(string rule, string table = "rules")
   {
      int column = table == "rules" ? 1 : 0;
      return view.find<Table>(table).rows.Where(row => row[column].text == rule)
                 .Select(row => ((string, string)?)(row[column + 1].text, row[column + 2].text)).FirstOrDefault();
   }

   private void set(string value)
   {
      view.find<TextField>("Value here").commit(value);
      view.press("set rule");
   }

   private void name_level(string label)
   {
      view.find<TextField>("Shown name").commit(label);
      view.press("Set name");
   }

   private string? label_of(string kind, string name) => RegionRules.label_of(WorldRegions.find(world, kind, name)!);

   [Fact]
   public void the_tree_has_every_level_with_its_maps()
   {
      static string shown(ListEntry entry)
      {
         return entry.text + (entry.entries.Count > 0 ? $"[{string.Join(' ', entry.entries.Select(shown))}]" : "");
      }

      Assert.Equal("world land[region surface[subregion park[field]] region underground[subregion echo_cave[cave]]]",
                   shown(Assert.Single(view.find<EntryList>("tree").entries)));
   }

   [Fact]
   public void rules_show_where_they_come_from_and_change()
   {
      choose("subregion/echo_cave");
      Assert.Equal(("3", "region 'underground'"), row_of("darkness"));
      choose_rule("darkness");
      set("1");
      Assert.Equal(("1", "here"), row_of("darkness"));
      choose("map/cave");
      Assert.Equal(("1", "subregion 'echo_cave'"), row_of("darkness"));
      Assert.Equal("map", row_of("kind")!.Value.source);
      Assert.False(view.find<TextField>("Value here").enabled);
      choose("subregion/echo_cave");
      choose_rule("darkness");
      view.press("clear rule");
      Assert.Equal(("3", "region 'underground'"), row_of("darkness"));
      page.undo();
      page.undo();
      Assert.Null(WorldRegions.find(world, WorldRegions.SUBREGION, "echo_cave")!.get("rules"));
   }

   [Fact]
   public void what_the_engine_says_of_a_rule_shows()
   {
      choose("subregion/echo_cave");
      choose_rule("darkness");
      set("99");
      Assert.Contains("darkness: a level from 0 to", view.find<Label>("problem").text);
      page.undo();
      Assert.False(view.shows<Label>("problem"));
   }

   [Fact]
   public void levels_are_added_renamed_and_removed_and_maps_move()
   {
      choose("region/underground");
      host.answer("grotto");
      view.press("Add subregion");
      Assert.Equal("subregion/grotto", view.find<EntryList>("tree").selected);
      choose("map/cave");
      Choice targets = view.find<Choice>("Move map to");
      targets.select(targets.options.ToList().IndexOf("grotto"));
      view.press("Move");
      Assert.Equal("grotto", WorldRegions.subregion_of(world, "cave"));

      choose("region/underground");
      view.press("Remove");
      Assert.Contains("still holds cave", said[^1]);
      choose("subregion/echo_cave");
      view.press("Remove");
      choose("subregion/grotto");
      host.answer("deep");
      view.press("Rename...");
      Assert.Equal(("land", "underground", "deep"), WorldRegions.place_of(world, "cave"));
      Assert.Null(WorldRegions.find(world, WorldRegions.SUBREGION, "echo_cave"));
   }

   [Fact]
   public void a_shown_name_repeats_only_when_the_world_allows_it()
   {
      Assert.False(view.find<Group>("Advanced configuration").starts_open);
      choose("region/surface");
      name_level("Up Top");
      choose("region/underground");
      name_level("Up Top");
      Assert.Equal(("Up Top", null), (label_of("region", "surface"), label_of("region", "underground")));
      Assert.Contains("shows the same name 'Up Top'", view.find<Label>("problem").text);
      view.find<Check>("Shown names may repeat (two locations, or two levels of a kind)").set(true);
      name_level("Up Top");
      Assert.Equal("Up Top", label_of("region", "underground"));
   }

   [Fact]
   public void a_map_gives_itself_an_advanced_rule()
   {
      choose("map/cave");
      Assert.Null(row_of("transition"));
      Assert.Equal(("\"white\"", "region 'underground'"), row_of("transition", "map rules"));
      choose_rule("transition", "map rules");
      view.find<TextField>("Map's own value").commit("box");
      view.press("set map rule");
      Assert.Equal(("\"box\"", "map"), row_of("transition", "map rules"));
      Assert.Equal("box", page.session!.world.map("cave").data.text("transition"));
      view.find<TextField>("Map's own value").commit("galaxy");
      view.press("set map rule");
      Assert.Equal(("\"box\"", "map"), row_of("transition", "map rules"));
      Assert.True(view.shows<Label>("problem"));
      view.press("clear map rule");
      Assert.Null(page.session.world.map("cave").data.get("transition"));
      choose("subregion/echo_cave");
      Assert.NotNull(row_of("transition"));
      Assert.False(view.find<Table>("map rules").enabled);
   }

   [Fact]
   public void the_tree_is_built_from_the_map_groups()
   {
      page.session!.world.file.edit("No tree", () => world.Remove("worlds"));
      Assert.StartsWith("This world has no worlds tree", view.find<Label>("heading").text);
      Assert.Empty(view.find<EntryList>("tree").entries);
      view.press("From map groups");
      Assert.NotNull(WorldRegions.subregion_of(world, "cave"));
      Assert.NotNull(WorldRegions.subregion_of(world, "field"));
      Assert.Null(page.session.world.validate());
      page.undo();
      Assert.False(WorldRegions.has_tree(world));
   }
}
