using Jade.Core.Compilers;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Agate.Painting;

/// <summary>Which cells a map view covers and how large it draws them. Its top-left pixel is 0, 0.</summary>
/// <param name="area">The cells.</param>
/// <param name="cell_size">Pixels per cell.</param>
public readonly record struct MapViewport(CellArea area, int cell_size)
{
   /// <summary>Pixels across.</summary>
   public int width => area.w * cell_size;

   /// <summary>Pixels down.</summary>
   public int height => area.h * cell_size;

   /// <summary>The cell under a pixel, also outside the area.</summary>
   public Cell cell_at(int x, int y)
   {
      return new Cell(area.x + (int)Math.Floor((double)x / cell_size), area.y + (int)Math.Floor((double)y / cell_size));
   }

   /// <summary>The pixels of a cell.</summary>
   public PixelRect rect_of(Cell cell) => rect_of(new CellArea(cell.x, cell.y, 1, 1));

   /// <summary>The pixels of some cells.</summary>
   public PixelRect rect_of(CellArea cells)
   {
      return new PixelRect((cells.x - area.x) * cell_size, (cells.y - area.y) * cell_size, cells.w * cell_size,
                           cells.h * cell_size);
   }

   /// <summary>The cells of the area that some pixels touch.</summary>
   public CellArea cells_in(PixelRect pixels)
   {
      PixelRect inside = pixels.cut_to(new PixelRect(0, 0, width, height));
      return inside.is_empty ? new CellArea(area.x, area.y, 0, 0)
                             : CellArea.between(cell_at(inside.x, inside.y),
                                                cell_at(inside.right - 1, inside.bottom - 1));
   }
}

/// <summary>What the mouse is doing on a map view.</summary>
/// <param name="hover">The cell under it, or null.</param>
/// <param name="stroke">The drag in progress, or null.</param>
/// <param name="is_picking">Whether that drag picks rather than paints.</param>
public readonly record struct MapPointer(Cell? hover, MapStroke? stroke, bool is_picking);

/// <summary>A text the window writes on the drawing itself, with its own font.</summary>
/// <param name="x">Left pixel.</param>
/// <param name="y">Top pixel.</param>
/// <param name="text">The text.</param>
public readonly record struct PixelLabel(int x, int y, string text);

/// <summary>Paints the map editor's views into memory, the way ProjectJade's Direct2D canvases show them.</summary>
public static class MapPainter
{
   /// <summary>Width of the frames around what the mouse touches.</summary>
   public const int FRAME_WIDTH = 2;

   /// <summary>Behind and around a drawing.</summary>
   public static readonly Rgba BACKGROUND = new(30, 30, 36);

   /// <summary>Smallest cell that still gets the cell grid.</summary>
   private const int SMALLEST_GRID_CELL = 16;

   private const byte FADED_OPACITY = 89;
   private const byte STAMP_OPACITY = 153;
   private const int TEXT_INSET = 2;

   private static readonly Rgba black = new(0, 0, 0);
   private static readonly Rgba border_shade = new(0, 0, 0, 120);
   private static readonly Rgba stroke_shade = new(255, 255, 255, 70);
   private static readonly Rgba grid_line = new(0, 0, 0, 60);
   private static readonly Rgba chunk_line = new(255, 220, 0, 140);
   private static readonly Rgba pick_area = new(80, 200, 255);
   private static readonly Rgba hover_frame = new(255, 255, 255);
   private static readonly Rgba blocked = new(255, 40, 40, 110);
   private static readonly Rgba encounter = new(40, 220, 80, 110);
   private static readonly Rgba picked_shade = new(255, 255, 255, 60);

   /// <summary>Tints of behaviors by the map's behavior index; they repeat past the list.</summary>
   private static readonly Rgba[] behaviors =
   [
      new(230, 230, 50, 110), new(50, 230, 110, 110), new(50, 170, 230, 110), new(230, 110, 50, 110),
      new(80, 50, 230, 110), new(110, 230, 50, 110), new(50, 230, 200, 110), new(50, 80, 230, 110),
   ];

   /// <summary>A manifest color ("#rrggbb"); black when it is broken.</summary>
   public static Rgba parse(string? text)
   {
      return Color5.parse_rgb(text) is (byte r, byte g, byte b) ? new Rgba(r, g, b) : black;
   }

