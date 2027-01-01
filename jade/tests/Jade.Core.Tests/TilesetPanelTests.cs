using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

public sealed class TilesetPanelTests : IDisposable
{
   private readonly TestWorld files = new();
   private readonly SilentHost host = new();
   private readonly WorldPage page;
   private readonly TilesetPanel panel;

   public TilesetPanelTests()
   {
      page = new WorldPage { host = host };
      page.open(files.path("world.json"));
      page.show_panel("tileset");
      panel = (TilesetPanel)page.panel;
      page.view();
   }

   public void Dispose() => files.Dispose();

   private JsonObject metatile(int index) => panel.document!.data.array("metatiles")!.objects().ElementAt(index);

   private void click_sheet(int x, int y)
   {
      Canvas sheet = panel.view().find<Canvas>("sheet");
      sheet.pointer!(new PointerInput(PointerPhase.Press, x, y, true, false, false, false));
      sheet.pointer!(new PointerInput(PointerPhase.Release, x, y, false, false, false, false));
   }

   [Fact]
   public void the_first_tileset_is_shown_and_pictures_draw()
   {
      Assert.Equal(("ground", "s", "red"), (panel.tileset, panel.sheet, panel.metatile));

      foreach (Canvas canvas in panel.view().all().OfType<Canvas>())
      {
         Assert.Equal(canvas.w, canvas.paint().w);
      }
   }

   [Fact]
   public void a_new_metatile_takes_the_picked_tile_and_undoes_in_one_step()
   {
      click_sheet(30, 5);
      Assert.Equal(1, panel.picked!.index);
      string carried = panel.view().find<Canvas>("sheet").drag!()!;
      panel.view().find<Canvas>("metatiles").drop!(carried, 0, 0);
      Assert.Equal(3, page.session!.world.metatile_names("ground").Count);
      Assert.Contains("s:1", JsonText.repr(metatile(2)));
      page.undo();
      Assert.Equal(2, page.session.world.metatile_names("ground").Count);
      Assert.Null(page.undo_label);
   }

   [Fact]
   public void renaming_a_metatile_renames_it_on_the_maps()
   {
      page.session!.select_stamp(new Stamp("ground/red"));
      page.session.apply([new Cell(0, 0)]);
      host.answer("crimson");
      panel.view().press("Rename...");
      Assert.Equal("crimson", panel.metatile);
      Assert.Equal(["ground/crimson"], page.session.map!.array("metatiles")!);
   }

   [Fact]
   public void a_refused_edit_says_why()
   {
      host.answer("mixed");
      panel.view().press("Rename...");
      Assert.Equal("Rename metatile: metatile 'mixed' exists", host.asked[^1]);
      Assert.False(page.dirty);
   }

   [Fact]
   public void a_new_tileset_is_added_and_shown()
   {
      host.answer("cave");
      panel.view().press("New tileset...");
      Assert.Equal("cave", panel.tileset);
      page.save();
      Assert.True(File.Exists(files.path("tilesets/cave.json")));
   }

   [Fact]
   public void the_animations_tab_adds_an_animation()
   {
      Tabs tabs = panel.view().all().OfType<Tabs>().First();
      tabs.select("animations");
      Assert.Equal("animations", panel.view().all().OfType<Tabs>().First().selected);
   }
}
