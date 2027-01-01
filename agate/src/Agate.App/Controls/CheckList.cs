using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>A list whose entries can each be ticked; one of them is chosen.</summary>
internal sealed unsafe class CheckList : SystemControl
{
   private readonly List<(string label, bool ticked)> rows = [];

   /// <summary>Creates the list.</summary>
   public CheckList(Element parent) : base(
      parent, "SysListView32", "",
      WindowStyle.TAB_STOP | ListCode.STYLE_REPORT | ListCode.STYLE_NO_HEADER | ListCode.STYLE_SINGLE |
      ListCode.STYLE_KEEP_SELECTION, WindowStyle.EX_CLIENT_EDGE)
   {
      const uint STYLES = ListCode.EX_CHECK_BOXES | ListCode.EX_FULL_ROW;
      send(ListCode.SET_EXTENDED_STYLE, (nint)STYLES, (nint)STYLES);
      ListColumn column = new() { mask = ListCode.COLUMN_WIDTH, width = 1 };
      send(ListCode.INSERT_COLUMN, 0, (nint)(&column));
   }

   /// <summary>Raised with the position of the entry the user chose.</summary>
   public event Action<int>? chosen;

   /// <summary>Raised with the position of the entry the user ticked or unticked, and whether it is ticked.</summary>
   public event Action<int, bool>? ticked;

   /// <summary>Whether an entry is ticked.</summary>
   public bool is_ticked(int row) => rows[row].ticked;

   /// <inheritdoc/>
   protected override void move(PixelRect at)
   {
      base.move(at);

      // One column as wide as the list, with room for the scroll bar.
      const int SCROLL_BAR = 22;
      send(ListCode.SET_COLUMN_WIDTH, 0, Math.Max(1, at.w - SCROLL_BAR));
   }

   /// <summary>Shows entries. Only what differs is touched: this also runs from the list's own events.</summary>
   public void show(IReadOnlyList<(string label, bool ticked)> wanted, int selected)
   {
      quietly(() =>
      {
         while (rows.Count > wanted.Count)
         {
            rows.RemoveAt(rows.Count - 1);
            send(ListCode.DELETE, rows.Count);
         }

         for (int i = 0; i < wanted.Count; i++)
         {
            show_row(i, wanted[i]);
         }

         if (selected >= 0 && !is_selected(selected))
         {
            set_state(selected, ListCode.SELECTED | ListCode.FOCUSED, ListCode.SELECTED | ListCode.FOCUSED);
            send(ListCode.ENSURE_VISIBLE, selected);
         }
      });
   }

   /// <inheritdoc/>
   public override nint? on_notify(int code, nint details)
   {
      if (code != ListCode.ITEM_CHANGED || is_quiet)
      {
         return null;
      }

      ListNotification change = *(ListNotification*)details;

      if (change.item < 0 || (change.changed & ListCode.MASK_STATE) == 0)
      {
         return null;
      }

      uint mark = change.new_state & ListCode.CHECK_MASK;

      if (mark != 0 && mark != (change.old_state & ListCode.CHECK_MASK))
      {
         bool is_on = mark == ListCode.CHECKED;
         rows[change.item] = rows[change.item] with { ticked = is_on };
         ticked?.Invoke(change.item, is_on);
      }
      else if ((change.new_state & ~change.old_state & ListCode.SELECTED) != 0)
      {
         chosen?.Invoke(change.item);
      }

      return null;
   }

   private void show_row(int row, (string label, bool ticked) wanted)
   {
      bool is_new = row == rows.Count;

      if (is_new)
      {
         rows.Add(wanted);
      }

      if (is_new || rows[row].label != wanted.label)
      {
         fixed (char* label = wanted.label)
         {
            ListItem item = new() { mask = ListCode.MASK_TEXT, item = row, text = label };
            send(is_new ? ListCode.INSERT : ListCode.SET_TEXT, is_new ? 0 : row, (nint)(&item));
         }
      }

      if (is_new || rows[row].ticked != wanted.ticked)
      {
         set_state(row, wanted.ticked ? ListCode.CHECKED : ListCode.UNCHECKED, ListCode.CHECK_MASK);
      }

      rows[row] = wanted;
   }

   private bool is_selected(int row) => send(ListCode.GET_STATE, row, (nint)ListCode.SELECTED) != 0;

   private void set_state(int row, uint state, uint mask)
   {
      ListItem item = new() { state = state, state_mask = mask };
      send(ListCode.SET_STATE, row, (nint)(&item));
   }
}
