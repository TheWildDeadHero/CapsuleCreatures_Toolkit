using Agate.Painting;
using Jade.Core.Editing;
using Jade.Core.Tests;
using Jade.Core.Worlds;
using Xunit;

namespace Agate.Painting.Tests;

public sealed class MapPainterTests : IDisposable
{
   private const int CELL_SIZE = 32;
   private const int MIDDLE = CELL_SIZE / 2 + 1;
   private const uint RED = 0xFF0000;
   private const uint BLACK = 0;
   private const uint BLUE = 0x0000FF;

   private static readonly MapViewport view = new(new CellArea(-1, -1, 4, 4), CELL_SIZE);

   private readonly TestWorld files = new();
   private readonly MapSession session;

   public MapPainterTests()
   {
      session = new MapSession(files.open());
      session.select_stamp(new Stamp("ground/red"));
      session.apply([new Cell(0, 0)]);
   }

   public void Dispose() => files.Dispose();

   private PixelSurface draw(MapPointer pointer = default, PixelRect? part = null)
   {
      PixelSurface surface = new(part ?? new PixelRect(0, 0, view.width, view.height));
      MapPainter.draw_map(surface, session, view, true, pointer);
      return surface;
   }

   /// <summary>A pixel near the middle of a cell, away from the lines.</summary>
   private static uint middle(PixelSurface surface, int x, int y)
   {
      PixelRect cell = view.rect_of(new Cell(x, y));
      return surface[cell.x + MIDDLE, cell.y + MIDDLE];
   }

   [Fact]
   public void a_painted_cell_shows_its_metatile_and_the_rest_the_border()
   {
      PixelSurface surface = draw();
      Assert.Equal(RED, middle(surface, 0, 0));
      Assert.Equal(BLACK, middle(surface, -1, -1));
   }

   [Fact]
   public void a_part_shows_the_same_pixels_as_the_whole()
   {
      PixelRect part = new(27, 19, 50, 41);
      MapPointer pointer = new(new Cell(1, 0), null, false);
      PixelSurface whole = draw(pointer);
      PixelSurface piece = draw(pointer, part);

      for (int y = part.y; y < part.bottom; y++)
      {
         for (int x = part.x; x < part.right; x++)
         {
            Assert.Equal(whole[x, y], piece[x, y]);
         }
      }
   }

   [Fact]
   public void the_mouse_shows_what_a_click_would_paint()
   {
      Assert.Equal(BLACK, middle(draw(), 1, 1));
      Assert.NotEqual(BLACK, middle(draw(new MapPointer(new Cell(1, 1), null, false)), 1, 1));
      session.select_tool(MapTool.Erase);
      Assert.Equal(BLACK, middle(draw(new MapPointer(new Cell(1, 1), null, false)), 1, 1));
   }

   [Fact]
   public void an_overlay_marks_painted_cells_in_place_of_the_attributes()
   {
      const byte SOLID = byte.MaxValue;
      session.select_overlay(new AddedOverlay("Blue", _ => (_, _) => new CellMark((0, 0, SOLID, SOLID), "7")));
      PixelSurface surface = new(new PixelRect(0, 0, view.width, view.height));
      List<PixelLabel> labels = MapPainter.draw_map(surface, session, view, true, default);
      Assert.Equal(BLUE, middle(surface, 0, 0));
      Assert.Equal(BLACK, middle(surface, -1, -1));
      Assert.Equal("7", labels.First().text);
   }

   [Fact]
   public void hiding_a_layer_hides_its_metatiles()
   {
      session.show_layer(0, false);
      Assert.Equal(BLACK, middle(draw(), 0, 0));
   }

   [Fact]
   public void attributes_tint_cells_and_give_texts()
   {
      session.select_layer(null);
      session.select_field(AttributeField.Elevation);
      session.select_value(10);
      session.apply([new Cell(0, 0)]);
      PixelSurface surface = new(new PixelRect(0, 0, view.width, view.height));
      PixelLabel label = Assert.Single(MapPainter.draw_map(surface, session, view, true, default));
      Assert.Equal("A", label.text);

      session.select_field(AttributeField.Collision);
      session.select_value(1);
      session.apply([new Cell(0, 0)]);
      Assert.NotEqual(RED, middle(draw(), 0, 0));
   }

   [Fact]
   public void cells_left_of_and_above_zero_are_found()
   {
      Assert.Equal(new Cell(-1, -1), view.cell_at(0, 0));
      Assert.Equal(new Cell(-2, 0), view.cell_at(-1, CELL_SIZE));
      Assert.Equal(new CellArea(0, 0, 1, 1), view.cells_in(new PixelRect(CELL_SIZE, CELL_SIZE, CELL_SIZE, CELL_SIZE)));
      Assert.Equal(0, view.cells_in(new PixelRect(view.width, 0, CELL_SIZE, CELL_SIZE)).w);
   }

   [Fact]
   public void the_palette_frames_what_is_picked()
   {
      PaletteLayout layout = new(session.palette, 100);
      PixelSurface surface = new(new PixelRect(0, 0, 100, layout.height));
      MapPainter.draw_palette(surface, session, layout);
      uint white = PixelSurface.pack(new Rgba(255, 255, 255));
      (_, int x, int y) = layout.pictures().First();
      (_, int other_x, int other_y) = layout.pictures().Last();
      Assert.Equal(white, surface[x, y]);
      Assert.NotEqual(white, surface[other_x, other_y]);
   }

   [Fact]
   public void the_border_shows_a_layer_painted_on_it()
   {
      session.paint_border([new Cell(0, 0)]);
      MapViewport pattern = new(new CellArea(0, 0, 1, 1), CELL_SIZE);
      PixelSurface surface = new(new PixelRect(0, 0, CELL_SIZE, CELL_SIZE));
      MapPainter.draw_border(surface, session, pattern, []);
      Assert.Equal(RED, surface[MIDDLE, MIDDLE]);
   }

   [Fact]
   public void a_see_through_fill_mixes_with_what_is_below()
   {
      PixelSurface surface = new(new PixelRect(0, 0, 1, 1));
      surface.fill(surface.part, new Rgba(200, 100, 0));
      surface.fill(surface.part, new Rgba(0, 0, 255, 51));
      Assert.Equal(PixelSurface.pack(new Rgba(160, 80, 51)), surface[0, 0]);
   }
}
