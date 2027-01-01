using Agate.App.Controls;
using Agate.Painting;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Agate.App.Maps;

/// <summary>
/// The border pattern: every shown layer is drawn, the current one is painted. The tools work as on the map; the right
/// button picks.
/// </summary>
internal sealed class BorderView(Element parent) : PaintedView(parent)
{
   private const int LARGEST_CELL = 32;

   private readonly List<Cell> drag = [];
   private MapSession? session;
   private MapViewport view = new(new CellArea(0, 0, 1, 1), LARGEST_CELL);

   /// <summary>Shows a session's border, or nothing.</summary>
   public void show(MapSession? shown)
   {
      session = shown;
      CellArea area = session?.map is JsonObject map ? MapBorder.of(map).area : new CellArea(0, 0, 1, 1);
      (int w, int h) = inner_size;
      view = new MapViewport(area, Math.Clamp(Math.Min(w / area.w, h / area.h), 1, LARGEST_CELL));
      invalidate();
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h) => show(session);

   /// <inheritdoc/>
   protected override IReadOnlyList<PixelLabel> paint(PixelSurface surface)
   {
      MapPainter.draw_border(surface, session, view, drag);
      return [];
   }

   /// <inheritdoc/>
   protected override void on_press(int x, int y, bool is_right)
   {
      if (cell_at(x, y) is not Cell cell || session is not { } shown)
      {
         return;
      }

      if (is_right || shown.tool == MapTool.Pick)
      {
         shown.pick_border(cell);
      }
      else if (shown.tool == MapTool.Fill)
      {
         shown.paint_border(view.area.cells().ToList());
      }
      else
      {
         drag.Clear();
         drag.Add(cell);
         hold_mouse();
         invalidate();
      }
   }

   /// <inheritdoc/>
   protected override void on_move(int x, int y)
   {
      if (drag.Count > 0 && cell_at(x, y) is Cell cell && !drag.Contains(cell))
      {
         drag.Add(cell);
         invalidate();
      }
   }

   /// <inheritdoc/>
   protected override void on_release()
   {
      List<Cell> cells = [.. drag];
      on_drag_lost();

      if (cells.Count > 0)
      {
         session?.paint_border(cells);
      }
   }

   /// <inheritdoc/>
   protected override void on_drag_lost()
   {
      drag.Clear();
      invalidate();
   }

   private Cell? cell_at(int x, int y)
   {
      Cell cell = view.cell_at(x, y);
      return session?.map is not null && view.area.contains(cell) ? cell : null;
   }
}
