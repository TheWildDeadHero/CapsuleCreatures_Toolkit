using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using Agate.App.Native;

namespace Agate.App.Controls;

/// <summary>
/// One of the system's controls. Changes the program makes raise no events: those are only for what the user does.
/// </summary>
internal abstract class SystemControl : Element
{
   private int quiet_depth;

   /// <summary>Creates a control.</summary>
   /// <param name="parent">The window it is in.</param>
   /// <param name="class_name">The system's name for the kind of control.</param>
   /// <param name="label">Its text.</param>
   /// <param name="style">Styles besides those every control has.</param>
   /// <param name="extended_style">Extended styles.</param>
   /// <param name="id">A number, where a dialog looks its buttons up by one.</param>
   /// <param name="font">The font of its text.</param>
   protected SystemControl(Element parent, string class_name, string label, uint style, uint extended_style = 0,
                           int id = 0, FontKind font = FontKind.Plain)
   {
      // What lies over the windows is not inside one, and the system shows it itself.
      uint kind = (style & WindowStyle.POPUP) != 0 ? 0 : WindowStyle.CHILD | WindowStyle.VISIBLE;
      nint made = Win32.CreateWindowExW(extended_style, class_name, label, kind | style, 0, 0, 0, 0, parent.handle, id,
                                        Win32.GetModuleHandleW(0), 0);

      if (made == 0)
      {
         throw new InvalidOperationException(
            $"cannot create a {class_name} control (error {Marshal.GetLastPInvokeError()})");
      }

      adopt(made);
      send(WindowMessage.SET_FONT, Fonts.get(font), 1);
   }

   /// <summary>Whether the program is changing the control right now.</summary>
   protected bool is_quiet => quiet_depth > 0;

   /// <summary>Asked for each key; the answer is whether it is used up.</summary>
   public Func<int, bool>? key_pressed { get; set; }

   /// <summary>The color of its text, or null for the system's. Only texts have one of their own.</summary>
   public uint? text_color { get; protected set; }

   /// <inheritdoc/>
   public override bool press_key(int key) => key_pressed?.Invoke(key) == true;

   /// <summary>Handles the slider being moved.</summary>
   public virtual void on_scroll()
   {
   }

   /// <summary>Handles what one of the system's basic controls tells its window.</summary>
   public virtual void on_command(int code)
   {
   }

   /// <summary>The same for a control with several buttons.</summary>
   /// <param name="code">What happened.</param>
   /// <param name="id">The number of the button.</param>
   public virtual void on_command(int code, int id) => on_command(code);

   /// <summary>Handles what a common control tells its window.</summary>
   /// <returns>The answer, or null for the usual one.</returns>
   public virtual nint? on_notify(int code, nint details) => null;

   /// <summary>Changes the control without raising events.</summary>
   protected void quietly(Action change)
   {
      quiet_depth++;

      try
      {
         change();
      }
      finally
      {
         quiet_depth--;
      }
   }
}

/// <summary>How a text looks.</summary>
internal enum LabelLook
{
   /// <summary>Plain text.</summary>
   Plain,

   /// <summary>A heading.</summary>
   Heading,

   /// <summary>A remark.</summary>
   Muted,

   /// <summary>Something wrong.</summary>
   Error,

   /// <summary>A caution.</summary>
   Warning,

   /// <summary>Letters of one width.</summary>
   Mono,
}

/// <summary>A text the user reads.</summary>
internal sealed class Label : SystemControl
{
   /// <summary>Creates the text.</summary>
   /// <param name="parent">The window it is in.</param>
   /// <param name="content">The text.</param>
   /// <param name="is_wrapped">Whether it goes on in the next line, rather than being cut off with dots.</param>
   /// <param name="look">How it looks.</param>
   public Label(Element parent, string content = "", bool is_wrapped = false, LabelLook look = LabelLook.Plain) : base(
      parent, "STATIC", content,
      TextCode.STATIC_NO_PREFIX | (is_wrapped ? TextCode.STATIC_BREAKS_WORDS : TextCode.STATIC_END_ELLIPSIS), 0, 0,
      font_of(look))
   {
      text_color = color_of(look);
   }

   /// <summary>The font of a look.</summary>
   public static FontKind font_of(LabelLook look)
   {
      return look switch
      {
         LabelLook.Heading => FontKind.Bold,
         LabelLook.Mono => FontKind.Mono,
         _ => FontKind.Plain,
      };
   }