   /// <summary>The cells a click on a cell would touch: Paint puts the whole stamp down.</summary>
   public static CellArea hover_area(MapSession? session, Cell cell)
   {
      return session is { tool: MapTool.Paint, added_tool: null, active_stamp: Stamp stamp }
         ? new CellArea(cell.x, cell.y, stamp.w, stamp.h)
         : new CellArea(cell.x, cell.y, 1, 1);
   }

   // -- the map ---------------------------------------------------------------------------------------------------

   /// <summary>Paints the part of a map view a surface covers.</summary>
   /// <param name="surface">The part.</param>
   /// <param name="session">What is edited, or null.</param>
   /// <param name="view">The cells shown and their size.</param>
   /// <param name="grid_shown">Whether lines are drawn between the cells.</param>
   /// <param name="pointer">What the mouse is doing.</param>
   /// <returns>The attribute texts, for the window to write.</returns>
   public static List<PixelLabel> draw_map(PixelSurface surface, MapSession? session, MapViewport view, bool grid_shown,
                                           MapPointer pointer)
   {
      List<PixelLabel> labels = [];
      surface.fill(surface.part, BACKGROUND);
      CellArea visible = view.cells_in(surface.part);

      if (session is not { map: JsonObject map } || visible.w == 0)
      {
         return labels;
      }

      Dictionary<Cell, JsonObject> chunks = MapCells.chunk_index(map);
      List<(Cell cell, JsonObject? chunk, long? attributes)> cells = visible.cells().Select(cell =>
      {
         JsonObject? chunk = chunks.GetValueOrDefault(MapCells.chunk_of(cell));
         return (cell, chunk, MapCells.attribute_in(chunk, cell));
      }).ToList();

      surface.fill(view.rect_of(visible), parse(map.text("backdrop")));
      draw_layers(surface, session, map, view, cells);

      Func<Cell, long, CellMark?>? mark = session.overlay?.prepare(session);

      foreach ((Cell cell, _, long? attributes) in cells)
      {
         PixelRect target = view.rect_of(cell);

         if (attributes is not long value)
         {
            surface.fill(target, border_shade);
         }
         else if (mark is not null)
         {
            CellMark? shown = mark(cell, value);

            if (shown?.color is (byte r, byte g, byte b, byte a))
            {
               surface.fill(target, new Rgba(r, g, b, a));
            }

            if (shown?.text is string text)
            {
               labels.Add(new PixelLabel(target.x + TEXT_INSET, target.y, text));
            }
         }
         else if (session.attributes_shown)
         {
            if (tint_of(session.field, value) is Rgba tint)
            {
               surface.fill(target, tint);
            }

            if (session.attribute_text(value) is string number)
            {
               labels.Add(new PixelLabel(target.x + TEXT_INSET, target.y, number));
            }
         }
      }

      draw_lines(surface, view, visible, grid_shown);
      draw_pointer(surface, session, view, pointer);
      return labels;
   }

   private static void draw_layers(PixelSurface surface, MapSession session, JsonObject map, MapViewport view,
                                   List<(Cell cell, JsonObject? chunk, long? attributes)> cells)
   {
      MapBorder border = MapBorder.of(map);

      // Back to front; a cell's tiles never reach another cell, so whole layers can follow each other.
      foreach (int layer in MapLayers.draw_order(map).Where(session.is_shown))
      {
         byte opacity = session.is_faded(layer) ? FADED_OPACITY : byte.MaxValue;

         foreach ((Cell cell, JsonObject? chunk, long? attributes) in cells)
         {
            int? tile = attributes is null
               ? border.patterns[layer][border.position_at(cell.x, cell.y)]
               : MapCells.tile_in(chunk, layer, cell);

            if (tile is not null)
            {
               surface.draw_metatile(session.atlas, session.name_of(tile), view.rect_of(cell),
                                     attributes is null ? byte.MaxValue : opacity);
            }
         }
      }
   }

   private static Rgba? tint_of(AttributeField field, long cell)
   {
      long value = AttributeCell.get(cell, field);
      bool encounters = AttributeCell.get(cell, AttributeField.Encounter) != 0;

      return field switch
      {
         AttributeField.Collision when value != 0 => blocked,
         AttributeField.Encounter or AttributeField.Slot when encounters => encounter,
         AttributeField.Behavior when value != 0 => behaviors[(value - 1) % behaviors.Length],
         _ => null,
      };
   }

