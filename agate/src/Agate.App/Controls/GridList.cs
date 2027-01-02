using System.Runtime.InteropServices;
using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Panels;

namespace Agate.App.Controls;

/// <summary>
/// A panel's table. The system's list asks for the cells it draws, so a long table opens at once; a cell is changed in
/// a box laid over it.
/// </summary>
internal sealed unsafe class GridList : SystemControl
{
   private const string TICKED = "true";
   private const string UNTICKED = "false";
   private const int NARROWEST = 40;
   private const int WIDEST = 320;
   private const int CELL_PADDING = 24;

   /// <summary>Longest text the list is given for a cell, which it cuts off anyway.</summary>
   private const int LONGEST_TEXT = 260;

   private readonly Element parent;
   private readonly Tips tips;
   private readonly nint heading;
   private Table table = new([], []);
   private nint cell_text;

   /// <summary>The widths the program gave the columns: one that differs was dragged by the user.</summary>
   private readonly List<int> given_widths = [];

   /// <summary>The cell the keyboard works on.</summary>
   private int current_column;

   /// <summary>The box over a cell being changed, or null.</summary>
   private Element? editor;

   /// <summary>Creates the table.</summary>
   public GridList(Element parent, Tips tips) : base(
      parent, "SysListView32", "",
      WindowStyle.TAB_STOP | WindowStyle.CLIP_SIBLINGS | ListCode.STYLE_REPORT | ListCode.STYLE_SINGLE |
      ListCode.STYLE_KEEP_SELECTION | ListCode.STYLE_VIRTUAL | ListCode.STYLE_NO_SORTING, WindowStyle.EX_CLIENT_EDGE)
   {
      const uint STYLES = ListCode.EX_FULL_ROW | ListCode.EX_GRID_LINES | ListCode.EX_DOUBLE_BUFFER;
      this.parent = parent;
      this.tips = tips;
      send(ListCode.SET_EXTENDED_STYLE, (nint)STYLES, (nint)STYLES);
      heading = send(ListCode.GET_HEADER);
      cell_text = Marshal.AllocHGlobal(LONGEST_TEXT * sizeof(char));
   }

   /// <summary>Gives the menu of a row, or of none (-1).</summary>
   public Func<int, IReadOnlyList<MenuEntry>>? menu_of { get; init; }

   /// <summary>Shows a table. The rows keep their place on the screen.</summary>
   public void show(Table wanted)
   {
      Table old = table;
      table = wanted;
      quietly(() =>
      {
         if (!old.columns.Select(c => (c.title, c.width)).SequenceEqual(wanted.columns.Select(c => (c.title, c.width))))
         {
            fill_columns(old.columns.Count);
         }

         if (old.rows.Count != wanted.rows.Count)
         {
            send(ListCode.SET_COUNT, wanted.rows.Count, ListCode.KEEP_SCROLL);
         }

         if (old.rows != wanted.rows)
         {
            fit_columns();
            Win32.InvalidateRect(handle, null, 0);
         }

         select(wanted.selected_row, old.selected_row != wanted.selected_row);
      });
   }

   /// <inheritdoc/>
   protected override void move(PixelRect at)
   {
      bool had_room = Win32.GetClientRect(handle, out Rect before) != 0 && before.bottom > 0;
      base.move(at);
      quietly(fit_columns);

      // Without any room, the chosen row could not be brought into sight.
      if (!had_room && at.h > 0 && selected_row is int row and >= 0)
      {
         send(ListCode.ENSURE_VISIBLE, 0);
         send(ListCode.ENSURE_VISIBLE, row);
      }
   }

   /// <summary>Has the tips forget the heading, which goes with the table.</summary>
   public void forget_heading() => tips.set(heading, null);

   /// <summary>Frees what the system reads cells from.</summary>
   public void release()
   {
      Marshal.FreeHGlobal(cell_text);
      cell_text = 0;
   }

