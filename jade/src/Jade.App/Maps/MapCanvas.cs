using System.Numerics;
using Jade.Core.Drawing;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;
using Microsoft.Graphics.Canvas;
using Microsoft.Graphics.Canvas.Geometry;
using Microsoft.Graphics.Canvas.Text;
using Microsoft.Graphics.Canvas.UI.Xaml;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.Foundation;
using Windows.System;
using Windows.UI;

namespace Jade.App.Maps;

/// <summary>
/// Draws the edited map and turns the mouse into tool strokes. Only the visible part is drawn, and moving the mouse
/// repaints only the cells it touches. The scroll bars always work, also during a stroke.
/// </summary>
internal sealed partial class MapCanvas : UserControl
{
   /// <summary>Zoom steps, in percent: 100 is one screen pixel per map pixel.</summary>
   public static readonly int[] ZOOM_LEVELS = [50, 100, 150, 200, 300, 400, 600];

   /// <summary>Zoom a map opens at.</summary>
   public const int DEFAULT_ZOOM = 200;

   private const double PERCENT = 100;

   /// <summary>Share of the view that lies before its middle.</summary>
   private const double MIDDLE = 0.5;

   /// <summary>Unpainted cells shown around the map, on each side.</summary>
   private const int MARGIN = 4;

   /// <summary>Cells shown of a map without chunks, on each side.</summary>
   private const int EMPTY_SIZE = 16;

   /// <summary>Smallest cell that still gets the cell grid.</summary>
   private const double SMALLEST_GRID_CELL = 16;

   private const float FADED_OPACITY = 0.35f;
   private const float STAMP_OPACITY = 0.6f;
   private const float FRAME_WIDTH = 2;
   private const float TEXT_SIZE = 11;
   private const float TEXT_INSET = 2;

   private readonly CanvasVirtualControl canvas = new();
   private readonly ScrollViewer scroller;
   private readonly AtlasTexture texture = new();
   private readonly CanvasTextFormat text_format =
      new() { FontSize = TEXT_SIZE, WordWrapping = CanvasWordWrapping.NoWrap };
   private readonly CanvasStrokeStyle dashed = new() { DashStyle = CanvasDashStyle.Dash };

   private MapSession? session;
   private CellArea area = new(0, 0, EMPTY_SIZE, EMPTY_SIZE);
   private string? shown_map;
   private int zoom_percent = DEFAULT_ZOOM;
   private bool grid_shown = true;
   private Cell? hover;
   private MapStroke? stroke;

   /// <summary>Whether the drag in progress picks (right button) rather than paints.</summary>
   private bool is_picking;

   /// <summary>Creates the view.</summary>
   public MapCanvas()
   {
      scroller = new ScrollViewer
      {
         Content = canvas,
         HorizontalScrollMode = ScrollMode.Auto,
         HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
         VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
         Background = new Microsoft.UI.Xaml.Media.SolidColorBrush(ViewColors.BACKGROUND),
      };
      Content = scroller;
      IsTabStop = true;
      canvas.ClearColor = ViewColors.BACKGROUND;
      canvas.RegionsInvalidated += draw_regions;
      canvas.PointerPressed += press;
      canvas.PointerMoved += move;
      canvas.PointerReleased += release;
      canvas.PointerCaptureLost += (_, _) => drop_stroke();
      canvas.PointerExited += (_, _) => set_hover(null);
      canvas.PointerWheelChanged += turn_wheel;
   }

   /// <summary>Raised with the cell under the mouse, or null.</summary>
   public event Action<Cell?>? hovered;

   /// <summary>Raised when the mouse wheel changed the zoom.</summary>
   public event Action? zoomed;

   /// <summary>The zoom, in percent. Changing it keeps the middle of the view in place.</summary>
   public int zoom
   {
      get => zoom_percent;
      set
      {
         double scale = (double)value / zoom_percent;
         double middle_x = (scroller.HorizontalOffset + scroller.ViewportWidth * MIDDLE) * scale;
         double middle_y = (scroller.VerticalOffset + scroller.ViewportHeight * MIDDLE) * scale;
         zoom_percent = value;
         resize();
         scroll_to(middle_x - scroller.ViewportWidth * MIDDLE, middle_y - scroller.ViewportHeight * MIDDLE);
      }
   }

   /// <summary>Whether lines are drawn between the cells.</summary>
   public bool is_grid_shown
   {
      get => grid_shown;
      set
      {
         grid_shown = value;
         canvas.Invalidate();
      }
   }

   /// <summary>Screen units per cell.</summary>
   private double cell_size => MetatileAtlas.METATILE * zoom_percent / PERCENT;

