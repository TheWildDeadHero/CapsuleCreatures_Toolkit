using Agate.App.Controls;
using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Classic;

/// <summary>A pane with its title and a button that closes it, as at the side of Windows' file manager.</summary>
internal sealed unsafe class PaneCard : Window
{
   private const int CAPTION = 20;
   private const int BUTTON = 15;
   private const int TEXT_LEFT = 2;

   private readonly Tips tips;
   private readonly Action close;
   private Element? content;
   private string title = "";
   private bool is_over;
   private bool is_pressed;

   /// <summary>Creates it.</summary>
   /// <param name="parent">The window it is in.</param>
   /// <param name="tips">The tips of that window.</param>
   /// <param name="close">What the button does.</param>
   public PaneCard(Element parent, Tips tips, Action close) : base(parent)
   {
      this.tips = tips;
      this.close = close;
   }

   /// <summary>Sets the title and what is below it, which was created with the card as its parent.</summary>
   public void show(string wanted_title, Element wanted)
   {
      if (title != wanted_title)
      {
         title = wanted_title;
         Win32.InvalidateRect(handle, null, 1);
      }

      if (content != wanted)
      {
         content = wanted;
         (int w, int h) = inner_size;
         arrange(w, h);
      }
   }

   /// <inheritdoc/>
   public override void take_focus() => Win32.SetFocus(Win32.GetNextDlgTabItem(handle, 0, 0));

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      content?.place(new PixelRect(0, CAPTION, w, Math.Max(0, h - CAPTION)));
      Win32.InvalidateRect(handle, null, 1);
   }

   /// <inheritdoc/>
   protected override nint? on_message(uint message, nint w, nint l)
   {
      switch (message)
      {
         case WindowMessage.PAINT:
            paint();
            return 0;

         case WindowMessage.MOUSE_MOVE:
            watch_leaving();
            point_at(is_button(low(l), high(l)));
            return 0;

         case WindowMessage.MOUSE_LEAVE:
            point_at(false);
            return 0;

         case WindowMessage.LEFT_DOWN when is_button(low(l), high(l)):
            is_pressed = true;
            Win32.SetCapture(handle);
            invalidate(button_place);
            return 0;

         case WindowMessage.LEFT_UP when is_pressed:
            Win32.ReleaseCapture();

            if (is_button(low(l), high(l)))
            {
               close();
            }

            return 0;

         case WindowMessage.CAPTURE_CHANGED:
            is_pressed = false;
            invalidate(button_place);
            return 0;

         default:
            return null;
      }
   }

   private PixelRect button_place
   {
      get
      {
         int edge = (CAPTION - BUTTON) / 2;
         return new PixelRect(inner_size.w - BUTTON - 1, edge, BUTTON, BUTTON);
      }
   }

   private bool is_button(int x, int y) => !button_place.cut_to(new PixelRect(x, y, 1, 1)).is_empty;

   private void point_at(bool is_now_over)
   {
      if (is_over != is_now_over)
      {
         is_over = is_now_over;
         tips.set(handle, is_over ? "Close (View > Panes shows it again)" : null);
         invalidate(button_place);
      }
   }

   private void paint()
   {
      nint context = Win32.BeginPaint(handle, out PaintInfo request);
      PixelRect button = button_place;
      Rect place = to_rect(button);
      Win32.FillRect(context, place, Win32.GetSysColorBrush(SystemCode.COLOR_FACE));
      Rect text = new() { left = TEXT_LEFT, right = button.x - TEXT_LEFT, bottom = CAPTION };
      nint old_font = Win32.SelectObject(context, Fonts.get(FontKind.Plain));
      Win32.SetBkMode(context, SystemCode.TRANSPARENT);
      Win32.SetTextColor(context, Win32.GetSysColor(SystemCode.COLOR_TEXT));
      Win32.DrawTextW(context, title, -1, ref text, SystemCode.TEXT_ONE_LINE | SystemCode.TEXT_CENTER_ROW |
                                                    SystemCode.TEXT_NO_PREFIX | SystemCode.TEXT_DOTS);
      Win32.SelectObject(context, old_font);
      draw_cross(context, button);

      if (is_over || is_pressed)
      {
         Win32.DrawEdge(context, ref place, is_pressed ? SystemCode.EDGE_SUNKEN_THIN : SystemCode.EDGE_RAISED_THIN,
                        SystemCode.EDGE_ALL_ROUND);
      }

      Win32.EndPaint(handle, request);
   }

   private static void draw_cross(nint context, PixelRect button)
   {
      const int ARMS = 7;
      const int THICKNESS = 2;
      nint brush = Win32.GetSysColorBrush(SystemCode.COLOR_TEXT);
      int left = button.x + (button.w - ARMS - 1) / 2;
      int top = button.y + (button.h - ARMS) / 2;

      for (int i = 0; i < ARMS; i++)
      {
         Win32.FillRect(context, to_rect(new PixelRect(left + i, top + i, THICKNESS, 1)), brush);
         Win32.FillRect(context, to_rect(new PixelRect(left + ARMS - 1 - i, top + i, THICKNESS, 1)), brush);
      }
   }

   private static Rect to_rect(PixelRect at) => new() { left = at.x, top = at.y, right = at.right, bottom = at.bottom };
}
