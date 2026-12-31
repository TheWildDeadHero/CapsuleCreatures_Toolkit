using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

public sealed class MapSessionTests : IDisposable
{
   private readonly TestWorld files = new();
   private readonly MapSession session;
   private string? status;

   public MapSessionTests()
   {
      session = new MapSession(files.open());
      session.status += message => status = message;
   }

   public void Dispose() => files.Dispose();

   private JsonObject map => session.map!;

   private string? shown(int layer, int x, int y) => session.name_of(MapCells.get_tile(map, layer, new Cell(x, y)));

   private void paint(string name, params Cell[] cells)
   {
      session.select_stamp(new Stamp(name));
      session.apply(cells);
   }

   [Fact]
   public void a_world_opens_on_its_back_layer_with_a_metatile_picked()
   {
      Assert.Equal(0, session.layer);
      Assert.Equal(["ground/red"], session.stamp!.names);
      Assert.Null(session.error);
      Assert.Equal(["ground/red", "ground/mixed"], session.palette.SelectMany(s => s.names));
   }

   [Fact]
   public void painting_adds_chunks_and_undo_takes_them_back()
   {
      paint("ground/mixed", new Cell(-1, 0), new Cell(9, 0));
      Assert.Equal("ground/mixed", shown(0, -1, 0));
      Assert.Equal(2, MapCells.chunks(map).Count());
      Assert.Equal("Paint", session.undo_target!.undo_label);
      session.undo();
      Assert.Empty(MapCells.chunks(map));
      Assert.Empty(map.array("metatiles")!);
   }

   [Fact]
   public void a_stamp_repeats_from_the_first_cell_and_leaves_its_empty_cells_alone()
   {
      session.select_tool(MapTool.Rectangle);
      session.select_stamp(new Stamp([["ground/red", null]]));
      session.apply(new CellArea(1, 1, 4, 1).cells().ToList());
      Assert.Equal(["ground/red", null, "ground/red", null], Enumerable.Range(1, 4).Select(x => shown(0, x, 1)));
      Assert.False(MapCells.is_painted(map, new Cell(2, 1)));
   }

   [Fact]
   public void fill_stays_inside_the_area_and_the_chunk()
   {
      paint("ground/red", [.. new CellArea(0, 0, 8, 1).cells()]);
      session.select_tool(MapTool.Fill);
      paint("ground/mixed", new Cell(3, 0));
      Assert.All(Enumerable.Range(0, 8), x => Assert.Equal("ground/mixed", shown(0, x, 0)));
      Assert.Null(shown(0, 0, 1));
      Assert.Equal(["ground/mixed"], map.array("metatiles")!);
   }

   [Fact]
   public void attributes_need_painted_cells()
   {
      session.select_layer(null);
      session.apply([new Cell(0, 0)]);
      Assert.Contains("painted cells", status);
      Assert.Null(session.undo_target!.undo_label);
   }

   [Fact]
   public void behaviors_join_and_leave_the_dictionary()
   {
      paint("ground/red", new Cell(0, 0));
      session.select_layer(null);
      session.select_field(AttributeField.Behavior);
      session.select_behavior("water");
      session.apply([new Cell(0, 0)]);
      Assert.Equal(["normal", "water"], map.array("behaviors")!);
      Assert.Contains("water", session.describe(new Cell(0, 0)));
      session.select_behavior("normal");
      session.apply([new Cell(0, 0)]);
      Assert.Equal(["normal"], map.array("behaviors")!);
   }

   [Fact]
   public void picking_takes_a_rectangle_of_the_map()
   {
      paint("ground/red", new Cell(0, 0));
      paint("ground/mixed", new Cell(1, 1));
      session.pick(new CellArea(0, 0, 2, 2));
      Assert.Equal(["ground/red", null, null, "ground/mixed"],
                   new CellArea(0, 0, 2, 2).cells().Select(c => session.stamp![c.x, c.y]));
      session.pick(new Cell(1, 1));
      Assert.True(session.stamp!.is_single);
   }

   [Fact]
   public void a_tileset_still_painted_cannot_be_left_out()
   {
      paint("ground/red", new Cell(0, 0));
      session.set_tilesets(["extra"]);
      Assert.Contains("still painted", status);
      Assert.Equal(["ground"], map.array("tilesets")!);
      session.set_tilesets(["extra", "ground"]);
      Assert.Equal(["ground", "extra"], map.array("tilesets")!);
   }

   [Fact]
   public void switching_the_dictionary_keeps_what_the_map_shows()
   {
      paint("ground/mixed", new Cell(0, 0));
      session.set_uses_all(true);
      Assert.Equal("all", map.text("metatiles"));
      Assert.Equal("ground/mixed", shown(0, 0, 0));
      session.set_uses_all(false);
      Assert.Equal(["ground/mixed"], map.array("metatiles")!);
      Assert.Equal("ground/mixed", shown(0, 0, 0));
   }

   [Fact]
   public void a_removed_layer_leaves_the_back_layer_current()
   {
      session.select_layer(1);
      session.remove_layer();
      Assert.Single(session.layers);
      Assert.Equal(0, session.layer);
   }

   [Fact]
   public void a_layer_without_a_grid_in_a_chunk_can_be_painted()
   {
      paint("ground/red", new Cell(0, 0));
      session.document!.edit("Null grid", () => MapCells.chunks(map).First().array("layers")![1] = null);
      session.refresh();
      session.select_layer(1);
      paint("ground/mixed", new Cell(0, 0));
      Assert.Equal("ground/mixed", shown(1, 0, 0));
   }

   [Fact]
   public void a_border_phase_that_wraps_to_nothing_is_not_kept()
   {
      session.resize_border(2, 1);
      session.document!.edit("Phase", () => map.child("border")!["phase"] = new JsonArray([1L, 0L]));
      session.resize_border(3, 1);
      Assert.Equal([1L, 0L], map.child("border")!.array("phase")!);
      session.resize_border(1, 2);
      Assert.False(map.child("border")!.ContainsKey("phase"));
   }

   [Fact]
   public void a_new_map_is_saved_with_the_world_that_lists_it()
   {
      session.edit_groups("New group", world => MapGroups.add(world, [], "Towns"));
      session.add_map("town", ["ground"], ["Towns"]);
      Assert.Equal("town", session.map_name);
      Assert.True(session.world.dirty);
      session.world.save_all();
      Assert.False(session.world.dirty);
      World again = files.open();
      Assert.Equal(["field", "town"], again.map_names);
      Assert.Equal("town", MapGroups.tree(again.file.data, again.map_names)[0].children[0].name);
      Assert.Null(again.compiled_map("town").error);
   }

   [Fact]
   public void a_broken_map_file_is_reported_and_not_shown()
   {
      session.add_map("other", ["ground"], []);
      session.world.save_all();
      File.WriteAllText(files.path("field.json"), "{ not json");
      MapSession fresh = new(files.open());
      Assert.Equal("other", fresh.map_name);
      fresh.status += message => status = message;
      fresh.select_map("field");
      Assert.StartsWith("field:", status);
      Assert.Equal("other", fresh.map_name);
   }

   [Fact]
   public void a_broken_tileset_says_why_and_the_map_stays_open()
   {
      File.WriteAllText(files.path("ground.json"), "[]");
      MapSession fresh = new(files.open());
      Assert.Equal("field", fresh.map_name);
      Assert.NotNull(fresh.error);
      Assert.Empty(fresh.palette.SelectMany(s => s.names));
   }
}