   /// <summary>Shows a session's map, or nothing.</summary>
   public void show(MapSession? shown)
   {
      session = shown;
      CellArea old = area;
      CellArea? bounds = session?.map is JsonObject map ? MapCells.bounds(map) : null;
      area = bounds is CellArea b
         ? new CellArea(b.x - MARGIN, b.y - MARGIN, b.w + MARGIN + MARGIN, b.h + MARGIN + MARGIN)
         : new CellArea(0, 0, EMPTY_SIZE, EMPTY_SIZE);
      resize();

      // A chunk added left of or above the view must not move the map under the mouse.
      if (shown_map == session?.map_name && (old.x, old.y) != (area.x, area.y))
      {
         scroll_to(scroller.HorizontalOffset + (old.x - area.x) * cell_size,
                   scroller.VerticalOffset + (old.y - area.y) * cell_size);
      }

      shown_map = session?.map_name;
      canvas.Invalidate();
   }

   /// <summary>Draws again what the mouse would paint.</summary>
   public void refresh_hover() => canvas.Invalidate();

   private void resize()
   {
      canvas.Width = area.w * cell_size;
      canvas.Height = area.h * cell_size;
      canvas.Invalidate();
   }

   private void scroll_to(double x, double y)
   {
      // The new size counts only after a layout pass.
      scroller.UpdateLayout();
      scroller.ChangeView(x, y, null, true);
   }

   private Rect rect_of(CellArea cells)
   {
      return new Rect((cells.x - area.x) * cell_size, (cells.y - area.y) * cell_size, cells.w * cell_size,
                      cells.h * cell_size);
   }

   private static CellArea single(Cell cell) => new(cell.x, cell.y, 1, 1);

   private void invalidate(CellArea cells)
   {
      Rect rect = rect_of(cells);
      Rect whole = new(0, 0, canvas.Width, canvas.Height);

      // The hover frame reaches past its cells.
      rect = new Rect(rect.X - FRAME_WIDTH, rect.Y - FRAME_WIDTH, rect.Width + FRAME_WIDTH + FRAME_WIDTH,
                      rect.Height + FRAME_WIDTH + FRAME_WIDTH);
      rect.Intersect(whole);

      if (!rect.IsEmpty)
      {
         canvas.Invalidate(rect);
      }
   }

   // -- mouse -----------------------------------------------------------------------------------------------------

   private Cell cell_at(Point point)
   {
      return new Cell(area.x + (int)Math.Floor(point.X / cell_size), area.y + (int)Math.Floor(point.Y / cell_size));
   }

   private void press(object sender, PointerRoutedEventArgs e)
   {
      // Without this no control has the keyboard after a click, and shortcuts do nothing.
      Focus(FocusState.Pointer);
      PointerPoint point = e.GetCurrentPoint(canvas);

      // A finger scrolls the map; painting needs a mouse or a pen.
      if (session?.map is null || stroke is not null || e.Pointer.PointerDeviceType == PointerDeviceType.Touch)
      {
         return;
      }

      Cell cell = cell_at(point.Position);
      bool left = point.Properties.IsLeftButtonPressed;

      if (!left && !point.Properties.IsRightButtonPressed)
      {
         return;
      }

      e.Handled = true;

      StrokeShape shape = session.stroke_shape(e.KeyModifiers.HasFlag(VirtualKeyModifiers.Shift));

      if (left && shape == StrokeShape.Click)
      {
         session.apply(new[] { cell });
         return;
      }

      is_picking = !left;
      stroke = new MapStroke(cell, is_picking || shape == StrokeShape.Rectangle);
      canvas.CapturePointer(e.Pointer);
      canvas.Invalidate();
   }

   private void move(object sender, PointerRoutedEventArgs e)
   {
      Cell cell = cell_at(e.GetCurrentPoint(canvas).Position);

      if (cell == hover)
      {
         return;
      }

      set_hover(cell);

      if (stroke is not null)
      {
         stroke.extend(cell);
         canvas.Invalidate();
      }
   }

   private void release(object sender, PointerRoutedEventArgs e)
   {
      MapStroke? done = stroke;
      stroke = null;
      canvas.ReleasePointerCapture(e.Pointer);

      if (done is null || session is null)
      {
         return;
      }

      canvas.Invalidate();

      if (is_picking)
      {
         session.pick(done.area);
      }
      else
      {
         session.apply(done.cells);
      }
   }

   private void drop_stroke()
   {
      // Windows took the mouse away (another window came up): nothing is painted.
      if (stroke is not null)
      {
         stroke = null;
         canvas.Invalidate();
      }
   }