   /// <summary>A color between that of texts and that of windows.</summary>
   public static uint muted
   {
      get
      {
         const uint HALF_OF_EACH = 0x7F7F7F;
         return (Win32.GetSysColor(SystemCode.COLOR_TEXT) >> 1 & HALF_OF_EACH) +
                (Win32.GetSysColor(SystemCode.COLOR_FACE) >> 1 & HALF_OF_EACH);
      }
   }

   /// <summary>The color of a look, or null for the usual one.</summary>
   public static uint? color_of(LabelLook look)
   {
      // Blue, green, red from the highest byte.
      const uint RED = 0x0000C0;
      const uint BROWN = 0x00509C;
      return look switch
      {
         LabelLook.Muted => muted,
         LabelLook.Error => RED,
         LabelLook.Warning => BROWN,
         _ => null,
      };
   }

   /// <inheritdoc/>
   protected override unsafe void move(Painting.PixelRect at)
   {
      base.move(at);

      // The system keeps the old pixels of a text that grew, though its lines may break elsewhere now.
      Win32.InvalidateRect(handle, null, 1);
   }
}

/// <summary>A button.</summary>
internal class Button : SystemControl
{
   private readonly Action click;

   /// <summary>Creates a button.</summary>
   public Button(Element parent, string label, Action click, uint style = 0, int id = 0) : base(
      parent, "BUTTON", label, WindowStyle.TAB_STOP | ButtonCode.STYLE_WRAPS | style, 0, id)
   {
      this.click = click;
   }

   /// <inheritdoc/>
   public override void on_command(int code)
   {
      if (code == ButtonCode.CLICKED)
      {
         click();
      }
   }
}

/// <summary>A box that is ticked or not, or a button that stays down.</summary>
internal sealed class CheckBox : Button
{
   /// <summary>Creates the box. The program shows the new state, or the box ticks itself.</summary>
   /// <param name="parent">The window it is in.</param>
   /// <param name="label">Its text.</param>
   /// <param name="click">What a click does.</param>
   /// <param name="looks_pushed">Whether it looks like a button that stays down.</param>
   public CheckBox(Element parent, string label, Action click, bool looks_pushed = false) : base(
      parent, label, click, ButtonCode.STYLE_CHECK | (looks_pushed ? ButtonCode.STYLE_LOOKS_PUSHED : 0))
   {
   }

   /// <summary>Whether it is ticked.</summary>
   public bool is_checked
   {
      get => send(ButtonCode.GET_CHECK) != 0;
      set => send(ButtonCode.SET_CHECK, value ? 1 : 0);
   }
}

/// <summary>One of several choices that exclude each other. The arrow keys go from one to the next.</summary>
internal sealed class RadioButton : Button
{
   /// <summary>Creates the choice.</summary>
   /// <param name="parent">The window it is in.</param>
   /// <param name="label">Its text.</param>
   /// <param name="click">What choosing it does.</param>
   /// <param name="is_first">Whether it is the first of the choices.</param>
   public RadioButton(Element parent, string label, Action click, bool is_first) : base(
      parent, label, click, ButtonCode.STYLE_RADIO | (is_first ? WindowStyle.GROUP : 0))
   {
   }

   /// <summary>Whether it is the chosen one.</summary>
   public bool is_checked
   {
      set => send(ButtonCode.SET_CHECK, value ? 1 : 0);
   }
}

/// <summary>What a <see cref="TextBox"/> is for.</summary>
/// <param name="is_multiline">Whether it holds several lines; Enter then starts a new one.</param>
/// <param name="is_mono">Whether its letters have one width.</param>
/// <param name="is_plain">A text that is only read and copied: no frame around it.</param>
internal readonly record struct TextBoxKind(bool is_multiline = false, bool is_mono = false, bool is_plain = false);

/// <summary>A box for text.</summary>
internal sealed unsafe class TextBox : SystemControl
{
   /// <summary>What the system does with a text box's messages.</summary>
   private static nint usual;

   /// <summary>Creates the box.</summary>
   public TextBox(Element parent, string content = "", TextBoxKind kind = default) : base(
      parent, "EDIT", content, style_of(kind), kind.is_plain ? 0 : WindowStyle.EX_CLIENT_EDGE, 0,
      kind.is_mono ? FontKind.Mono : FontKind.Plain)
   {
      is_multiline = kind.is_multiline;
      watch();
   }

   /// <summary>Whether it holds several lines.</summary>
   public bool is_multiline { get; }

   /// <summary>Raised on every letter typed.</summary>
   public event Action? changed;

   /// <summary>Raised when the user goes on to something else, or presses Enter in a box of one line.</summary>
   public event Action? left;

