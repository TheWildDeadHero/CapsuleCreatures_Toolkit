namespace Agate.Painting;

/// <summary>Shares out a line of a window among the controls in it.</summary>
public static class LineLayout
{
   /// <summary>What a control that takes the free space gets even where there is none.</summary>
   public const int LEAST_SHARE = 40;

   /// <summary>Lengths of the entries of a row or column.</summary>
   /// <param name="entries">What each needs, and its share of the free space (0: only what it needs).</param>
   /// <param name="room">The length to fill.</param>
   /// <param name="spacing">Space between two entries.</param>
   /// <param name="least">What an entry with a share gets before the others give way.</param>
   public static int[] share(IReadOnlyList<(int wanted, double weight)> entries, int room, int spacing,
                             int least = LEAST_SHARE)
   {
      double weights = entries.Sum(e => e.weight);
      int sharing = entries.Count(e => e.weight > 0);
      int needed = entries.Where(e => e.weight <= 0).Sum(e => e.wanted);
      int free = Math.Max(0, room - spacing * Math.Max(0, entries.Count - 1));

      // Too little room: those with a length of their own give way, each in proportion to its length.
      int left_for_fixed = Math.Max(0, free - sharing * least);
      double shrink = sharing > 0 && needed > left_for_fixed ? (double)left_for_fixed / needed : 1;
      int[] lengths = new int[entries.Count];

      for (int i = 0; i < lengths.Length; i++)
      {
         lengths[i] = entries[i].weight > 0 ? 0 : (int)(entries[i].wanted * shrink);
      }

      int rest = Math.Max(0, free - lengths.Sum());
      double weights_left = weights;

      // Each takes its part of what is left, so no pixel is lost to rounding.
      for (int i = 0; i < lengths.Length; i++)
      {
         if (entries[i].weight > 0)
         {
            lengths[i] = (int)Math.Round(rest * entries[i].weight / weights_left);
            rest -= lengths[i];
            weights_left -= entries[i].weight;
         }
      }

      return lengths;
   }

   /// <summary>Breaks a row into lines.</summary>
   /// <param name="widths">The entries' widths.</param>
   /// <param name="room">The width of a line.</param>
   /// <param name="spacing">Space between two entries.</param>
   /// <returns>Each line's entries, by position.</returns>
   public static List<List<int>> wrap(IReadOnlyList<int> widths, int room, int spacing)
   {
      List<List<int>> lines = [];
      int used = 0;

      for (int i = 0; i < widths.Count; i++)
      {
         if (lines.Count == 0 || used + spacing + widths[i] > room)
         {
            lines.Add([i]);
            used = widths[i];
            continue;
         }

         lines[^1].Add(i);
         used += spacing + widths[i];
      }

      return lines;
   }
}
