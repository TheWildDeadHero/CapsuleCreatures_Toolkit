using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

public sealed class WorldRulesPanelTests : IDisposable
{
   private readonly TestWorld files = new();
   private readonly SilentHost host = new();
   private readonly WorldPage page;
   private readonly List<string> said = [];

   public WorldRulesPanelTests()
   {
      page = new WorldPage { host = host };
      page.status += said.Add;
      page.open(files.path("world.json"));
      page.view();
   }

   public void Dispose() => files.Dispose();

   private JsonObject world => page.session!.world.file.data;

   private PagePanel show(string id)
   {
      page.show_panel(id);
      return page.panel;
   }

   [Fact]
   public void every_tab_shows_and_its_pictures_draw()
   {
      foreach (PagePanel panel in page.panels)
      {
         page.show_panel(panel.id);

         foreach (Canvas canvas in panel.view().all().OfType<Canvas>())
         {
            Assert.Equal(canvas.w, canvas.paint().w);
         }
      }
   }

   [Fact]
   public void levels_take_words_and_lists_and_undo()
   {
      PagePanel panel = show("levels");
      panel.view().find<Table>("levels").commit!(3, 2, "1, 2");
      Assert.Equal("1, 2, 3", panel.view().find<Table>("levels").rows[3][3].text);
      panel.view().find<Table>("levels").commit!(3, 2, "nowhere");
      Assert.Equal("1, 2, 3", panel.view().find<Table>("levels").rows[3][3].text);
      page.undo();
      Assert.Null(world.get("elevations"));
   }

   [Fact]
   public void a_movement_mode_is_added_and_changed()
   {
      PagePanel panel = show("movement_modes");
      host.answer("raft");
      panel.view().press("Add...");
      panel.view().find<Choice>("Walk speed (pixels per frame)").select(2);
      Assert.Equal(4L, MovementModes.rows(world)[1].walk);
      panel.view().press("Up");
      Assert.Equal("raft", MovementModes.names(world)[1]);
   }

   [Fact]
   public void a_behavior_gets_a_wall_and_a_kind()
   {
      PagePanel panel = show("behaviors");
      panel.view().find<EntryList>("behaviors").select("water");
      panel.view().find<Check>("walls up").set(true);
      panel.view().find<Choice>("Does").select(3);
      BehaviorRow row = Behaviors.rows(world)[1];
      Assert.Equal(("push", "down"), (row.kind, row.direction));
      Assert.Equal(["up"], row.walls);
   }

   [Fact]
   public void a_door_is_bound_to_a_metatile()
   {
      PagePanel panel = show("doors_draw_order");
      panel.view().find<TextField>("Metatile").commit("red");
      panel.view().find<TextField>("Door").commit("door:house");
      panel.view().press("Add");
      Assert.Equal("door:house", WorldDoors.bindings(world)[0].text("door"));
      panel.view().press("Remove");
      Assert.Null(world.get("doors"));
   }

   [Fact]
   public void the_front_sprite_follows_the_rule()
   {
      PagePanel panel = show("doors_draw_order");
      Assert.StartsWith("A is in front", panel.view().find<Label>("verdict").text);
      panel.view().find<NumberField>("3").commit(0);
      panel.view().find<NumberField>("row").commit(2);
      Assert.StartsWith("B is in front", panel.view().find<Label>("verdict").text);
   }

   [Fact]
   public void an_interaction_is_added_moved_and_removed()
   {
      PagePanel panel = show("interactions");
      panel.view().find<TextField>("Script").commit("look");
      panel.view().press("Add");
      panel.view().find<TextField>("Script").commit("look_again");
      panel.view().press("Add");
      panel.view().press("Up");
      Assert.Equal(["look_again", "look"], Interactions.rules(world).Select(r => r.text("script")!));
      panel.view().press("Remove");
      Assert.Single(Interactions.rules(world));
   }

   [Fact]
   public void override_sets_are_painted_with_the_map_tool()
   {
      page.session!.select_stamp(new Stamp("ground/red"));
      page.session.apply([new Cell(0, 0), new Cell(1, 0)]);
      PagePanel panel = show("overrides");
      host.answer("bridge");
      panel.view().press("Add...");
      Assert.Equal(["bridge"], OverrideSets.names(page.session.map!));
      page.session.select_tool(page.session.additions.tools.Single(t => t.label == "Override sets"));
      page.session.apply([new Cell(1, 0)]);
      Assert.Equal(2, OverrideSets.cells(page.session.map!, "bridge").Count);
      Assert.Contains("override set bridge", page.session.describe(new Cell(1, 0)));
      Assert.NotNull(page.session.additions.overlays.Single(o => o.title.StartsWith("Override")).prepare(page.session)(new Cell(1, 0), 0));
      panel.view().find<Table>("cells").select!(1, 0);
      panel.view().press("Take out");
      Assert.Single(OverrideSets.cells(page.session.map!, "bridge"));
   }

   [Fact]
   public void validate_says_whether_the_world_compiles()
   {
      page.menus[0].entries.First(e => e.label == "Validate").click!();
      Assert.Contains("compile", said[^1]);
   }
}