   /// <summary>Whether there is typing that Ctrl+Z can take back.</summary>
   public bool can_undo_typing => send(TextCode.EDIT_CAN_UNDO) != 0;

   /// <summary>Shown while the box is empty and has not got the keyboard. Windows XP's own hints lose the start of
   /// their first letter.</summary>
   public string hint
   {
      get => hint_shown;
      set
      {
         if (hint_shown != value)
         {
            hint_shown = value;
            draw_again();
         }
      }
   }

   private string hint_shown = "";

   /// <summary>Whether it can only be read.</summary>
   public bool is_read_only
   {
      set => send(TextCode.EDIT_SET_READ_ONLY, value ? 1 : 0);
   }

   /// <summary>What it holds, its lines ending in "\n".</summary>
   public string lines
   {
      get => text.Replace("\r\n", "\n");
      set => quietly(() => text = value.Replace("\r\n", "\n").Replace("\n", "\r\n"));
   }

   /// <summary>Selects the whole text, so typing replaces it.</summary>
   public void select_all() => send(TextCode.EDIT_SELECT, 0, -1);

   /// <summary>Takes what is being typed as given, where the keyboard is in a text box.</summary>
   public static void hand_in_typing()
   {
      if (find(Win32.GetFocus()) is TextBox box)
      {
         box.left?.Invoke();
      }
   }

   /// <summary>Forgets what Ctrl+Z could take back, once the typing is taken.</summary>
   public void forget_typing() => send(TextCode.EDIT_FORGET_UNDO);

   /// <inheritdoc/>
   public override bool press_key(int key)
   {
      if (base.press_key(key))
      {
         return true;
      }

      if (key == InputCode.KEY_ENTER && !is_multiline)
      {
         left?.Invoke();
      }

      // A dialog's button for Enter still hears of it.
      return false;
   }

   /// <inheritdoc/>
   public override void on_command(int code)
   {
      if (is_quiet)
      {
         return;
      }

      if (code == TextCode.EDIT_CHANGED)
      {
         changed?.Invoke();
      }
      else if (code == TextCode.EDIT_FOCUS_LOST)
      {
         left?.Invoke();
      }
   }

   /// <summary>Has the box's messages come by here first.</summary>
   private void watch()
   {
      const int PROCEDURE = -4;
      nint before = Win32.SetWindowLongW(handle, PROCEDURE,
                                         (nint)(delegate* unmanaged[Stdcall]<nint, uint, nint, nint, nint>)&receive);

      // It is the same one for every box.
      usual = usual == 0 ? before : usual;
   }

   [UnmanagedCallersOnly(CallConvs = [typeof(CallConvStdcall)])]
   private static nint receive(nint handle, uint message, nint w, nint l)
   {
      nint answer = Win32.CallWindowProcW(usual, handle, message, w, l);

      try
      {
         if (find(handle) is TextBox { hint.Length: > 0 } box)
         {
            box.follow(message);
         }
      }
      catch (Exception problem)
      {
         // An exception cannot travel through the system's code.
         Program.fail(problem);
      }

      return answer;
   }

   private void follow(uint message)
   {
      switch (message)
      {
         case WindowMessage.FOCUS_GOT or WindowMessage.FOCUS_LOST or WindowMessage.SET_TEXT:
            draw_again();
            break;

         case WindowMessage.PAINT when Win32.GetWindowTextLengthW(handle) == 0 && Win32.GetFocus() != handle:
            draw_hint();
            break;
      }
   }

   private void draw_again() => Win32.InvalidateRect(handle, null, 1);

   private void draw_hint()
   {
      Rect room;
      send(TextCode.EDIT_GET_ROOM, 0, (nint)(&room));
      nint context = Win32.GetDC(handle);
      nint old_font = Win32.SelectObject(context, Fonts.get(FontKind.Plain));
      Win32.SetBkMode(context, SystemCode.TRANSPARENT);
      Win32.SetTextColor(context, Label.muted);
      Win32.DrawTextW(context, hint, -1, ref room, SystemCode.TEXT_NO_PREFIX | SystemCode.TEXT_DOTS);
      Win32.SelectObject(context, old_font);
      Win32.ReleaseDC(handle, context);
   }

   private static uint style_of(TextBoxKind kind)
   {
      uint style = kind.is_plain ? TextCode.EDIT_READ_ONLY : WindowStyle.TAB_STOP;
      return !kind.is_multiline
         ? style | TextCode.EDIT_SCROLL_ACROSS
         : style | TextCode.EDIT_MULTILINE | TextCode.EDIT_SCROLL_ALONG | TextCode.EDIT_WANT_RETURN |
           (kind.is_plain ? 0 : WindowStyle.SCROLL_DOWN);
   }
}

