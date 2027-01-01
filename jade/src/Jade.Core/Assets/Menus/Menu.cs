using Jade.Core.Assets.Boxes;
using Jade.Core.Compilers.Assets;
using Jade.Core.Text;

namespace Jade.Core.Assets.Menus;

/// <summary>What a menu offers.</summary>
public sealed record MenuOptions
{
   /// <summary>The options' texts, as codes.</summary>
   public IReadOnlyList<IReadOnlyList<int>> items { get; init; } = [];

   /// <summary>The option (or a list's row) under the cursor at first.</summary>
   public int cursor { get; init; }

   /// <summary>Whether a cancel key answers.</summary>
   public bool cancel { get; init; } = true;

   /// <summary>Columns.</summary>
   public int columns { get; init; } = 1;

   /// <summary>Pixels per column.</summary>
   public int option_width { get; init; }

   /// <summary>The rows of a list on show; 0 shows all.</summary>
   public int shown { get; init; }
}

/// <summary>A menu in a window that answers to keys, frame by frame, as the engine's does.</summary>
public sealed class Menu
{
   /// <summary>The answer of a frame in which nothing was chosen.</summary>
   public const int NOTHING = -1;

   /// <summary>The answer when it was canceled.</summary>
   public const int CANCEL = -2;

   private const int MOST_ITEMS = 64;
   private const int WRAP_ALWAYS = 1;
   private const int WRAP_ABOVE = 2;
   private const int MOVE_REPEATED = 1;
   private const int SOUND_ALWAYS = 1;
   private const int EVERY_KEY = 1;
   private const int HALF = 2;

   private static readonly int up = MenuKeys.bits("UP");
   private static readonly int down = MenuKeys.bits("DOWN");
   private static readonly int left = MenuKeys.bits("LEFT");
   private static readonly int right = MenuKeys.bits("RIGHT");
   private static readonly int accept = MenuKeys.bits("A");

   private readonly TextWindow window;
   private readonly IReadOnlyDictionary<string, int> style;
   private readonly Action<string, int> play;
   private readonly IReadOnlyList<IReadOnlyList<int>> items;
   private readonly int columns;
   private readonly int option_width;
   private readonly bool can_cancel;
   private readonly bool does_wrap;
   private int delay;

   private enum ListMove
   {
      None, Cursor, Scrolled,
   }

   /// <summary>Opens a menu.</summary>
   /// <param name="window">Its window.</param>
   /// <param name="style">Its style's numbers.</param>
   /// <param name="options">What it offers.</param>
   /// <param name="play">Told what sounds: what for, and the sound's number.</param>
   public Menu(TextWindow window, IReadOnlyDictionary<string, int> style, MenuOptions options, Action<string, int> play)
   {
      (this.window, this.style, this.play, can_cancel) = (window, style, play, options.cancel);
      items = options.items.Take(MOST_ITEMS).ToList();
      columns = Math.Max(options.columns, 1);
      option_width = columns > 1 ? options.option_width : 0;
      shown = columns == 1 && options.shown > 0 && options.shown < count ? options.shown : count;
      cursor = options.cursor < (is_list ? shown : count) ? options.cursor : 0;
      delay = style["input_delay"];
      does_wrap = columns == 1 && !is_list &&
                  (style["wrap"] == WRAP_ALWAYS || (style["wrap"] == WRAP_ABOVE && count > style["wrap_above"]));
      draw_items();
      draw_cursor();

      if (is_list)
      {
         sound("open");
      }
   }

   /// <summary>Its options.</summary>
   public int count => items.Count;

   /// <summary>The options on show.</summary>
   public int shown { get; }

   /// <summary>The option under the cursor.</summary>
   public int cursor { get; private set; }

   /// <summary>The first option on show.</summary>
   public int scroll { get; private set; }

   /// <summary>Whether it scrolls.</summary>
   public bool is_list => columns == 1 && shown < count;

