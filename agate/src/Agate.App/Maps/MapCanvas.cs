using Agate.App.Controls;
using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Drawing;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Agate.App.Maps;

/// <summary>
/// Draws the edited map and turns the mouse into tool strokes. Only the visible part is drawn, and moving the mouse
/// repaints only the cells it touches. The scroll bars always work, also during a stroke.
/// </summary>
internal sealed class MapCanvas : PaintedView
{
   /// <summary>Zoom steps, in percent: 100 is one screen pixel per map pixel. Every step gives whole pixels.</summary>
   public static readonly int[] ZOOM_LEVELS = [50, 100, 150, 200, 300, 400, 600];

   /// <summary>Zoom a map opens at.</summary>
   public const int DEFAULT_ZOOM = 200;

   private const int PERCENT = 100;

   /// <summary>Unpainted cells shown around the map, on each side.</summary>
   private const int MARGIN = 4;

   /// <summary>Cells shown of a map without chunks, on each side.</summary>
   private const int EMPTY_SIZE = 16;

   private MapSession? session;
   private MapViewport view = new(new CellArea(0, 0, EMPTY_SIZE, EMPTY_SIZE), cell_size_at(DEFAULT_ZOOM));
   private string? shown_map;
   private int zoom_percent = DEFAULT_ZOOM;
   private bool grid_shown = true;
   private MapPointer pointer;

   /// <summary>Creates the view.</summary>
   public MapCanvas(Element parent) : base(parent, WindowStyle.SCROLL_ACROSS | WindowStyle.SCROLL_DOWN)
   {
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
         (int w, int h) = inner_size;
         int middle_x = (offset.x + w / 2) * value / zoom_percent;
         int middle_y = (offset.y + h / 2) * value / zoom_percent;
         zoom_percent = value;
         view = view with { cell_size = cell_size_at(value) };
         set_drawing(view.width, view.height, middle_x - w / 2, middle_y - h / 2);
      }
   }

   /// <summary>Whether lines are drawn between the cells.</summary>
   public bool is_grid_shown
   {
      get => grid_shown;
      set
      {
         grid_shown = value;
         invalidate();
      }
   }

   /// <inheritdoc/>
   protected override int scroll_step => view.cell_size;

   /// <summary>Shows a session's map, or nothing.</summary>
   public void show(MapSession? shown)
   {
      session = shown;
      CellArea old = view.area;
      CellArea? bounds = session?.map is JsonObject map ? MapCells.bounds(map) : null;
      CellArea area = bounds is CellArea b
         ? new CellArea(b.x - MARGIN, b.y - MARGIN, b.w + MARGIN + MARGIN, b.h + MARGIN + MARGIN)
         : new CellArea(0, 0, EMPTY_SIZE, EMPTY_SIZE);
      view = view with { area = area };

      // A chunk added left of or above the view must not move the map under the mouse.
      bool is_same = shown_map == session?.map_name;
      shown_map = session?.map_name;
      set_drawing(view.width, view.height, offset.x + (is_same ? (old.x - area.x) * view.cell_size : 0),
                  offset.y + (is_same ? (old.y - area.y) * view.cell_size : 0));
   }

   /// <summary>Draws again what the mouse would paint.</summary>
   public void refresh_hover() => invalidate();

   /// <inheritdoc/>
   protected override IReadOnlyList<PixelLabel> paint(PixelSurface surface)
   {
      return MapPainter.draw_map(surface, session, view, grid_shown, pointer);
   }

   /// <inheritdoc/>
   protected override void on_press(int x, int y, bool is_right)
   {
      if (session?.map is null || pointer.stroke is not null)
      {
         return;
      }

      Cell cell = view.cell_at(x, y);

      StrokeShape shape = session.stroke_shape(is_shift_held);

      if (!is_right && shape == StrokeShape.Click)
      {
         session.apply(new[] { cell });
         return;
      }

      pointer = pointer with
      {
         stroke = new MapStroke(cell, is_right || shape == StrokeShape.Rectangle), is_picking = is_right,
      };
      hold_mouse();
      invalidate();
   }

   /// <inheritdoc/>
   protected override void on_move(int x, int y)
   {
      Cell cell = view.cell_at(x, y);

      if (cell == pointer.hover)
      {
         return;
      }

      set_hover(cell);

      if (pointer.stroke is MapStroke stroke)
      {
         stroke.extend(cell);
         invalidate();
      }
   }

   /// <inheritdoc/>
   protected override void on_release()
   {
      if (pointer.stroke is not MapStroke done || session is null)
      {
         return;
      }

      bool is_picking = pointer.is_picking;
      on_drag_lost();

      if (is_picking)
      {
         session.pick(done.area);
      }
      else
      {
         session.apply(done.cells);
      }
   }

   /// <inheritdoc/>
   protected override void on_drag_lost()
   {
      if (pointer.stroke is not null)
      {
         pointer = pointer with { stroke = null };
         invalidate();
      }
   }

   /// <inheritdoc/>
   protected override void on_leave() => set_hover(null);

   /// <inheritdoc/>
   protected override void on_zoom(int direction)
   {
      int index = Array.IndexOf(ZOOM_LEVELS, zoom_percent) + direction;

      if (index >= 0 && index < ZOOM_LEVELS.Length)
      {
         zoom = ZOOM_LEVELS[index];
         zoomed?.Invoke();
      }
   }

   private static int cell_size_at(int percent) => MetatileAtlas.METATILE * percent / PERCENT;

   private void set_hover(Cell? cell)
   {
      foreach (Cell changed in new[] { pointer.hover, cell }.OfType<Cell>())
      {
         invalidate_drawing(view.rect_of(MapPainter.hover_area(session, changed)));
      }

      pointer = pointer with { hover = cell };
      hovered?.Invoke(cell);
   }
}