/// <summary>A drop-down list.</summary>
internal class ComboBox : SystemControl
{
   /// <summary>Height of the list while it is open.</summary>
   private const int LIST_HEIGHT = 240;

   private readonly bool is_typed;
   private IReadOnlyList<string> offered = [];
   private int chosen = NONE;

   /// <summary>Whether the control holds all that is offered. Until it is used it holds only what is chosen: Windows 10
   /// takes up to a tenth of a second to fill one, and a page may have a dozen.</summary>
   private bool is_filled;

   private bool is_open;

   /// <summary>Whether another entry was marked since the list opened.</summary>
   private bool is_moved;

   /// <summary>What was chosen, and what the box said, when the list opened.</summary>
   private (int selected, string text) at_opening;

   /// <summary>Whether the list is being closed with Escape: nothing the system says meanwhile counts.</summary>
   private bool is_refusing;

   private const int NONE = -1;

   /// <summary>Creates the list.</summary>
   public ComboBox(Element parent, IReadOnlyList<string> choices, uint style = ComboCode.STYLE_LIST) : base(
      parent, "COMBOBOX", "", WindowStyle.TAB_STOP | WindowStyle.SCROLL_DOWN | style)
   {
      is_typed = (style & ComboCode.STYLE_LIST) != ComboCode.STYLE_LIST;
      this.choices = choices;
   }

   /// <summary>Raised when the user chose something.</summary>
   public event Action? changed;

   /// <summary>Raised when the user closes the list or goes on to something else.</summary>
   public event Action? left;

   /// <summary>Opens the list.</summary>
   public void open()
   {
      fill();
      send(ComboCode.OPEN, 1);
   }

   /// <summary>What it offers.</summary>
   public IReadOnlyList<string> choices
   {
      get => offered;
      set
      {
         if (offered.SequenceEqual(value))
         {
            return;
         }

         offered = value;
         chosen = NONE;
         is_filled = false;
         send(ComboCode.RESET);

         if (has_focus)
         {
            fill();
         }
      }
   }

   /// <summary>The position of what is chosen, or -1.</summary>
   public int selected
   {
      get => is_refusing ? at_opening.selected : is_filled ? (int)send(ComboCode.GET_SELECTION) : chosen;
      set
      {
         if (is_filled)
         {
            send(ComboCode.SELECT, value);
         }
         else if (value != chosen)
         {
            chosen = value < offered.Count ? value : NONE;
            send(ComboCode.RESET);

            if (chosen >= 0)
            {
               Win32.send_text(handle, ComboCode.ADD, 0, offered[chosen]);
               send(ComboCode.SELECT);
            }
         }
      }
   }

   /// <summary>What is chosen, or null.</summary>
   public string? selected_text
   {
      get => selected >= 0 ? offered[selected] : null;
      set => selected = value is null ? -1 : offered.ToList().IndexOf(value);
   }

   /// <inheritdoc/>
   protected override void move(Painting.PixelRect at) => base.move(at with { h = at.h + LIST_HEIGHT });

   /// <inheritdoc/>
   public override bool press_key(int key)
   {
      if (key != InputCode.KEY_ESCAPE || !is_open)
      {
         return base.press_key(key);
      }

      // The system would keep the entry that the arrow keys marked, and Windows XP puts it back while the list closes.
      is_refusing = true;
      send(ComboCode.OPEN);
      is_refusing = false;
      (is_open, is_moved) = (false, false);
      selected = at_opening.selected;

      if (is_typed)
      {
         text = at_opening.text;
      }

      return true;
   }

   /// <inheritdoc/>
   public override void on_command(int code)
   {
      switch (code)
      {
         case ComboCode.FOCUS_GOT:
            fill();
            break;

         case ComboCode.OPENS:
            fill();
            (is_open, is_moved) = (true, false);
            at_opening = (selected, is_typed ? text : "");
            break;

         case ComboCode.SELECTION_CHANGED when is_refusing:
            break;

         case ComboCode.SELECTION_CHANGED when is_open:
            // The arrow keys only look through an open list.
            is_moved = true;
            break;

         case ComboCode.SELECTION_CHANGED:
            on_picked();
            break;

         case ComboCode.CLOSED:
            is_open = false;
            left?.Invoke();

            if (is_moved && !is_refusing)
            {
               // A page that changes its lists in answer would do so while the system is still closing this one.
               MessageLoop.later(report_picked);
            }

            break;

         case ComboCode.FOCUS_LOST:
            left?.Invoke();
            break;
      }
   }

