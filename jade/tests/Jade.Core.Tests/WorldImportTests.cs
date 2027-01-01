using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>The World menu and the groups of maps.</summary>
public sealed class WorldImportTests : IDisposable
{
   private readonly TestWorld files = new();
   private readonly TestWorld other = new();
   private readonly SilentHost host = new();
   private readonly WorldPage page;

   public WorldImportTests()
   {
      page = new WorldPage { host = host };
      page.open(files.path("world.json"));
      page.view();
   }

   public void Dispose()
   {
      files.Dispose();
      other.Dispose();
   }

   private World world => page.session!.world;

   private void choose(string entry) => page.menus[0].entries.Single(e => e.label == entry).click?.Invoke();

   [Fact]
   public void a_map_comes_from_another_world_in_one_step()
   {
      host.answer(other.path("world.json"));
      host.answer((Action<Panel>)(form =>
      {
         form.view().find<EntryList>("Maps").tick!("field", true);
         host.asked.Add(form.view().find<Label>("preview").text);
      }));
      choose("Import from another world...");
      Assert.StartsWith("tileset ground: already here, reused", host.asked[2]);
      Assert.Equal(2, world.map_names.Count);
      Assert.Equal("field_2", page.session!.map_name);
      page.undo();
      Assert.Equal(["field"], world.map_names);
   }

   [Fact]
   public void a_new_world_opens()
   {
      string folder = Path.Combine(Path.GetDirectoryName(files.path("x"))!, "fresh");
      Directory.CreateDirectory(folder);
      host.answer(folder);
      choose("New world...");
      Assert.Equal(Path.Combine(folder, "world.json"), world.file.path);
      Assert.Empty(world.map_names);
   }

   [Fact]
   public void maps_and_groups_are_dropped_around_each_other()
   {
      JsonObject data = world.file.data;
      MapGroups.add(data, [], "first");
      MapGroups.add(data, [], "second");
      List<MapNode> tree() => MapGroups.tree(data, world.map_names);
      MapNode node(string name) => tree().Single(n => n.name == name);
      MapGroups.drop(data, node("field"), node("first"), DropPlace.Into);
      Assert.Equal(["first"], MapGroups.group_of(data, "field"));
      MapGroups.drop(data, node("first"), node("second"), DropPlace.After);
      Assert.Equal(["second", "first"], tree().Select(n => n.name));
      MapGroups.drop(data, node("second"), node("first"), DropPlace.Into);
      Assert.True(MapGroups.exists(data, ["first", "second"]));
   }
}
