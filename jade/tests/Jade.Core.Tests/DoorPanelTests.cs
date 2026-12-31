using Jade.Core.Assets;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>The Doors tab of the Assets page, with a world whose metatile a door is bound to.</summary>
public sealed class DoorPanelTests : IDisposable
{
   private readonly TestWorld files = new();
   private readonly SilentHost host = new();
   private readonly AssetsPage page;
   private readonly List<string> said = [];

   public DoorPanelTests()
   {
      File.WriteAllText(files.path("assets.json"), """{"schema": "capsule.assets/1", "id": "test", "assets": []}""");
      page = new AssetsPage { host = host };
      page.status += said.Add;
      page.open(files.path("assets.json"));
      page.view();
      page.show_panel("doors");
      host.answer("door:SHED");
      view.press("New...");
   }

   public void Dispose() => files.Dispose();

   private Node view => page.panel.view();

   private Node preview => view.find<Embedded>("preview").panel.view();

   private JsonObject door => page.session!.manifest.asset("door:SHED");

   [Fact]
   public void a_door_is_made_changed_and_taken_back()
   {
      Assert.Equal(["t0", "t1", "t2", "t3"], view.find<Table>("entries").rows[0].Skip(1).Select(cell => cell.text));
      view.find<NumberField>("height").commit(2);
      Assert.Equal(2, view.find<Table>("entries").rows.Count);
      view.find<Table>("entries").commit!(0, 1, "t1 p2 h");
      Assert.Equal("t1 p2 h", view.find<Table>("entries").rows[0][1].text);
      view.find<Table>("entries").commit!(0, 1, "nothing");
      Assert.Contains("is not an entry", said[^1]);
      view.find<TextField>("Open sound").commit("sound:CREAK");
      Assert.Contains("the game has no such sound", view.find<Label>("sound problems").text);
      page.undo();
      Assert.False(view.shows<Label>("sound problems"));
      view.find<Choice>("Frames show as").select(1);
      Assert.Equal("0x0000", view.find<Table>("entries").rows[0][1].text);
      Assert.True(view.shows<NumberField>("entry frame"));
   }

   [Fact]
   public void its_steps_are_edited_and_close_backwards()
   {
      view.find<Table>("open steps").commit!(1, 1, "9");
      Assert.Equal("9", view.find<Table>("close steps").rows[2][1].text);
      view.find<Check>("Close: the open steps reversed").set(false);
      view.find<Table>("close steps").select!(0, 0);
      view.press("remove close step");
      Assert.Equal(3, door.array("close")!.Count);
      view.find<Table>("open steps").commit!(0, 0, "ajar");
      Assert.StartsWith("The frame of a step is a number or closed", said[^1]);
      view.press("play open");
      Assert.Single(host.timers);
      page.show_panel("sprites");
      Assert.Empty(host.timers);
   }

   [Fact]
   public void the_preview_finds_a_bound_cell()
   {
      Assert.StartsWith("No map of this world binds door:SHED", preview.find<Label>("where").text);
      Assert.Equal(48, preview.find<Canvas>("picture").paint().w);
      preview.find<Choice>("World").select(0);
      Assert.Equal(16, preview.find<Canvas>("picture").paint().w);
      preview.find<Choice>("World").select(1);
      preview.press("Bound cell");
      Assert.Equal("No cell of field is bound to door:SHED", said[^1]);
   }
}