   /// <summary>The user chose something.</summary>
   protected virtual void on_picked() => changed?.Invoke();

   private void report_picked()
   {
      // The list may have gone with its page meanwhile.
      if (find(handle) == this)
      {
         on_picked();
      }
   }

   /// <summary>Puts all that is offered into the control, if that hasn't happened yet.</summary>
   protected void fill()
   {
      if (is_filled)
      {
         return;
      }

      string typed = is_typed ? text : "";
      is_filled = true;
      send(WindowMessage.SET_REDRAW, 0);
      send(ComboCode.RESET);

      foreach (string choice in offered)
      {
         Win32.send_text(handle, ComboCode.ADD, 0, choice);
      }

      send(ComboCode.SELECT, chosen);
      send(WindowMessage.SET_REDRAW, 1);
      invalidate();

      // Long names may be wider than the box.
      const int LOOKED_AT = 200;
      const int EDGE = 24;
      int widest = offered.Take(LOOKED_AT).Select(choice => Fonts.measure(choice).w).DefaultIfEmpty().Max();
      send(ComboCode.SET_LIST_WIDTH, widest + EDGE);

      if (is_typed)
      {
         // Filling the list empties the box.
         const nint FROM_START_TO_END = -0x10000;
         text = typed;
         send(ComboCode.SELECT_TEXT, 0, FROM_START_TO_END);
      }
   }

   private unsafe void invalidate() => Win32.InvalidateRect(handle, null, 1);
}

/// <summary>A box for text that offers some, in a list that opens.</summary>
internal sealed class SuggestBox : ComboBox
{
   private IReadOnlyList<string> known = [];

   /// <summary>Creates the box.</summary>
   public SuggestBox(Element parent) : base(parent, [], ComboCode.STYLE_TYPED | ComboCode.STYLE_SCROLL_ACROSS)
   {
   }

   /// <summary>Raised when a text was picked, or when typing ended with Enter or by leaving the box.</summary>
   public event Action<string>? given;

   /// <summary>The texts it offers.</summary>
   public IReadOnlyList<string> suggestions
   {
      set
      {
         known = value;
         offer("");
      }
   }

   /// <inheritdoc/>
   public override bool press_key(int key)
   {
      if (key == InputCode.KEY_ENTER)
      {
         given?.Invoke(text);
      }

      return base.press_key(key);
   }

   /// <inheritdoc/>
   public override void on_command(int code)
   {
      if (code == ComboCode.OPENS)
      {
         offer(text);
      }

      base.on_command(code);

      if (code == ComboCode.FOCUS_LOST)
      {
         given?.Invoke(text);
      }
   }

   /// <inheritdoc/>
   protected override void on_picked()
   {
      if (selected >= 0)
      {
         given?.Invoke(choices[selected]);
      }
   }

   /// <summary>Offers the texts with what is typed in them; all of them once the text is one of them.</summary>
   private void offer(string typed)
   {
      List<string> fitting = known.Where(t => t.Contains(typed, StringComparison.OrdinalIgnoreCase)).ToList();
      choices = fitting.Count == 0 || known.Contains(typed) ? known : fitting;

      // Filling the list empties the box.
      text = typed;
   }
}

/// <summary>A bar the user drags to a whole number.</summary>
internal sealed class Slider : SystemControl
{
   private int shown;

   /// <summary>Creates the bar.</summary>
   public Slider(Element parent) : base(parent, "msctls_trackbar32", "",
                                        WindowStyle.TAB_STOP | SliderCode.STYLE_NO_TICKS)
   {
   }

   /// <summary>Raised while it is dragged.</summary>
   public event Action<int>? changed;

   /// <summary>Shows a number between two others.</summary>
   public void show(int value, int lowest, int highest)
   {
      const int PAGES = 10;
      shown = value;
      send(SliderCode.SET_LOWEST, 0, lowest);
      send(SliderCode.SET_HIGHEST, 1, highest);
      send(SliderCode.SET_PAGE, 0, Math.Max(1, (highest - lowest) / PAGES));

      if (send(SliderCode.GET) != value)
      {
         send(SliderCode.SET, 1, value);
      }
   }

   /// <inheritdoc/>
   public override void on_scroll()
   {
      int value = (int)send(SliderCode.GET);

      if (value != shown)
      {
         shown = value;
         changed?.Invoke(value);
      }
   }
}