   private void turn_wheel(object sender, PointerRoutedEventArgs e)
   {
      // The wheel scrolls; with Ctrl it zooms.
      if (!e.KeyModifiers.HasFlag(VirtualKeyModifiers.Control))
      {
         return;
      }

      e.Handled = true;
      int step = Math.Sign(e.GetCurrentPoint(canvas).Properties.MouseWheelDelta);
      int index = Array.IndexOf(ZOOM_LEVELS, zoom_percent) + step;

      if (index >= 0 && index < ZOOM_LEVELS.Length)
      {
         zoom = ZOOM_LEVELS[index];
         zoomed?.Invoke();
      }
   }

   private void set_hover(Cell? cell)
   {
      foreach (Cell changed in new[] { hover, cell }.OfType<Cell>())
      {
         invalidate(hover_area(changed));
      }

      hover = cell;
      hovered?.Invoke(cell);
   }

   /// <summary>The cells a click would touch: Paint puts the whole stamp down.</summary>
   private CellArea hover_area(Cell cell)
   {
      return session is { tool: MapTool.Paint, added_tool: null, active_stamp: Stamp stamp }
         ? new CellArea(cell.x, cell.y, stamp.w, stamp.h)
         : single(cell);
   }

   // -- drawing ---------------------------------------------------------------------------------------------------

   private void draw_regions(CanvasVirtualControl sender, CanvasRegionsInvalidatedEventArgs e)
   {
      foreach (Rect region in e.InvalidatedRegions)
      {
         using CanvasDrawingSession drawing = sender.CreateDrawingSession(region);
         drawing.Antialiasing = CanvasAntialiasing.Aliased;

         if (session is { map: JsonObject map } shown)
         {
            draw_map(drawing, shown, map, cells_in(region));
         }
      }
   }

   private CellArea cells_in(Rect region)
   {
      Cell first = cell_at(new Point(region.Left, region.Top));
      Cell last = cell_at(new Point(region.Right, region.Bottom));
      CellArea visible = CellArea.between(first, last);
      int right = Math.Min(visible.x + visible.w, area.x + area.w);
      int bottom = Math.Min(visible.y + visible.h, area.y + area.h);
      int x = Math.Max(visible.x, area.x);
      int y = Math.Max(visible.y, area.y);
      return new CellArea(x, y, Math.Max(0, right - x), Math.Max(0, bottom - y));
   }

   private void draw_map(CanvasDrawingSession drawing, MapSession shown, JsonObject map, CellArea visible)
   {
      Dictionary<Cell, JsonObject> chunks = MapCells.chunk_index(map);
      List<(Cell cell, JsonObject? chunk, long? attributes)> cells = visible.cells().Select(cell =>
      {
         JsonObject? chunk = chunks.GetValueOrDefault(MapCells.chunk_of(cell));
         return (cell, chunk, MapCells.attribute_in(chunk, cell));
      }).ToList();

      drawing.FillRectangle(rect_of(visible), ViewColors.parse(map.text("backdrop")));

      using (CanvasSpriteBatch batch = drawing.CreateSpriteBatch(
                CanvasSpriteSortMode.None, CanvasImageInterpolation.NearestNeighbor,
                CanvasSpriteOptions.ClampToSourceRect))
      {
         CanvasBitmap sheet = texture.get(drawing, shown.atlas);
         MapBorder border = MapBorder.of(map);

         // Back to front; a cell's tiles never reach another cell, so whole layers can follow each other.
         foreach (int layer in MapLayers.draw_order(map).Where(shown.is_shown))
         {
            Vector4 tint = opacity(shown.is_faded(layer) ? FADED_OPACITY : 1);

            foreach ((Cell cell, JsonObject? chunk, long? attributes) in cells)
            {
               int? tile = attributes is null
                  ? border.patterns[layer][border.position_at(cell.x, cell.y)]
                  : MapCells.tile_in(chunk, layer, cell);

               if (tile is not null)
               {
                  Rect source = AtlasTexture.source(shown.atlas, shown.name_of(tile));
                  batch.DrawFromSpriteSheet(sheet, rect_of(single(cell)), source,
                                            attributes is null ? Vector4.One : tint);
               }
            }
         }
      }

      Func<Cell, long, CellMark?>? mark = shown.overlay?.prepare(shown);

      foreach ((Cell cell, _, long? attributes) in cells)
      {
         if (attributes is not long value)
         {
            drawing.FillRectangle(rect_of(single(cell)), ViewColors.BORDER_SHADE);
         }
         else if (mark is not null)
         {
            draw_mark(drawing, rect_of(single(cell)), mark(cell, value));
         }
         else if (shown.attributes_shown)
         {
            draw_attribute(drawing, shown, rect_of(single(cell)), value);
         }
      }

      draw_lines(drawing, visible);
      draw_stroke(drawing, shown);
   }

