using Jade.Core.Editing;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

public class InputTests
{
   [Fact]
   public void a_fast_drag_skips_no_cell()
   {
      MapStroke stroke = new(new Cell(0, 0), false);
      stroke.extend(new Cell(5, -2));
      stroke.extend(new Cell(5, -2));
      Assert.Equal(new Cell(0, 0), stroke.cells[0]);
      Assert.Equal(new Cell(5, -2), stroke.cells[^1]);
      Assert.All(stroke.cells.Zip(stroke.cells.Skip(1)), pair =>
         Assert.True(Math.Max(Math.Abs(pair.First.x - pair.Second.x), Math.Abs(pair.First.y - pair.Second.y)) == 1));
   }

   [Fact]
   public void a_rectangle_starts_at_its_top_left_whichever_way_it_was_dragged()
   {
      MapStroke stroke = new(new Cell(3, 3), true);
      stroke.extend(new Cell(1, 2));
      Assert.Equal(new CellArea(1, 2, 3, 2), stroke.area);
      Assert.Equal(new Cell(1, 2), stroke.cells[0]);
   }

   [Fact]
   public void the_palette_finds_pictures_and_rectangles()
   {
      PaletteSection first = new("a", ["a/0", "a/1", "a/2", "a/3"]);
      PaletteSection second = new("b", ["b/0"]);
      PaletteLayout layout = new([first, second], PaletteLayout.PICTURE * 3 + 10);
      Assert.Equal(3, layout.columns);

      foreach ((string name, int x, int y) in layout.pictures())
      {
         Assert.Equal(name, layout.name_at(layout.position_at(x + 1, y + 1)!.Value));
      }

      Assert.Null(layout.position_at(PaletteLayout.PICTURE * 2, PaletteLayout.PICTURE * 1.5));
      PalettePosition top = new(0, 0, 0);
      Stamp block = layout.stamp_between(top, new PalettePosition(0, 1, 1))!;
      Assert.Equal(["a/0", "a/1", "a/3"], block.names);
      Assert.Null(layout.stamp_between(top, new PalettePosition(1, 0, 0)));
   }
}
