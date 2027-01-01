using Jade.Core.Assets;
using Jade.Core.Assets.Images;
using Jade.Core.Assets.Screens.Plans;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>The panels of what screens load and of screen plans, without a window and without the engine.</summary>
public sealed class ScreenPanelTests : IDisposable
{
   private readonly TestAssets files = new();

   public void Dispose() => files.Dispose();

   private JsonObject asset(string key) => files.page.session!.manifest.find_asset(key)!;

   private static PointerInput press_at(int x, int y) => new(PointerPhase.Press, x, y, true, false, false, false);

   private async Task<PagePanel> open_graphics()
   {
      PagePanel panel = await files.open("screen_graphics");

      foreach (string kind in new[] { "palette", "tiles", "tilemap" })
      {
         files.host.answer("BG");
         panel.view().press($"New {kind}...");
      }

      return panel;
   }

   [Fact]
   public async Task a_map_is_painted_with_a_picked_tile()
   {
      PagePanel panel = await open_graphics();
      panel.view().find<Canvas>("tiles").pointer!(press_at(17, 3));
      Assert.Equal("Entry: t2 p0 (0x0002)", panel.view().find<Label>("entry").text);
      panel.view().find<NumberField>("Rectangle").commit(2);
      panel.view().find<NumberField>("cells, tile step").commit(1);
      panel.view().find<Canvas>("picture").pointer!(press_at(8, 8));
      Assert.Equal([0L, 2L, 3L, 0L], asset("tilemap:BG").array("cells")!.Skip(32).Take(4));
      files.studio.page.undo();
      Assert.Equal(0L, asset("tilemap:BG").array("cells")![33]);
   }

   [Fact]
   public async Task tiles_and_colors_are_edited_and_refused()
   {
      PagePanel panel = await open_graphics();
      panel.view().find<EntryList>("assets").select("tiles:BG");
      panel.view().find<TextField>("shapes").commit("[{");
      Assert.StartsWith("JSON error", panel.view().find<TextField>("shapes").problem);
      Assert.Equal("[{", panel.view().find<TextField>("shapes").value);
      panel.view().find<TextField>("shapes").commit("""[{"shape": "rect", "x": 0, "y": 0, "w": 8, "h": 8, "color": 3}]""");
      Assert.Single(asset("tiles:BG").array("shapes")!);
      panel.view().find<NumberField>("Fill index").commit(99);
      Assert.Contains("fill must be 0-15", files.status);
      panel.view().find<EntryList>("assets").select("palette:BG");
      panel.view().find<Canvas>("picture").pointer!(press_at(40, 2));
      panel.view().find<TextField>("color").commit("#ff0000");
      Assert.Equal("#ff0000", asset("palette:BG").array("colors")![3]);
      panel.view().find<TextField>("color").commit("red");
      Assert.Equal("'red': a colour is #rrggbb or a BGR555 number", files.status);
   }

   [Fact]
   public async Task a_picture_is_imported_and_exported()
   {
      byte[] colors = [0, 0, 0, 255, 0, 0, 0, 255, 0];
      IndexedImage image = new(16, 8, Enumerable.Range(0, 128).Select(i => (byte)(i % 16 / 8 + 1)).ToArray());
      PalettePng.write(files.path("scene.png"), image, colors);
      PagePanel panel = await files.open("screen_graphics");
      files.host.answer(files.path("scene.png")).answer(0).answer("scene");
      panel.view().press("Import PNG...");
      Assert.Equal("Imported tiles:scene, tilemap:scene, palette:scene", files.status);
      Assert.True(File.Exists(files.path("screen/scene.4bpp")));
      files.host.answer(files.path("out.png"));
      panel.view().press("Export PNG...");
      Assert.Equal(image.indices.Take(16), PalettePng.read(files.path("out.png")).indices.Take(16));
   }

   [Fact]
   public async Task a_plan_is_made_edited_and_exported()
   {
      await open_graphics();
      PagePanel panel = await files.open("screen_plans");
      files.host.answer("list");
      panel.view().press("New plan...");
      Document plan = files.page.documents.Single(d => d.schema == ScreenPlan.SCHEMA);
      panel.view().press("Add");
      panel.view().find<Choice>("tiles").select(1);
      Assert.Equal("tiles:BG", plan.data.array("layers")!.objects().First().text("tiles"));
      Assert.NotNull(panel.view().find<Canvas>("picture").paint());
      Assert.True(panel.view().shows<Label>("ok: plan: no problems"));
      panel.view().find<Table>("transitions").commit!(2, 1, "to_grey");
      Assert.Contains("transition 'to_grey': one of none", files.status);
      panel.view().find<Table>("transitions").commit!(2, 1, """{"mask": "bg"}""");
      panel.view().find<Choice>("fade").select(3);
      Assert.StartsWith("out: call 1 of ", panel.view().find<Label>("fade state").text);
      panel.view().find<TextField>("Name").commit("Bad Name");
      Assert.Equal("list", plan.data.text("name"));
      files.host.answer(files.path("list_screen.h"));
      panel.view().press("Export C++...");
      Assert.Contains("namespace list_screen", File.ReadAllText(files.path("list_screen.h")));
      files.studio.page.undo();
      Assert.Equal("to_black", plan.data.child("transitions")!.text("out"));
   }
}
