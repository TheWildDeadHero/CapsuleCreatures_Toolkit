using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>The tabs and map tools of what stands on the maps: events, objects, encounters, locations.</summary>
public sealed class PlacedPanelTests : IDisposable
{
   private readonly TestWorld files = new();
   private readonly SilentHost host = new();
   private readonly WorldPage page;
   private readonly List<string> said = [];

   public PlacedPanelTests()
   {
      page = new WorldPage { host = host };
      page.status += said.Add;
      page.open(files.path("world.json"));
      page.view();
      session.select_layer(0);
      session.select_stamp(new Stamp([["ground/red"]]));
      session.apply([new Cell(0, 0), new Cell(1, 0), new Cell(2, 0)]);
      session.select_layer(null);
   }

   public void Dispose() => files.Dispose();

   private MapSession session => page.session!;

   private JsonObject map => session.map!;

   private PagePanel show(string id)
   {
      page.show_panel(id);
      return page.panel;
   }

   private AddedTool tool(string label)
   {
      AddedTool found = session.additions.tools.Single(t => t.label == label);
      session.select_tool(found);
      return found;
   }

   private CellMark? mark(string overlay, Cell at)
   {
      return session.additions.overlays.Single(o => o.title == overlay).prepare(session)(
         at, MapCells.get_attribute(map, at) ?? 0);
   }

   private string? hover(Cell at)
   {
      return string.Join('\n', session.additions.hover_texts.Select(text => text(session, at)).OfType<string>());
   }

   [Fact]
   public void the_event_tool_places_what_the_tab_edits()
   {
      AddedTool events = tool("Events");
      session.apply([new Cell(1, 0)]);
      Assert.Equal("S", mark("Map events", new Cell(1, 0))?.text);
      Assert.StartsWith("sign 0", hover(new Cell(1, 0)));

      PagePanel panel = show("events");
      Assert.Equal(0, panel.view().find<Table>("events").selected_row);
      panel.view().find<NumberField>("x").commit(2);
      panel.view().find<Choice>("Read facing").select(1);
      JsonObject sign = EventEdits.of(map, EventEdits.SIGNS)[0];
      Assert.Equal(new Cell(2, 0), Cells.of(sign.get("at")));
      Assert.NotNull(sign.get("facing"));

      events.options(session, () => { })!.find<Choice>("action").select(2);
      session.apply([new Cell(2, 0)]);
      Assert.Empty(EventEdits.all(map));
      page.undo();
      Assert.Single(EventEdits.all(map));
   }

   [Fact]
   public void a_warp_gets_a_trigger_and_a_direction()
   {
      PagePanel panel = show("events");
      panel.view().press("Add warp");
      panel.view().find<Choice>("Fires on").select(3);
      JsonObject warp = EventEdits.of(map, EventEdits.WARPS)[0];
      Assert.Equal(("door", "down"), (warp.text("trigger"), warp.text("direction")));
      panel.view().find<Choice>("Fires on").select(0);
      Assert.Null(warp.get("direction"));
      Assert.Equal("W", mark("Map events", new Cell(0, 0))?.text);
      host.answer("steps");
      host.answer("16");
      panel.view().press("add hook");
      Assert.Single(EventEdits.hooks(session.world.file.data));
   }

   [Fact]
   public void an_object_gets_a_route_a_sight_and_a_page()
   {
      PagePanel panel = show("objects");
      panel.view().press("Add object");
      panel.view().find<Choice>("Movement").select(ObjectEdits.movements.ToList().IndexOf(ObjectEdits.CUSTOM));
      panel.view().find<TextField>("route text").commit("left 2\nfly");
      Assert.StartsWith("error", panel.view().find<Label>("route status").text);
      panel.view().find<TextField>("route text").commit("left 2\nwait 5");
      panel.view().press("route apply");
      panel.view().find<NumberField>("Spotter sight").commit(2);
      panel.view().press("add page");
      panel.view().find<Check>("absent while this page applies").set(true);
      JsonObject data = ObjectEdits.of(map)[0];
      Assert.Equal(["left 2", "wait 5"], data.child("route")!.array("steps")!);
      Assert.Equal("Sv", mark("Map objects", new Cell(0, 0))?.text);
      Assert.True(mark("Map objects", new Cell(0, 2)) is { text: null });
      Assert.True(ObjectEdits.pages(data)[0].get("hidden") is true);
      Assert.False(panel.view().find<Choice>("page movement").enabled);
   }

   [Fact]
   public void a_turning_object_keeps_only_settings_that_differ()
   {
      PagePanel panel = show("objects");
      panel.view().press("Add object");
      panel.view().find<Choice>("Movement").select(ObjectEdits.movements.ToList().IndexOf("turn"));
      panel.view().find<Choice>("Choose from").select(0);
      panel.view().find<Choice>("Delays").select(1);
      JsonObject settings = ObjectEdits.of(map)[0].child("movement_args")!;
      Assert.Equal(2, settings.array("choices")!.Count);
      panel.view().find<Choice>("Delays").select(0);
      Assert.Null(ObjectEdits.of(map)[0].child("movement_args")!.get("delays"));
      Assert.DoesNotContain(said, text => text.Contains("error"));
   }

   [Fact]
   public void encounters_are_painted_and_their_table_edited()
   {
      tool("Encounters");
      session.apply([new Cell(0, 0), new Cell(5, 5)]);
      Assert.Equal("0", mark("Encounter tables", new Cell(0, 0))?.text);
      Assert.Contains("no encounter table", hover(new Cell(0, 0)));

      PagePanel panel = show("encounters");
      panel.view().press("Add table");
      Assert.Equal("1", panel.view().find<Table>("tables").rows[0][5].text);
      panel.view().find<TextField>("Rate").commit("1/10");
      panel.view().find<TextField>("Label").commit("Grass");
      JsonObject table = Encounters.tables_of(session.world, "field")[0];
      Assert.Equal(("1/10", "Grass"), (table.text("rate"), Encounters.label(table)));

      panel.view().find<EntryList>("files").select("*shared");
      host.answer("pond");
      panel.view().press("Add shared table");
      panel.view().find<EntryList>("files").select("field");
      host.answer(0);
      panel.view().press("Use shared...");
      Assert.Equal("pond", Encounters.tables_of(session.world, "field")[0].text(Encounters.SHARED));
      page.undo();
      Assert.Null(Encounters.tables_of(session.world, "field")[0].text(Encounters.SHARED));
   }

   [Fact]
   public void a_location_is_renamed_with_its_maps()
   {
      PagePanel panel = show("locations");
      host.answer("plain");
      panel.view().press("add style");
      host.answer("home");
      host.answer("HOME");
      panel.view().press("add location");
      panel.view().find<Choice>("map location").select(1);
      Assert.Equal("location home", hover(new Cell(0, 0)));
      panel.view().find<TextField>("Key").commit("village");
      Assert.Equal("village", Locations.of_map(map));
      Assert.Equal("plain", Locations.all(session.world.file.data).child("village")!.text("banner"));
      page.undo();
      Assert.Equal("home", Locations.of_map(map));
   }
}