   /// <inheritdoc/>
   public override bool press_key(int key)
   {
      int row = selected_row;

      if (row < 0 || row >= table.rows.Count)
      {
         return base.press_key(key);
      }

      switch (key)
      {
         case InputCode.KEY_ENTER or InputCode.KEY_F2 or InputCode.KEY_SPACE:
            if (can_change(row, current_column))
            {
               change(row, current_column);
               return true;
            }

            if (key == InputCode.KEY_ENTER && table.activate is not null)
            {
               table.activate(row, current_column);
               return true;
            }

            return base.press_key(key);

         case InputCode.KEY_LEFT or InputCode.KEY_RIGHT:
            current_column = Math.Clamp(current_column + (key == InputCode.KEY_LEFT ? -1 : 1), 0,
                                        table.columns.Count - 1);
            send(ListCode.REDRAW, row, row);
            table.select?.Invoke(row, current_column);
            return true;

         default:
            return base.press_key(key);
      }
   }

   /// <inheritdoc/>
   public override void see_mouse(in Message message)
   {
      ListHit hit = new() { point = message.point };
      Win32.ScreenToClient(message.window, ref hit.point);

      if (message.window == heading)
      {
         int column = (int)Win32.SendMessageW(heading, ListCode.HEADER_HIT_TEST, 0, (nint)(&hit));
         tips.set(heading, column >= 0 && column < table.columns.Count ? table.columns[column].tip : null);
         return;
      }

      send(ListCode.CELL_HIT_TEST, 0, (nint)(&hit));
      bool is_cell = has_cell(hit.item, hit.sub_item);
      tips.set(handle, is_cell ? table.rows[hit.item][hit.sub_item].tip ?? table.columns[hit.sub_item].tip ?? table.tip
                               : table.tip);
   }

   /// <inheritdoc/>
   public override nint? on_notify(int code, nint details)
   {
      switch (code)
      {
         case ListCode.WANTS_TEXT:
            answer_text((TextRequest*)details);
            return 0;

         case CommonCode.CUSTOM_DRAW:
            return draw((DrawNotification*)details);
      }

      if (is_quiet)
      {
         return null;
      }

      switch (code)
      {
         case ListCode.ITEM_CHANGED:
            ListNotification state = *(ListNotification*)details;

            if (state.item >= 0 && (state.new_state & ~state.old_state & ListCode.SELECTED) != 0 &&
                state.item != table.selected_row)
            {
               table.select?.Invoke(state.item, current_column);
            }

            break;

         case ListCode.SCROLL_BEGINS:
            // The box would stay where the cell was.
            parent.take_focus();
            break;

         case CommonCode.CLICK:
            ListHit click = hit_under_mouse();

            if (has_cell(click.item, click.sub_item))
            {
               pick(click.item, click.sub_item, is_clicked: true);
            }

            break;

         case CommonCode.DOUBLE_CLICK:
            ListHit hit = hit_under_mouse();

            if (has_cell(hit.item, hit.sub_item))
            {
               table.activate?.Invoke(hit.item, hit.sub_item);
            }

            break;

         case CommonCode.RIGHT_CLICK:
            int row = hit_under_mouse().item;

            if (menu_of?.Invoke(row >= 0 && row < table.rows.Count ? row : -1) is { Count: > 0 } entries)
            {
               Menu.of(entries).pop_up();
            }

            return 1;
      }

      return null;
   }

   private int selected_row
   {
      get
      {
         const nint AFTER_NONE = -1;
         return (int)send(ListCode.GET_NEXT, AFTER_NONE, ListCode.NEXT_SELECTED);
      }
   }

   private bool has_cell(int row, int column)
   {
      return row >= 0 && row < table.rows.Count && column >= 0 && column < table.columns.Count;
   }

   private bool can_change(int row, int column)
   {
      return table.commit is not null && table.enabled && has_cell(row, column) &&
             table.columns[column].kind != CellKind.Fixed && table.rows[row][column].enabled;
   }

