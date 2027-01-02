namespace Agate.Painting;

/// <summary>Where a pane stands beside what is in the middle.</summary>
public enum DockSide
{
   /// <summary>Left of it.</summary>
   Left,

   /// <summary>Right of it.</summary>
   Right,

   /// <summary>Below it, as wide as everything above.</summary>
   Bottom,
}

/// <summary>A pane to place.</summary>
/// <param name="side">Where it stands.</param>
/// <param name="size">The width it wants; at the bottom, the height.</param>
/// <param name="is_below">Whether it stands below the pane before it, in the same column.</param>
/// <param name="height">The height it wants in a column that others share. The last one there gets what is left.
/// </param>
public readonly record struct DockPane(DockSide side, int size, bool is_below = false, int height = 0);

/// <summary>A boundary the user drags to resize a pane.</summary>
/// <param name="place">Where it is.</param>
/// <param name="pane">The position of the pane it resizes.</param>
/// <param name="is_upright">Whether it is dragged sideways.</param>
/// <param name="direction">1 where the pane grows to the right or downwards, else -1.</param>
/// <param name="is_height">Whether it changes the height in a shared column.</param>
public readonly record struct DockBoundary(PixelRect place, int pane, bool is_upright, int direction, bool is_height);

/// <summary>Places panes around what is in the middle of a window.</summary>
/// <param name="main">What is left in the middle.</param>
/// <param name="panes">Each pane's place.</param>
/// <param name="boundaries">What is between them.</param>
public sealed record DockLayout(PixelRect main, IReadOnlyList<PixelRect> panes, IReadOnlyList<DockBoundary> boundaries)
{
   /// <summary>The part of the width, and of the height, that panes take at most.</summary>
   private const double MOST_WIDTH = .6;
   private const double MOST_HEIGHT = .6;

   /// <summary>The smallest size a pane is given, where there is room at all.</summary>
   public const int LEAST_SIZE = 60;

   /// <summary>Places the panes.</summary>
   /// <param name="w">The window's width.</param>
   /// <param name="h">The window's height.</param>
   /// <param name="wanted">The panes: those on the left from the outside in, those on the right from the inside out.
   /// </param>
   /// <param name="spacing">The space between two of them.</param>
   public static DockLayout of(int w, int h, IReadOnlyList<DockPane> wanted, int spacing)
   {
      PixelRect[] places = new PixelRect[wanted.Count];
      List<DockBoundary> boundaries = [];
      PixelRect main = new(0, 0, w, h);

      foreach (int i in positions(wanted, DockSide.Bottom).Reverse())
      {
         int height = Math.Min(wanted[i].size, (int)(h * MOST_HEIGHT));
         places[i] = new PixelRect(0, main.bottom - height, w, height);
         main = main with { h = Math.Max(0, main.h - height - spacing) };
         boundaries.Add(new DockBoundary(new PixelRect(0, places[i].y - spacing, w, spacing), i, false, -1, false));
      }

      List<List<int>> left = columns(wanted, DockSide.Left);
      List<List<int>> right = columns(wanted, DockSide.Right);
      int asked = left.Concat(right).Sum(column => wanted[column[0]].size);

      // Where the window is narrow, all give way alike.
      double scale = Math.Min(1, w * MOST_WIDTH / Math.Max(1, asked));

      foreach (List<int> column in left)
      {
         int width = (int)(wanted[column[0]].size * scale);
         PixelRect place = main with { w = width };
         main = main with { x = place.right + spacing, w = Math.Max(0, main.w - width - spacing) };
         boundaries.Add(new DockBoundary(place with { x = place.right, w = spacing }, column[0], true, 1, false));
         place_column(column, place, wanted, spacing, places, boundaries);
      }

      foreach (List<int> column in Enumerable.Reverse(right))
      {
         int width = (int)(wanted[column[0]].size * scale);
         PixelRect place = main with { x = main.right - width, w = width };
         main = main with { w = Math.Max(0, main.w - width - spacing) };
         boundaries.Add(new DockBoundary(place with { x = place.x - spacing, w = spacing }, column[0], true, -1,
                                         false));
         place_column(column, place, wanted, spacing, places, boundaries);
      }

      return new DockLayout(main, places, boundaries);
   }

   private static IEnumerable<int> positions(IReadOnlyList<DockPane> panes, DockSide side)
   {
      return Enumerable.Range(0, panes.Count).Where(i => panes[i].side == side);
   }

   /// <summary>The panes of a side, those below each other together.</summary>
   private static List<List<int>> columns(IReadOnlyList<DockPane> panes, DockSide side)
   {
      List<List<int>> found = [];

      foreach (int i in positions(panes, side))
      {
         if (panes[i].is_below && found.Count > 0)
         {
            found[^1].Add(i);
         }
         else
         {
            found.Add([i]);
         }
      }

      return found;
   }

   private static void place_column(List<int> column, PixelRect place, IReadOnlyList<DockPane> wanted, int spacing,
                                    PixelRect[] places, List<DockBoundary> boundaries)
   {
      foreach (int i in column[..^1])
      {
         int height = Math.Min(wanted[i].height, (int)(place.h * MOST_HEIGHT));
         places[i] = place with { h = height };
         int used = Math.Min(place.h, height + spacing);
         place = place with { y = place.y + used, h = place.h - used };
         boundaries.Add(new DockBoundary(place with { y = places[i].bottom, h = spacing }, i, false, 1, true));
      }

      places[column[^1]] = place;
   }
}
