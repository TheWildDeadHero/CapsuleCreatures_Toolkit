using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>
/// A titled frame around controls, behind which it goes. The system's own frame leaves the space inside it unpainted,
/// so this one is drawn here.
/// </summary>
internal sealed class GroupBox(Element parent) : Window(parent, WindowStyle.CLIP_SIBLINGS)
{
   /// <summary>Space its title and its edges take.</summary>
   public const int TOP = 18;
   public const int EDGE = 8;

   private string shown = "";

   /// <summary>Shows a title.</summary>
   public void show(string title)
   {
      if (shown != title)
      {
         shown = title;
         redraw();
      }
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h) => redraw();

   /// <inheritdoc/>
   protected override nint? on_message(uint message, nint w, nint l)
   {
      if (message != WindowMessage.PAINT)
      {
         return null;
      }

      nint context = Win32.BeginPaint(handle, out PaintInfo request);
      draw(context);
      Win32.EndPaint(handle, request);
      return 0;
   }

   private unsafe void redraw() => Win32.InvalidateRect(handle, null, 1);

   private void draw(nint context)
   {
      const int TITLE_LEFT = 8;
      const int GAP = 3;
      (int w, int h) = inner_size;
      (int w, int h) title = Fonts.measure(shown);
      Rect frame = new() { top = title.h / 2, right = w, bottom = h };
      Win32.DrawEdge(context, ref frame, SystemCode.EDGE_ETCHED, SystemCode.EDGE_ALL_ROUND);

      // The title lies on the frame's upper line.
      int right = Math.Min(w - TITLE_LEFT, TITLE_LEFT + GAP + title.w + GAP);
      Rect place = new() { left = TITLE_LEFT, right = right, bottom = title.h };
      Win32.FillRect(context, place, Win32.GetSysColorBrush(SystemCode.COLOR_FACE));
      place.left += GAP;
      nint old_font = Win32.SelectObject(context, Fonts.get(FontKind.Plain));
      Win32.SetBkMode(context, SystemCode.TRANSPARENT);
      Win32.SetTextColor(context, Win32.GetSysColor(SystemCode.COLOR_TEXT));
      Win32.DrawTextW(context, shown, -1, ref place, SystemCode.TEXT_ONE_LINE | SystemCode.TEXT_NO_PREFIX |
                                                       SystemCode.TEXT_DOTS);
      Win32.SelectObject(context, old_font);
   }
}