   private void fill_columns(int old_count)
   {
      for (int i = old_count - 1; i >= 0; i--)
      {
         send(ListCode.DELETE_COLUMN, i);
      }

      given_widths.Clear();

      for (int i = 0; i < table.columns.Count; i++)
      {
         given_widths.Add((int)(table.columns[i].width ?? width_for(i)));

         fixed (char* title = table.columns[i].title)
         {
            ListColumn column = new()
            {
               mask = ListCode.COLUMN_WIDTH | ListCode.COLUMN_TEXT | ListCode.COLUMN_SUB_ITEM,
               width = given_widths[i],
               text = title,
               sub_item = i,
            };
            send(ListCode.INSERT_COLUMN, i, (nint)(&column));
         }
      }

      current_column = Math.Clamp(current_column, 0, Math.Max(0, table.columns.Count - 1));
   }

   /// <summary>Widens the columns without a width of their own for their texts; the last one also takes the free space.
   /// What the user dragged stays.</summary>
   private void fit_columns()
   {
      int last = given_widths.Count - 1;

      for (int i = 0; i <= last; i++)
      {
         if (table.columns[i].width is not null || send(ListCode.GET_COLUMN_WIDTH, i) != given_widths[i])
         {
            continue;
         }

         int wanted = width_for(i);

         if (i == last)
         {
            Win32.GetClientRect(handle, out Rect room);
            int used = Enumerable.Range(0, last).Sum(before => (int)send(ListCode.GET_COLUMN_WIDTH, before));
            wanted = Math.Max(wanted, room.right - used);
         }
         else
         {
            wanted = Math.Max(wanted, given_widths[i]);
         }

         if (wanted != given_widths[i])
         {
            given_widths[i] = wanted;
            send(ListCode.SET_COLUMN_WIDTH, i, wanted);
         }
      }
   }

   private int width_for(int column)
   {
      // The first rows are enough for a good guess, and a long table opens at once.
      const int LOOKED_AT = 100;
      int widest = table.rows.Take(LOOKED_AT).Select(row => Fonts.measure(row[column].text, font_of(row[column])).w)
                        .Append(Fonts.measure(table.columns[column].title).w).Max();
      return Math.Clamp(widest + CELL_PADDING, NARROWEST, WIDEST);
   }

   private static FontKind font_of(TableCell cell) => Label.font_of(Looks.of(cell.style));

   private void select(int row, bool is_new)
   {
      if (row == selected_row)
      {
         return;
      }

      const uint BOTH = ListCode.SELECTED | ListCode.FOCUSED;
      const nint EVERY_ROW = -1;
      ListItem item = new() { state = row >= 0 ? BOTH : 0, state_mask = row >= 0 ? BOTH : ListCode.SELECTED };
      send(ListCode.SET_STATE, row >= 0 ? row : EVERY_ROW, (nint)(&item));

      if (row >= 0 && is_new)
      {
         send(ListCode.ENSURE_VISIBLE, row);
      }
   }

   private ListHit hit_under_mouse()
   {
      ListHit hit = new();
      Win32.GetCursorPos(out hit.point);
      Win32.ScreenToClient(handle, ref hit.point);
      send(ListCode.CELL_HIT_TEST, 0, (nint)(&hit));
      return hit;
   }

   // -- drawing ---------------------------------------------------------------------------------------------------

   private void answer_text(TextRequest* request)
   {
      ref ListItem item = ref request->item;

      if ((item.mask & ListCode.MASK_TEXT) == 0 || !has_cell(item.item, item.sub_item))
      {
         return;
      }

      string text = table.rows[item.item][item.sub_item].text;
      int length = Math.Min(text.Length, LONGEST_TEXT - 1);
      Span<char> room = new((void*)cell_text, LONGEST_TEXT);
      text.AsSpan(0, length).CopyTo(room);
      room[length] = '\0';
      item.text = (char*)cell_text;
   }

