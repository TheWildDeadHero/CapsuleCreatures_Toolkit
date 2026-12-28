using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;
using Microsoft.Graphics.Canvas;
using Microsoft.Graphics.Canvas.UI.Xaml;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.Foundation;

namespace Jade.App.Maps;

/// <summary>
/// The border pattern: every shown layer is drawn, the current one is painted. The tools work as on the map; the right
/// button picks.
/// </summary>
internal sealed partial class BorderView : UserControl
{
   private const double CELL_SIZE = 32;

   private readonly CanvasControl canvas = new();
   private readonly AtlasTexture texture = new();
   private readonly List<Cell> drag = [];
   private MapSession? session;

   /// <summary>Creates the view.</summary>
   public BorderView()
   {
      Content = canvas;
      HorizontalAlignment = HorizontalAlignment.Left;
      canvas.ClearColor = ViewColors.BACKGROUND;
      canvas.Draw += draw;
      canvas.PointerPressed += press;
      canvas.PointerMoved += move;
      canvas.PointerReleased += release;
      canvas.PointerCaptureLost += (_, _) => drag.Clear();
   }

   /// <summary>Shows a session's border, or nothing.</summary>
   public void show(MapSession? shown)
   {
      session = shown;
      CellArea area = session?.map is JsonObject map ? MapBorder.of(map).area : new CellArea(0, 0, 1, 1);

      // One more unit for the grid's last line.
      canvas.Width = area.w * CELL_SIZE + 1;
      canvas.Height = area.h * CELL_SIZE + 1;
      canvas.Invalidate();
   }

   private Cell? cell_at(PointerRoutedEventArgs e)
   {
      Point point = e.GetCurrentPoint(canvas).Position;
      Cell cell = new((int)Math.Floor(point.X / CELL_SIZE), (int)Math.Floor(point.Y / CELL_SIZE));
      return session?.map is JsonObject map && MapBorder.of(map).area.contains(cell) ? cell : null;
   }

   private void press(object sender, PointerRoutedEventArgs e)
   {
      if (cell_at(e) is not Cell cell || session is not { map: JsonObject map } shown)
      {
         return;
      }

      PointerPointProperties buttons = e.GetCurrentPoint(canvas).Properties;

      if (buttons.IsRightButtonPressed || shown.tool == MapTool.Pick)
      {
         shown.pick_border(cell);
      }
      else if (shown.tool == MapTool.Fill)
      {
         shown.paint_border(MapBorder.of(map).area.cells().ToList());
      }
      else
      {
         drag.Clear();
         drag.Add(cell);
         canvas.CapturePointer(e.Pointer);
         canvas.Invalidate();
      }
   }

   private void move(object sender, PointerRoutedEventArgs e)
   {
      if (drag.Count > 0 && cell_at(e) is Cell cell && !drag.Contains(cell))
      {
         drag.Add(cell);
         canvas.Invalidate();
      }
   }

   private void release(object sender, PointerRoutedEventArgs e)
   {
      List<Cell> cells = [.. drag];
      drag.Clear();
      canvas.ReleasePointerCapture(e.Pointer);

      if (cells.Count > 0)
      {
         session?.paint_border(cells);
      }
   }

   private static Rect rect_of(Cell cell) => new(cell.x * CELL_SIZE, cell.y * CELL_SIZE, CELL_SIZE, CELL_SIZE);

   private void draw(CanvasControl sender, CanvasDrawEventArgs e)
   {
      if (session is not { map: JsonObject map } shown)
      {
         return;
      }

      CanvasDrawingSession drawing = e.DrawingSession;
      drawing.Antialiasing = CanvasAntialiasing.Aliased;
      drawing.Clear(ViewColors.parse(map.text("backdrop")));
      MapBorder border = MapBorder.of(map);
      CanvasBitmap sheet = texture.get(sender, shown.atlas);

      foreach (int layer in MapLayers.draw_order(map).Where(l => shown.is_shown(l) || l == shown.layer))
      {
         foreach (Cell cell in border.area.cells())
         {
            if (border.patterns[layer][cell.y * border.w + cell.x] is int tile)
            {
               drawing.DrawImage(sheet, rect_of(cell), AtlasTexture.source(shown.atlas, shown.name_of(tile)), 1,
                                 CanvasImageInterpolation.NearestNeighbor);
            }
         }
      }

      foreach (Cell cell in border.area.cells())
      {
         drawing.DrawRectangle(rect_of(cell), ViewColors.GRID);
      }

      foreach (Cell cell in drag)
      {
         drawing.FillRectangle(rect_of(cell), ViewColors.STROKE_SHADE);
      }
   }
}