   /// <summary>Reads a frame's keys.</summary>
   /// <returns>The option chosen, <see cref="CANCEL"/> or <see cref="NOTHING"/>.</returns>
   public int update(PadFrame keys)
   {
      if (delay > 0)
      {
         delay--;
         return NOTHING;
      }

      int moves = style["move_keys"] == MOVE_REPEATED ? keys.repeated : keys.pressed;

      if (style["order"] == EVERY_KEY)
      {
         // Each key acts in turn; only an answer ends the frame.
         if ((moves & up) != 0)
         {
            move(0, -1);
         }

         if ((moves & down) != 0)
         {
            move(0, 1);
         }

         return answer(keys) ?? NOTHING;
      }

      if (answer(keys) is int given)
      {
         return given;
      }

      if ((moves & (up | down)) != 0)
      {
         move(0, (moves & up) != 0 ? -1 : 1);
      }
      else if (columns > 1 && (moves & (left | right)) != 0)
      {
         move((moves & left) != 0 ? -1 : 1, 0);
      }

      return NOTHING;
   }

   /// <summary>What an accept or cancel key answers, or null when none went down.</summary>
   private int? answer(PadFrame keys)
   {
      if ((keys.pressed & accept) != 0)
      {
         sound("choose");
         return cursor;
      }

      if ((keys.pressed & style[MenuStyles.CANCEL_KEYS]) == 0)
      {
         return null;
      }

      if (!can_cancel)
      {
         return NOTHING;
      }

      sound("cancel");
      return CANCEL;
   }

   private void move(int across, int along)
   {
      bool did_move = columns > 1 ? grid_step(across, along) : step(along > 0);

      if (did_move || (style["move_sound"] == SOUND_ALWAYS && !is_list))
      {
         sound("move");
      }
   }

   private bool step(bool is_down)
   {
      int old = cursor;

      if (is_list)
      {
         ListMove moved = list_step(is_down);

         if (moved == ListMove.Scrolled)
         {
            window.fill_rect(0, style["top"], window.width, window.height - style["top"], window.paper);
            draw_items();
            draw_cursor();
         }
         else if (moved == ListMove.Cursor)
         {
            erase_cursor(old);
            draw_cursor();
         }

         return moved != ListMove.None;
      }

      int next = cursor + (is_down ? 1 : -1);
      cursor = next >= 0 && next < count ? next : !does_wrap ? cursor : is_down ? 0 : count - 1;
      erase_cursor(old);

      // Drawn again even when it stayed, as the engine does.
      draw_cursor();
      return cursor != old;
   }

   private ListMove list_step(bool is_down)
   {
      int row = cursor - scroll;
      int middle = shown / HALF + shown % HALF;

      // While the list can scroll the cursor stops near the middle.
      int stop = shown == 1 ? 0 : is_down ? middle : shown - middle - 1;
      bool is_at_end = is_down ? scroll == count - shown : scroll == 0;
      int direction = is_down ? 1 : -1;

      if (is_at_end || (is_down ? row < stop : row > stop))
      {
         if (row == (is_down ? shown - 1 : 0))
         {
            return ListMove.None;
         }

         cursor += direction;
         return ListMove.Cursor;
      }

      scroll += direction;
      cursor = scroll + stop;
      return ListMove.Scrolled;
   }

   private bool grid_step(int across, int along)
   {
      int old = cursor;
      (int column, int row) = (cursor % columns, cursor / columns);
      int next = cursor;

      if (column + across >= 0 && column + across < columns)
      {
         next += across;
      }

      if (row + along >= 0 && row + along < count / columns)
      {
         next += along * columns;
      }

      if (next >= count)
      {
         return false;
      }

      cursor = next;
      erase_cursor(old);
      draw_cursor();
      return cursor != old;
   }

   // -- drawing -----------------------------------------------------------------------------------------------------

   private (int x, int y) place_of(int index, int left)
   {
      return (left + index % columns * option_width, style["top"] + index / columns * style["row_height"]);
   }

   private void draw_items()
   {
      for (int i = 0; i < Math.Min(shown, count - scroll); i++)
      {
         (int x, int y) = place_of(i, style["option_x"]);
         window.print_at(x, y, items[scroll + i]);
      }
   }

   private void draw_cursor()
   {
      if (style["cursor"] != TextCodes.END)
      {
         (int x, int y) = place_of(cursor - scroll, style["cursor_x"]);
         window.print_at(x, y, [style["cursor"]]);
      }
   }

   private void erase_cursor(int option)
   {
      if (style["cursor"] != TextCodes.END)
      {
         (int x, int y) = place_of(option - scroll, style["cursor_x"]);
         window.fill_rect(x, y, style["cursor_width"], style["cursor_height"], window.paper);
      }
   }

   private void sound(string what)
   {
      if (style[$"sound_{what}"] is int number and not 0)
      {
         play(what, number);
      }
   }
}