   private nint draw(DrawNotification* drawing)
   {
      switch (drawing->stage)
      {
         case CommonCode.DRAW_STARTS:
            clear_below_heading();
            return CommonCode.DRAW_EACH_ENTRY;

         case CommonCode.DRAW_ENTRY:
            return CommonCode.DRAW_EACH_ENTRY;

         case CommonCode.DRAW_CELL when has_cell((int)drawing->item, drawing->sub_item):
            draw_cell(drawing->context, (int)drawing->item, drawing->sub_item);
            return CommonCode.DRAWN_ALREADY;

         default:
            return CommonCode.DRAW_AS_USUAL;
      }
   }

   /// <summary>Clears the gap between the heading and the first row. ReactOS leaves in it what was there before, and
   /// does not draw there itself, so this goes straight to the screen.</summary>
   private void clear_below_heading()
   {
      const int GAP = 3;
      Win32.GetClientRect(heading, out Rect above);
      Win32.GetClientRect(handle, out Rect gap);
      gap.top = above.bottom;
      gap.bottom = gap.top + GAP;
      nint context = Win32.GetDC(handle);
      Win32.FillRect(context, gap, Win32.GetSysColorBrush(SystemCode.COLOR_WINDOW));
      Win32.ReleaseDC(handle, context);
   }

   private void draw_cell(nint context, int row, int column)
   {
      const int PADDING = 4;
      TableCell cell = table.rows[row][column];
      Rect rect = rect_of(row, column);

      // The lines of the grid stay.
      rect.right--;
      rect.bottom--;
      bool is_picked = row == selected_row;
      bool is_own_color = cell.background is not null;
      uint back = cell.background is string color ? Dialogs.to_system(MapPainter.parse(color))
                                                  : Win32.GetSysColor(is_picked ? SystemCode.COLOR_HIGHLIGHT
                                                                                : SystemCode.COLOR_WINDOW);
      nint brush = Win32.CreateSolidBrush(back);
      Win32.FillRect(context, rect, brush);
      Win32.DeleteObject(brush);

      if (table.columns[column].kind == CellKind.Check)
      {
         const int BOX = 13;
         int x = rect.left + (rect.right - rect.left - BOX) / 2;
         int y = rect.top + (rect.bottom - rect.top - BOX) / 2;
         Rect box = new() { left = x, top = y, right = x + BOX, bottom = y + BOX };
         Win32.DrawFrameControl(context, box, SystemCode.DRAW_BUTTON,
                                SystemCode.DRAW_CHECK | (cell.text == TICKED ? SystemCode.DRAW_TICKED : 0) |
                                (can_change(row, column) ? 0 : SystemCode.DRAW_GRAYED));
      }
      else
      {
         uint letters = is_picked && !is_own_color ? Win32.GetSysColor(SystemCode.COLOR_HIGHLIGHT_TEXT)
                        : is_own_color ? readable_on(back)
                        : Label.color_of(Looks.of(cell.style)) ?? Win32.GetSysColor(SystemCode.COLOR_TEXT);
         nint old_font = Win32.SelectObject(context, Fonts.get(font_of(cell)));
         Rect inside = rect with { left = rect.left + PADDING, right = rect.right - PADDING };
         Win32.SetBkMode(context, SystemCode.TRANSPARENT);
         Win32.SetTextColor(context, letters);
         Win32.DrawTextW(context, cell.text, -1, ref inside,
                         SystemCode.TEXT_ONE_LINE | SystemCode.TEXT_CENTER_ROW | SystemCode.TEXT_NO_PREFIX |
                         SystemCode.TEXT_DOTS);
         Win32.SelectObject(context, old_font);
      }

      if (is_picked && column == current_column && has_focus)
      {
         Win32.DrawFocusRect(context, rect);
      }
   }