   /// <summary>A tint that only changes opacity (colors are premultiplied).</summary>
   private static Vector4 opacity(float value) => new(value);

   private void draw_attribute(CanvasDrawingSession drawing, MapSession shown, Rect target, long cell)
   {
      long value = AttributeCell.get(cell, shown.field);
      bool encounters = AttributeCell.get(cell, AttributeField.Encounter) != 0;

      if (shown.field == AttributeField.Collision && value != 0)
      {
         drawing.FillRectangle(target, ViewColors.BLOCKED);
      }
      else if (shown.field is AttributeField.Encounter or AttributeField.Slot && encounters)
      {
         drawing.FillRectangle(target, ViewColors.ENCOUNTER);
      }
      else if (shown.field == AttributeField.Behavior && value != 0)
      {
         drawing.FillRectangle(target, ViewColors.BEHAVIORS[(value - 1) % ViewColors.BEHAVIORS.Length]);
      }

      draw_text(drawing, target, shown.attribute_text(cell));
   }

   /// <summary>Draws what an overlay shows on a cell.</summary>
   private void draw_mark(CanvasDrawingSession drawing, Rect target, CellMark? mark)
   {
      if (mark?.color is { } color)
      {
         drawing.FillRectangle(target, Color.FromArgb(color.a, color.r, color.g, color.b));
      }

      draw_text(drawing, target, mark?.text);
   }

   private void draw_text(CanvasDrawingSession drawing, Rect target, string? text)
   {
      if (text is not null)
      {
         Vector2 at = new((float)target.X + TEXT_INSET, (float)target.Y);
         drawing.DrawText(text, at + Vector2.One, ViewColors.TEXT_SHADE, text_format);
         drawing.DrawText(text, at, ViewColors.TEXT, text_format);
      }
   }

   private void draw_lines(CanvasDrawingSession drawing, CellArea visible)
   {
      Rect rect = rect_of(visible);
      bool cell_lines = grid_shown && cell_size >= SMALLEST_GRID_CELL;

      // The far edge of the last cell gets a line too.
      for (int x = visible.x; x <= visible.x + visible.w; x++)
      {
         bool is_chunk = (x & MapFormat.CHUNK_MASK) == 0;
         float at = (float)((x - area.x) * cell_size);

         if (is_chunk || cell_lines)
         {
            drawing.DrawLine(at, (float)rect.Top, at, (float)rect.Bottom,
                             is_chunk ? ViewColors.CHUNK_LINE : ViewColors.GRID);
         }
      }

      for (int y = visible.y; y <= visible.y + visible.h; y++)
      {
         bool is_chunk = (y & MapFormat.CHUNK_MASK) == 0;
         float at = (float)((y - area.y) * cell_size);

         if (is_chunk || cell_lines)
         {
            drawing.DrawLine((float)rect.Left, at, (float)rect.Right, at,
                             is_chunk ? ViewColors.CHUNK_LINE : ViewColors.GRID);
         }
      }
   }

   private void draw_stroke(CanvasDrawingSession drawing, MapSession shown)
   {
      if (stroke is not null && is_picking)
      {
         drawing.DrawRectangle(rect_of(stroke.area), ViewColors.PICK_AREA, FRAME_WIDTH, dashed);
         return;
      }

      if (stroke is not null)
      {
         foreach (Cell cell in shown.footprint(stroke.cells))
         {
            drawing.FillRectangle(rect_of(single(cell)), ViewColors.STROKE_SHADE);
         }

         return;
      }

      if (hover is not Cell under)
      {
         return;
      }

      if (shown.active_stamp is Stamp stamp)
      {
         // What a click would put down, see-through.
         CellArea covered = hover_area(under);

         foreach (Cell cell in covered.cells())
         {
            if (stamp.at(under, cell) is string name)
            {
               drawing.DrawImage(texture.get(drawing, shown.atlas), rect_of(single(cell)),
                                 AtlasTexture.source(shown.atlas, name), STAMP_OPACITY,
                                 CanvasImageInterpolation.NearestNeighbor);
            }
         }
      }

      drawing.DrawRectangle(rect_of(hover_area(under)), ViewColors.HOVER, FRAME_WIDTH);
   }
}
