using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>A button of a <see cref="ToolBar"/>.</summary>
/// <param name="glyph">Its picture.</param>
/// <param name="tip">What the mouse shows over it.</param>
/// <param name="click">What it does; null: it only opens its menu.</param>
internal sealed record ToolItem(Glyph glyph, string tip, Action? click)
{
   /// <summary>The text beside the picture, or null.</summary>
   public string? label { get; init; }

   /// <summary>Whether it can be pressed.</summary>
   public bool is_enabled { get; init; } = true;

   /// <summary>Whether it stays down; null: it never does.</summary>
   public bool? is_pushed { get; init; }

   /// <summary>Opens the menu of its arrow at a place on the screen, or null for a button without one.</summary>
   public Action<Point>? open { get; init; }
}

/// <summary>A row of flat buttons with small pictures, the system's toolbar.</summary>
internal sealed unsafe class ToolBar : SystemControl
{
   /// <summary>Its height.</summary>
   public const int HEIGHT = 24;

   private const uint STYLE = ToolCode.STYLE_FLAT | ToolCode.STYLE_TEXT_BESIDE | ToolCode.STYLE_TIPS |
                              ToolCode.STYLE_KEEPS_SIZE | ToolCode.STYLE_KEEPS_PLACE | ToolCode.STYLE_NO_LINE;

   private static ImageStrip? glyphs;

   private IReadOnlyList<ToolItem?> items = [];

   /// <summary>Creates the bar.</summary>
   /// <param name="parent">The window it is in.</param>
   /// <param name="is_tab_stop">Whether the Tab key stops at it: where nothing else does what its buttons do.</param>
   public ToolBar(Element parent, bool is_tab_stop = false) : base(
      parent, "ToolbarWindow32", "", STYLE | (is_tab_stop ? WindowStyle.TAB_STOP : 0))
   {
      const nint EXTENDED = ToolCode.EX_ARROWS | ToolCode.EX_SOME_TEXTS;
      send(ToolCode.SET_BUTTON_SIZE, sizeof(ToolButton));
      send(ToolCode.SET_EXTENDED_STYLE, 0, EXTENDED);
      send(ToolCode.SET_IMAGES, 0, (glyphs ??= make_strip()).handle);
   }

   /// <summary>The width its buttons take.</summary>
   public int wanted_width => items.Count == 0 ? 0 : rect_of(items.Count - 1).right;

   /// <summary>Shows buttons; null stands for a line between two of them.</summary>
   public void show(IReadOnlyList<ToolItem?> wanted)
   {
      bool is_same = items.Select(shape_of).SequenceEqual(wanted.Select(shape_of));
      items = wanted;

      if (!is_same)
      {
         build();
      }

      for (int i = 0; i < items.Count; i++)
      {
         if (items[i] is ToolItem item)
         {
            send(ToolCode.ENABLE, i, item.is_enabled ? 1 : 0);
            send(ToolCode.PUSH, i, item.is_pushed == true ? 1 : 0);
         }
      }
   }

   /// <inheritdoc/>
   public override void on_command(int code, int id)
   {
      if (items.ElementAtOrDefault(id) is not { is_enabled: true } item)
      {
         return;
      }

      // Unlike a button, the bar leaves the keyboard where it is: what is being typed there counts.
      TextBox.hand_in_typing();

      if (item.click is null)
      {
         item.open?.Invoke(place_below(id));
         return;
      }

      item.click();
   }

   /// <inheritdoc/>
   public override nint? on_notify(int code, nint details)
   {
      switch (code)
      {
         case ToolCode.ARROW_PRESSED:
            int pressed = ((ToolNotification*)details)->item;
            TextBox.hand_in_typing();
            items.ElementAtOrDefault(pressed)?.open?.Invoke(place_below(pressed));
            return 0;

         case ToolCode.WANTS_TIP:
            TipRequest* request = (TipRequest*)details;
            string tip = items.ElementAtOrDefault((int)request->item)?.tip ?? "";
            Span<char> room = new(request->text, request->text_size);
            int length = Math.Min(tip.Length, room.Length - 1);
            tip.AsSpan(0, length).CopyTo(room);
            room[length] = '\0';
            return 0;

         default:
            return null;
      }
   }

   private static (Glyph, string?, bool, bool, bool)? shape_of(ToolItem? item)
   {
      return item is null ? null
         : (item.glyph, item.label, item.open is not null, item.click is not null, item.is_pushed is not null);
   }

   private static ImageStrip make_strip()
   {
      ImageStrip strip = new(Glyphs.SIZE, Glyphs.SIZE);

      // The strip starts with an empty picture, so each one is at its glyph's number and one.
      foreach (Glyph glyph in Enum.GetValues<Glyph>())
      {
         strip.add(Glyphs.of(glyph));
      }

      return strip;
   }

   private void build()
   {
      while (send(ToolCode.COUNT) > 0)
      {
         send(ToolCode.DELETE);
      }

      for (int i = 0; i < items.Count; i++)
      {
         fixed (char* label = items[i]?.label)
         {
            ToolButton button = new()
            {
               image = items[i] is ToolItem item ? (int)item.glyph + 1 : 0,
               command = i,
               state = ToolCode.STATE_ENABLED,
               style = style_of(items[i]),
               text = label,
            };
            send(ToolCode.ADD, 1, (nint)(&button));
         }
      }

      send(ToolCode.FIT);
   }

   private static byte style_of(ToolItem? item)
   {
      if (item is null)
      {
         return ToolCode.BUTTON_LINE;
      }

      int arrow = item.open is null ? 0 : item.click is null ? ToolCode.BUTTON_IS_ARROW : ToolCode.BUTTON_HAS_ARROW;
      return (byte)(arrow | ToolCode.BUTTON_FITS | (item.label is null ? 0 : ToolCode.BUTTON_SHOWS_TEXT));
   }

   private Rect rect_of(int index)
   {
      Rect rect;
      send(ToolCode.BUTTON_RECT, index, (nint)(&rect));
      return rect;
   }

   private Point place_below(int index)
   {
      Rect rect = rect_of(index);
      Point place = new() { x = rect.left, y = rect.bottom };
      Win32.ClientToScreen(handle, ref place);
      return place;
   }
}