   /// <summary>Black or white, whichever can be read on a color.</summary>
   private static uint readable_on(uint back)
   {
      const uint WHITE = 0xFFFFFF;
      const int MIDDLE = 128 * 3;
      byte[] channels = BitConverter.GetBytes(back);
      return channels.Sum(c => c) < MIDDLE ? WHITE : 0;
   }

   private Rect rect_of(int row, int column)
   {
      // The message's rectangle begins with what is asked for: its top is the column, its left the part of the cell.
      Rect rect = new() { top = column, left = column == 0 ? ListCode.RECT_LABEL : 0 };
      send(ListCode.CELL_RECT, row, (nint)(&rect));
      return rect;
   }

   // -- changing a cell -------------------------------------------------------------------------------------------

   private void pick(int row, int column, bool is_clicked = false)
   {
      current_column = column;
      send(ListCode.REDRAW, row, row);
      table.select?.Invoke(row, column);

      if (!can_change(row, column))
      {
         return;
      }

      if (is_clicked && table.columns[column].kind == CellKind.Choice)
      {
         MessageLoop.after_this_click(() => change_if_possible(row, column));
      }
      else
      {
         change(row, column);
      }
   }

   private void change_if_possible(int row, int column)
   {
      // The table may have changed, or gone with its page, meanwhile.
      if (find(handle) == this && can_change(row, column))
      {
         change(row, column);
      }
   }

   private void change(int row, int column)
   {
      string text = table.rows[row][column].text;

      switch (table.columns[column].kind)
      {
         case CellKind.Check:
            table.commit!(row, column, text == TICKED ? UNTICKED : TICKED);
            break;

         case CellKind.Text:
            type_into(row, column, text);
            break;

         case CellKind.Choice:
            choose_in(row, column, text);
            break;
      }
   }

   private void type_into(int row, int column, string start)
   {
      TextBox box = new(parent, start);
      bool is_done = false;

      void end(bool is_taken)
      {
         if (is_done)
         {
            return;
         }

         is_done = true;
         string typed = box.text;
         close_editor(box);

         if (is_taken && typed != start)
         {
            table.commit?.Invoke(row, column, typed);
         }
      }

      box.left += () => end(true);
      box.key_pressed = key =>
      {
         if (key is not (InputCode.KEY_ENTER or InputCode.KEY_ESCAPE))
         {
            return false;
         }

         end(key == InputCode.KEY_ENTER);
         take_focus();
         return true;
      };
      show_editor(box, row, column);
      box.select_all();
   }

   private void choose_in(int row, int column, string start)
   {
      IReadOnlyList<string> options = table.columns[column].options;
      ComboBox box = new(parent, options) { selected_text = start };
      bool is_done = false;

      box.left += () =>
      {
         if (is_done)
         {
            return;
         }

         is_done = true;
         string? picked = box.selected_text;
         bool had_focus = box.has_focus;
         close_editor(box);

         if (had_focus)
         {
            take_focus();
         }

         if (picked is not null && picked != start)
         {
            table.commit?.Invoke(row, column, picked);
         }
      };
      show_editor(box, row, column);
      box.open();
   }

   private void show_editor(Element box, int row, int column)
   {
      editor = box;
      Rect cell = rect_of(row, column);
      Point corner = new() { x = cell.left, y = cell.top };
      Win32.ClientToScreen(handle, ref corner);
      Win32.ScreenToClient(parent.handle, ref corner);
      stack([box]);
      box.place(new PixelRect(corner.x, corner.y, Math.Max(NARROWEST, cell.right - cell.left),
                              Math.Max(Metrics.ROW - 2, cell.bottom - cell.top)));
      box.take_focus();
   }

   private void close_editor(Element box)
   {
      if (editor == box)
      {
         editor = null;
      }

      // Not now: the box is still telling of what happened.
      box.show(false);
      MessageLoop.later(box.destroy);
   }
}
