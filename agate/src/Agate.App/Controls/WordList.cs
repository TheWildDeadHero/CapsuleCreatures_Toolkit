using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>Words offered beside the cursor of an editor, which keeps the keyboard and passes keys on.</summary>
internal sealed class WordList : Window
{
   private const int WIDTH = 240;
   private const int MOST_ROWS = 14;
   private const int TEXT_INSET = 4;
   private const int LINES_PER_NOTCH = 3;

   /// <summary>The thickness of the frame.</summary>
   private const int FRAME = 1;

   private IReadOnlyList<string> words = [];
   private Action<string>? choose;
   private int selected;
   private int first;

   /// <summary>Creates the hidden list.</summary>
   /// <param name="owner">The window of the editor.</param>
   public WordList(Window owner) : base(owner, "", WindowStyle.POPUP,
                                        WindowStyle.EX_TOPMOST | WindowStyle.EX_NO_ACTIVATE | WindowStyle.EX_TOOL,
                                        default)
   {
      // It lies over the window, not inside it, so it does not go with it by itself.
      owner.ending += destroy;
   }

   /// <summary>The list on the screen, or null.</summary>
   public static WordList? open_list { get; private set; }

   private static int row_height => Fonts.measure("", FontKind.Mono).h + 1;

   private int rows => Math.Min(words.Count, MOST_ROWS);

   /// <summary>Shows words.</summary>
   /// <param name="offered">The words.</param>
   /// <param name="line">The top of the cursor's line, on the screen.</param>
   /// <param name="line_height">The height of that line.</param>
   /// <param name="take">Called with the word chosen.</param>
   public void show(IReadOnlyList<string> offered, Point line, int line_height, Action<string> take)
   {
      (words, choose, selected, first) = (offered, take, 0, 0);
      int h = rows * row_height + FRAME + FRAME;
      PixelRect screen = Screen.work_area;
      bool fits_below = line.y + line_height + h <= screen.bottom;
      int x = Math.Clamp(line.x, screen.x, Math.Max(screen.x, screen.right - WIDTH));
      open_list = this;
      Win32.SetWindowPos(handle, 0, x, fits_below ? line.y + line_height : line.y - h, WIDTH, h,
                         SystemCode.KEEP_INACTIVE | SystemCode.KEEP_ORDER | SystemCode.SHOWS);
      invalidate();
   }

   /// <summary>Takes the words off the screen.</summary>
   public void hide()
   {
      if (open_list == this)
      {
         open_list = null;
         Win32.ShowWindow(handle, ShowMode.HIDE);
      }
   }

   /// <summary>Lets the list have a key of the editor.</summary>
   /// <returns>Whether it used it.</returns>
   public bool take_key(int key)
   {
      if (open_list != this)
      {
         return false;
      }

      switch (key)
      {
         case InputCode.KEY_UP or InputCode.KEY_DOWN:
            select(selected + (key == InputCode.KEY_UP ? -1 : 1));
            return true;

         case InputCode.KEY_PAGE_UP or InputCode.KEY_PAGE_DOWN:
            select(selected + (key == InputCode.KEY_PAGE_UP ? -rows : rows));
            return true;

         case InputCode.KEY_ENTER or InputCode.KEY_TAB:
            take(selected);
            return true;

         case InputCode.KEY_ESCAPE:
            hide();
            return true;

         case InputCode.KEY_LEFT or InputCode.KEY_RIGHT or InputCode.KEY_HOME or InputCode.KEY_END:
            // The cursor leaves the word.
            hide();
            return false;

         default:
            return false;
      }
   }

   /// <inheritdoc/>
   protected override nint? on_message(uint message, nint w, nint l)
   {
      switch (message)
      {
         case WindowMessage.MOUSE_ACTIVATES:
            return InputCode.STAYS_INACTIVE;

         case WindowMessage.ERASE_BACKGROUND:
            return 1;

         case WindowMessage.PAINT:
            nint context = Win32.BeginPaint(handle, out PaintInfo request);
            draw(context);
            Win32.EndPaint(handle, request);
            return 0;

         case WindowMessage.LEFT_DOWN:
            take(first + (high(l) - FRAME) / row_height);
            return 0;

         case WindowMessage.MOUSE_WHEEL:
            first = Math.Clamp(first - high(w) * LINES_PER_NOTCH / InputCode.WHEEL_NOTCH, 0, words.Count - rows);
            invalidate();
            return 0;

         case WindowMessage.DESTROY:
            hide();
            return null;

         default:
            return null;
      }
   }

   private void select(int wanted)
   {
      selected = Math.Clamp(wanted, 0, words.Count - 1);
      first = Math.Clamp(first, selected - rows + 1, selected);
      invalidate();
   }

   private void take(int index)
   {
      hide();

      if (index >= 0 && index < words.Count)
      {
         choose?.Invoke(words[index]);
      }
   }

   private void draw(nint context)
   {
      (int w, int h) = inner_size;
      nint old_font = Win32.SelectObject(context, Fonts.get(FontKind.Mono));
      Win32.SetBkMode(context, SystemCode.TRANSPARENT);

      // The rows leave the frame free. ReactOS draws only a part of the system's own.
      Rect all = new() { left = 0, top = 0, right = w, bottom = h };
      Win32.FillRect(context, all, Win32.GetSysColorBrush(SystemCode.COLOR_TEXT));

      for (int i = first; i < first + rows; i++)
      {
         int top = (i - first) * row_height + FRAME;
         bool is_selected = i == selected;
         Rect rect = new() { left = FRAME, top = top, right = w - FRAME, bottom = top + row_height };
         Win32.FillRect(context, rect, Win32.GetSysColorBrush(is_selected ? SystemCode.COLOR_HIGHLIGHT
                                                                         : SystemCode.COLOR_WINDOW));
         Win32.SetTextColor(context, Win32.GetSysColor(is_selected ? SystemCode.COLOR_HIGHLIGHT_TEXT
                                                                  : SystemCode.COLOR_TEXT));
         rect.left = TEXT_INSET;
         Win32.DrawTextW(context, words[i], -1, ref rect,
                         SystemCode.TEXT_ONE_LINE | SystemCode.TEXT_NO_PREFIX | SystemCode.TEXT_DOTS);
      }

      Win32.SelectObject(context, old_font);
   }
}
