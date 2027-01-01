using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>A window that shows a part of something larger, with scroll bars.</summary>
internal abstract unsafe class ScrollingWindow : Window
{
   /// <summary>Lines the wheel scrolls per notch.</summary>
   private const int LINES_PER_NOTCH = 3;

   /// <summary>True while the scroll bars are being set: when one comes or goes, the view gets a new size.</summary>
   private bool sets_bars;

   /// <summary>Creates the window.</summary>
   protected ScrollingWindow(Element parent, uint style = 0) : base(parent, style)
   {
   }

   /// <summary>The place of the whole at the window's left and top edge.</summary>
   public (int x, int y) offset { get; private set; }

   /// <summary>Size of the whole.</summary>
   protected (int w, int h) drawing_size { get; private set; }

   /// <summary>Whether it scrolls sideways too.</summary>
   protected virtual bool scrolls_across => true;

   /// <summary>Pixels one click on a scroll bar's arrow moves.</summary>
   protected virtual int scroll_step => Metrics.ROW;

   /// <summary>Sets the size of the whole, and the place scrolled to as far as the whole reaches.</summary>
   protected void set_drawing(int w, int h, int x, int y)
   {
      const int ROUNDS = 2;
      drawing_size = (w, h);
      sets_bars = true;

      // A bar that comes or goes changes the room for the other one, so both are set again.
      for (int round = 0; round < ROUNDS; round++)
      {
         if (scrolls_across)
         {
            set_bar(ScrollCode.ACROSS, w, x);
         }

         set_bar(ScrollCode.DOWN, h, y);
      }

      sets_bars = false;

      // The system cut the positions to what the bars can reach.
      offset = (scrolls_across ? position_of(ScrollCode.ACROSS) : 0, position_of(ScrollCode.DOWN));
      on_scrolled();
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      if (!sets_bars)
      {
         set_drawing(drawing_size.w, drawing_size.h, offset.x, offset.y);
      }
   }

   /// <summary>Shows the part scrolled to.</summary>
   protected virtual void on_scrolled() => invalidate();

   /// <inheritdoc/>
   protected override nint? on_message(uint message, nint w, nint l)
   {
      switch (message)
      {
         case WindowMessage.MOUSE_WHEEL when drawing_size.h > inner_size.h:
            scroll_to(offset.x, offset.y - high(w) * LINES_PER_NOTCH * scroll_step / InputCode.WHEEL_NOTCH);
            return 0;

         case WindowMessage.SCROLL_ACROSS:
            scroll_to(target_of(ScrollCode.ACROSS, low(w), offset.x, inner_size.w), offset.y);
            return 0;

         case WindowMessage.SCROLL_DOWN:
            scroll_to(offset.x, target_of(ScrollCode.DOWN, low(w), offset.y, inner_size.h));
            return 0;

         default:
            return base.on_message(message, w, l);
      }
   }

   /// <summary>Scrolls to a place.</summary>
   protected void scroll_to(int x, int y)
   {
      set_drawing(drawing_size.w, drawing_size.h, x, y);

      // At once, so the drawing follows the bar while it is dragged.
      Win32.UpdateWindow(handle);
   }

   private int target_of(int bar, int code, int position, int page)
   {
      return code switch
      {
         ScrollCode.LINE_BACK => position - scroll_step,
         ScrollCode.LINE_ON => position + scroll_step,
         ScrollCode.PAGE_BACK => position - page,
         ScrollCode.PAGE_ON => position + page,
         ScrollCode.THUMB or ScrollCode.THUMB_MOVING => bar_info(bar).track_position,
         ScrollCode.FIRST => 0,
         ScrollCode.LAST => int.MaxValue / 2,
         _ => position,
      };
   }

   private void set_bar(int bar, int length, int position)
   {
      (int w, int h) = inner_size;
      ScrollInfo info = new()
      {
         size = (uint)sizeof(ScrollInfo),
         mask = ScrollCode.MASK_RANGE | ScrollCode.MASK_PAGE | ScrollCode.MASK_POSITION,
         highest = Math.Max(0, length - 1),
         page = (uint)(bar == ScrollCode.ACROSS ? w : h),
         position = Math.Max(0, position),
      };

      Win32.SetScrollInfo(handle, bar, info, 1);
   }

   private int position_of(int bar) => bar_info(bar).position;

   private ScrollInfo bar_info(int bar)
   {
      ScrollInfo info = new()
      {
         size = (uint)sizeof(ScrollInfo),
         mask = ScrollCode.MASK_POSITION | ScrollCode.MASK_TRACK,
      };
      Win32.GetScrollInfo(handle, bar, ref info);
      return info;
   }
}
