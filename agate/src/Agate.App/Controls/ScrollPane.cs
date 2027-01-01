using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>A window that scrolls the controls in it, which are all in <see cref="inside"/>.</summary>
internal sealed unsafe class ScrollPane : ScrollingWindow
{
   private readonly bool is_wide;
   private Func<int, (int w, int h)>? measure;

   /// <summary>Creates the pane.</summary>
   /// <param name="parent">The window it is in.</param>
   /// <param name="is_wide">Whether what is inside may be wider than the pane.</param>
   public ScrollPane(Element parent, bool is_wide = false) : base(parent)
   {
      this.is_wide = is_wide;
      inside = new Holder(this);
   }

   /// <summary>The height of a scroll bar that lies along the lower edge.</summary>
   public static int bar_height => Win32.GetSystemMetrics(SystemCode.SCROLL_BAR_HEIGHT);

   /// <summary>The window the controls are made in.</summary>
   public Holder inside { get; }

   /// <inheritdoc/>
   protected override bool scrolls_across => is_wide;

   /// <summary>Sets how the inside is laid out.</summary>
   /// <param name="size_for">The size it wants in a pane of a width.</param>
   /// <param name="arrange_inside">Places the controls in it.</param>
   public void fill(Func<int, (int w, int h)> size_for, Action<PixelRect> arrange_inside)
   {
      measure = size_for;
      inside.arranger = arrange_inside;
   }

   /// <summary>Lays everything out again: what is inside may need more or less room.</summary>
   public void rearrange()
   {
      int before = moves;
      (int w, int h) = inner_size;
      arrange(w, h);
      inside.arrange_now();
      redraw_moved(before);
   }

   /// <summary>Scrolls sideways until a stretch is seen that isn't: to its middle if it fits, else to its start.
   /// </summary>
   public void show_across(int left, int width)
   {
      int room = inner_size.w;

      if (left + width > room)
      {
         scroll_to(width > room ? left : left + width / 2 - room / 2, offset.y);
      }
   }

   /// <summary>Scrolls every pane around a control so that the control is seen.</summary>
   public static void reveal(nint control)
   {
      for (nint at = Win32.GetParent(control); at != 0; at = Win32.GetParent(at))
      {
         (find(at) as ScrollPane)?.show_control(control);
      }
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      if (measure is null || is_arranging)
      {
         return;
      }

      const int ROUNDS = 3;
      int before = moves;
      is_arranging = true;

      // The scroll bar takes some of the width, which may make the inside higher.
      for (int round = 0; round < ROUNDS; round++)
      {
         (int w, int h) room = inner_size;
         (int w, int h) wanted = measure(room.w);
         set_drawing(Math.Max(room.w, wanted.w), Math.Max(room.h, wanted.h), offset.x, offset.y);

         if (inner_size == room)
         {
            break;
         }
      }

      is_arranging = false;
      on_scrolled();
      redraw_moved(before);
   }

   /// <inheritdoc/>
   protected override void on_scrolled()
   {
      if (!is_arranging)
      {
         inside.place(new PixelRect(-offset.x, -offset.y, drawing_size.w, drawing_size.h));
      }
   }

   private bool is_arranging;

   private void show_control(nint control)
   {
      Win32.GetWindowRect(control, out Rect rect);
      Point top = new() { x = rect.left, y = rect.top };
      Win32.ScreenToClient(handle, ref top);
      int bottom = top.y + rect.bottom - rect.top;
      int below = bottom + Metrics.SPACING - inner_size.h;

      if (below > 0)
      {
         scroll_to(offset.x, offset.y + Math.Min(below, top.y - Metrics.SPACING));
      }
      else if (top.y < Metrics.SPACING)
      {
         scroll_to(offset.x, offset.y + top.y - Metrics.SPACING);
      }
   }

   /// <summary>The window that moves behind the pane.</summary>
   internal sealed class Holder(Element parent) : Window(parent)
   {
      /// <summary>Places the controls.</summary>
      public Action<PixelRect>? arranger { get; set; }

      /// <summary>Places the controls again.</summary>
      public void arrange_now()
      {
         (int w, int h) = inner_size;
         arrange(w, h);
      }

      /// <inheritdoc/>
      protected override void arrange(int w, int h) => arranger?.Invoke(new PixelRect(0, 0, w, h));
   }
}