   private static void draw_lines(PixelSurface surface, MapViewport view, CellArea visible, bool grid_shown)
   {
      PixelRect rect = view.rect_of(visible);
      bool cell_lines = grid_shown && view.cell_size >= SMALLEST_GRID_CELL;

      // The far edge of the last cell gets a line too.
      for (int x = visible.x; x <= visible.x + visible.w; x++)
      {
         bool is_chunk = (x & MapFormat.CHUNK_MASK) == 0;

         if (is_chunk || cell_lines)
         {
            surface.fill(new PixelRect((x - view.area.x) * view.cell_size, rect.y, 1, rect.h),
                         is_chunk ? chunk_line : grid_line);
         }
      }

      for (int y = visible.y; y <= visible.y + visible.h; y++)
      {
         bool is_chunk = (y & MapFormat.CHUNK_MASK) == 0;

         if (is_chunk || cell_lines)
         {
            surface.fill(new PixelRect(rect.x, (y - view.area.y) * view.cell_size, rect.w, 1),
                         is_chunk ? chunk_line : grid_line);
         }
      }
   }

   private static void draw_pointer(PixelSurface surface, MapSession session, MapViewport view, MapPointer pointer)
   {
      if (pointer.stroke is MapStroke stroke)
      {
         if (pointer.is_picking)
         {
            surface.frame(view.rect_of(stroke.area), pick_area, FRAME_WIDTH, true);
            return;
         }

         foreach (Cell cell in session.footprint(stroke.cells))
         {
            surface.fill(view.rect_of(cell), stroke_shade);
         }

         return;
      }

      if (pointer.hover is not Cell under)
      {
         return;
      }

      CellArea covered = hover_area(session, under);

      if (session.active_stamp is Stamp stamp)
      {
         // What a click would put down, see-through.
         foreach (Cell cell in covered.cells())
         {
            if (stamp.at(under, cell) is string name)
            {
               surface.draw_metatile(session.atlas, name, view.rect_of(cell), STAMP_OPACITY);
            }
         }
      }

      surface.frame(view.rect_of(covered), hover_frame, FRAME_WIDTH);
   }

   // -- the border and the palette --------------------------------------------------------------------------------

   /// <summary>Paints the border pattern: every shown layer, and the current one also while it is hidden.</summary>
   /// <param name="surface">Where it goes.</param>
   /// <param name="session">What is edited, or null.</param>
   /// <param name="view">The border's cells and their size.</param>
   /// <param name="drag">The cells of the drag in progress.</param>
   public static void draw_border(PixelSurface surface, MapSession? session, MapViewport view,
                                  IReadOnlyList<Cell> drag)
   {
      surface.fill(surface.part, BACKGROUND);

      if (session is not { map: JsonObject map })
      {
         return;
      }

      MapBorder border = MapBorder.of(map);
      surface.fill(view.rect_of(border.area), parse(map.text("backdrop")));

      foreach (int layer in MapLayers.draw_order(map).Where(l => session.is_shown(l) || l == session.layer))
      {
         foreach (Cell cell in border.area.cells())
         {
            if (border.patterns[layer][cell.y * border.w + cell.x] is int tile)
            {
               surface.draw_metatile(session.atlas, session.name_of(tile), view.rect_of(cell));
            }
         }
      }

      foreach (Cell cell in border.area.cells())
      {
         surface.frame(view.rect_of(cell), grid_line);
      }

      foreach (Cell cell in drag)
      {
         surface.fill(view.rect_of(cell), stroke_shade);
      }
   }

   /// <summary>Paints the part of the palette a surface covers, the picked metatiles framed.</summary>
   public static void draw_palette(PixelSurface surface, MapSession? session, PaletteLayout layout)
   {
      surface.fill(surface.part, BACKGROUND);

      if (session is null)
      {
         return;
      }

      HashSet<string> picked = session.stamp?.names.ToHashSet() ?? [];

      foreach ((string name, int x, int y) in layout.pictures())
      {
         PixelRect target = new(x, y, PaletteLayout.PICTURE, PaletteLayout.PICTURE);

         if (target.cut_to(surface.part).is_empty)
         {
            continue;
         }

         surface.fill(target, black);
         surface.draw_metatile(session.atlas, name, target);

         if (picked.Contains(name))
         {
            surface.fill(target, picked_shade);
            surface.frame(target, hover_frame, FRAME_WIDTH);
         }
      }
   }
}
