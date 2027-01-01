using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>The distances every page uses, in pixels, and short ways to share out a rectangle.</summary>
internal static class Metrics
{
   /// <summary>Space around a pane.</summary>
   public const int MARGIN = 8;

   /// <summary>Space between controls.</summary>
   public const int SPACING = 6;

   /// <summary>Height of a button, a box or a list that is closed.</summary>
   public const int ROW = 23;

   /// <summary>Height of a line of text.</summary>
   public const int LINE = 16;

   /// <summary>Space above a text that stands beside a box, so both are level.</summary>
   public const int TEXT_DROP = 4;

   /// <summary>Takes a row off the top.</summary>
   public static PixelRect take_top(ref PixelRect space, int h = ROW)
   {
      PixelRect taken = space with { h = h };
      int used = Math.Min(space.h, h + SPACING);
      space = space with { y = space.y + used, h = space.h - used };
      return taken;
   }

   /// <summary>Takes a row off the bottom.</summary>
   public static PixelRect take_bottom(ref PixelRect space, int h = ROW)
   {
      PixelRect taken = space with { y = space.bottom - h, h = h };
      space = space with { h = Math.Max(0, space.h - h - SPACING) };
      return taken;
   }

   /// <summary>Takes a column off the left.</summary>
   public static PixelRect take_left(ref PixelRect space, int w)
   {
      PixelRect taken = space with { w = w };
      int used = Math.Min(space.w, w + SPACING);
      space = space with { x = space.x + used, w = space.w - used };
      return taken;
   }

   /// <summary>Places a text beside a box, and the box in the rest of the row.</summary>
   public static PixelRect take_label(ref PixelRect row, Label label, int w)
   {
      PixelRect at = take_left(ref row, w);
      label.place(new PixelRect(at.x, at.y + TEXT_DROP, at.w, at.h - TEXT_DROP));
      return row;
   }
}
