using Jade.Core.Worlds;

namespace Jade.Core.Editing;

/// <summary>
/// The cells of one mouse drag. Rectangles grow from where the drag began; every other tool collects the cells the
/// pointer crossed, with none skipped on a fast drag.
/// </summary>
public sealed class MapStroke
{
   private readonly List<Cell> path = [];
   private readonly HashSet<Cell> seen = [];
   private readonly bool is_rectangle;
   private readonly Cell start;
   private Cell last;

   /// <summary>Begins a drag.</summary>
   public MapStroke(Cell start, bool is_rectangle)
   {
      this.start = start;
      this.is_rectangle = is_rectangle;
      last = start;
      add(start);
   }

   /// <summary>The rectangle between the drag's ends.</summary>
   public CellArea area => CellArea.between(start, last);

   /// <summary>The cells, in the order a tool applies them.</summary>
   public IReadOnlyList<Cell> cells => is_rectangle ? area.cells().ToList() : path;

   /// <summary>Continues the drag to a cell.</summary>
   public void extend(Cell cell)
   {
      foreach (Cell crossed in line(last, cell))
      {
         add(crossed);
      }

      last = cell;
   }

   private void add(Cell cell)
   {
      if (seen.Add(cell))
      {
         path.Add(cell);
      }
   }

   /// <summary>The cells on a line between two cells, both ends included (Bresenham).</summary>
   public static IEnumerable<Cell> line(Cell from, Cell to)
   {
      int dx = Math.Abs(to.x - from.x);
      int dy = -Math.Abs(to.y - from.y);
      int step_x = Math.Sign(to.x - from.x);
      int step_y = Math.Sign(to.y - from.y);
      int error = dx + dy;
      Cell at = from;
      yield return at;

      while (at != to)
      {
         // Twice the error decides, so halves need no fractions.
         int doubled = error + error;

         if (doubled >= dy)
         {
            error += dy;
            at = at with { x = at.x + step_x };
         }

         if (doubled <= dx)
         {
            error += dx;
            at = at with { y = at.y + step_y };
         }

         yield return at;
      }
   }
}
