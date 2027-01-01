using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Panels;

namespace Agate.App.Controls;

/// <summary>An editor for source text with colors, and line numbers beside it.</summary>
internal sealed unsafe class CodeBox : Window
{
   private const string EDITOR_LIBRARY = "riched20.dll";
   private const int NUMBER_WIDTH = 44;

   /// <summary>Letters of a word typed before others like it are offered.</summary>
   private const int LETTERS_BEFORE_WORDS = 2;

   /// <summary>The typing is taken after a pause this long.</summary>
   private static readonly TimeSpan pause = TimeSpan.FromMilliseconds(400);

   private static nint library;

   private readonly Editor editor;
   private readonly WordList words;
   private readonly Tips notes;
   private CodeField field = new("", _ => { }, _ => []);
   private nint timer;
   private bool is_shown;

   /// <summary>The place in the text the note is about, or -1.</summary>
   private int noted = -1;

   /// <summary>The text and the colors in the box, to change only what differs.</summary>
   private string colored_text = "";
   private IReadOnlyList<TextSpan> colored = [];

   /// <summary>The part of the text that has its colors: each part gets them once it is seen.</summary>
   private (int start, int end) ready;

   /// <summary>Creates the editor.</summary>
   public CodeBox(Element parent) : base(parent)
   {
      if (library == 0)
      {
         library = Win32.LoadLibraryW(EDITOR_LIBRARY);
      }

      editor = new Editor(this);
      words = new WordList(this);
      notes = new Tips(this);
      editor.typed += () =>
      {
         wait_for_pause();
         complete(false);
      };
      editor.scrolled += () =>
      {
         number_lines();
         color_seen();
      };
      editor.gone += () =>
      {
         words.hide();
         commit();
      };
      editor.mouse_moved += explain;
      editor.key_pressed = use_key;
   }

   /// <summary>Whether typing waits to be taken.</summary>
   private bool is_typing => timer != 0;

   /// <summary>Shows a text.</summary>
   public void show(CodeField wanted)
   {
      CodeField old = field;
      field = wanted;

      if (!is_typing && editor.source != wanted.text)
      {
         editor.source = wanted.text;
         colored_text = "";
         colored = [];
         ready = default;
      }

      color();
      editor.is_read_only = wanted.read_only || !wanted.enabled;
      number_lines();

      if (wanted.goto_line > 0 && old.goto_request != wanted.goto_request)
      {
         editor.go_to(wanted.goto_line, wanted.goto_column);
      }

      // The number is only another one if there was one before.
      if (is_shown && !wanted.read_only && old.insert_request != wanted.insert_request)
      {
         TextRange marked = editor.selection;
         editor.replace(marked.start, marked.end, wanted.insert_text);
         words.hide();
         editor.take_focus();
      }

      is_shown = true;
   }

   /// <summary>Takes what was typed since the last pause.</summary>
   public void commit()
   {
      stop_waiting();
      string typed = editor.source;

      if (typed != field.text && !field.read_only)
      {
         field.commit(typed);
      }
   }

   /// <summary>Lets go of what was typed, when the editor goes.</summary>
   public void stop_waiting()
   {
      MessageLoop.stop_timer(timer);
      timer = 0;
   }

   /// <inheritdoc/>
   protected override void arrange(int w, int h)
   {
      editor.place(new PixelRect(NUMBER_WIDTH, 0, Math.Max(0, w - NUMBER_WIDTH), h));
      number_lines();
      color_seen();
   }

   /// <inheritdoc/>
   protected override nint? on_message(uint message, nint w, nint l)
   {
      if (message != WindowMessage.PAINT)
      {
         return null;
      }

      nint context = Win32.BeginPaint(handle, out PaintInfo request);
      draw_numbers(context);
      Win32.EndPaint(handle, request);
      return 0;
   }

   /// <summary>Has the line numbers written again.</summary>
   private void number_lines() => Win32.InvalidateRect(handle, null, 1);

   private void wait_for_pause()
   {
      stop_waiting();
      timer = MessageLoop.start_timer(pause, commit);
      number_lines();
   }

   private bool use_key(int key)
   {
      if (key == InputCode.KEY_SPACE && is_control_held)
      {
         complete(true);
         return true;
      }

      if (words.take_key(key))
      {
         return true;
      }

      // Pasted text comes without the look it had elsewhere.
      if (key == 'V' && is_control_held || key == InputCode.KEY_INSERT && is_shift_held)
      {
         editor.paste();
         return true;
      }

      // Undo is the document's, which also knows of changes made elsewhere: it has to have the last typing.
      if (key is 'Z' or 'Y' && is_control_held)
      {
         commit();
      }

      return false;
   }

   private void draw_numbers(nint context)
   {
      const int GAP = 6;
      (_, int h) = inner_size;
      int line_height = Math.Max(1, Fonts.measure("0", FontKind.Mono).h);
      nint old_font = Win32.SelectObject(context, Fonts.get(FontKind.Mono));
      Win32.SetBkMode(context, SystemCode.TRANSPARENT);
      Win32.SetTextColor(context, Label.muted);

      foreach ((int line, int top) in editor.visible_lines(h))
      {
         Rect rect = new() { left = 0, top = top, right = NUMBER_WIDTH - GAP, bottom = top + line_height };
         Win32.DrawTextW(context, line.ToString(), -1, ref rect, SystemCode.TEXT_ONE_LINE | SystemCode.TEXT_RIGHT);
      }

      Win32.SelectObject(context, old_font);
   }

   // -- colors ----------------------------------------------------------------------------------------------------

   private void color()
   {
      string source = editor.source;
      IReadOnlyList<TextSpan> spans = field.color(source);

      if (source == colored_text && spans.SequenceEqual(colored))
      {
         return;
      }

      // The note on the screen may be about an error that is gone.
      noted = -1;
      notes.set(editor.handle, null);

      (int start, int end) = changed_part(source, spans);
      int shift = source.Length - colored_text.Length;
      colored_text = source;
      colored = spans;

      // What is behind the change moved with it.
      ready = (Math.Min(ready.start, start), ready.end >= end - shift ? ready.end + shift : Math.Min(ready.end, start));
      ready = (ready.start, Math.Max(ready.start, ready.end));
      color(Math.Max(start, ready.start), Math.Min(end, ready.end));
      color_seen();
   }

   /// <summary>Colors the part of the text on the screen, unless it has its colors.</summary>
   private void color_seen()
   {
      if (editor.source_length != colored_text.Length)
      {
         // Something was typed and is not taken yet: the places are not the ones known here.
         return;
      }

      (int start, int end) = editor.seen_part(inner_size.h);
      end = Math.Min(end, colored_text.Length);

      if (start >= ready.start && end <= ready.end)
      {
         return;
      }

      color(start, end);
      bool is_joined = start <= ready.end && end >= ready.start;
      ready = is_joined ? (Math.Min(start, ready.start), Math.Max(end, ready.end)) : (start, end);
   }

   private void color(int start, int end)
   {
      if (end <= start)
      {
         return;
      }

      editor.without_showing(() =>
      {
         editor.format(start, end, Win32.GetSysColor(SystemCode.COLOR_TEXT), false);

         foreach (TextSpan span in colored.Where(s => s.start < end && s.start + s.length > start))
         {
            editor.format(span.start, span.start + span.length, color_of(span.kind), span.kind == SpanKind.Error);
         }
      });
   }

   /// <summary>The part of a text whose colors are not the ones on the screen.</summary>
   private (int start, int end) changed_part(string source, IReadOnlyList<TextSpan> spans)
   {
      int same = Math.Min(source.AsSpan().CommonPrefixLength(colored_text), source.Length);
      int same_spans = spans.Zip(colored).TakeWhile(pair => pair.First == pair.Second).Count();
      int start = same;

      if (same_spans < spans.Count)
      {
         start = Math.Min(start, spans[same_spans].start);
      }

      if (same_spans < colored.Count)
      {
         start = Math.Min(start, colored[same_spans].start);
      }

      // From the end, places count from the end: typing moves everything behind it.
      int shift = source.Length - colored_text.Length;
      int end = source.Length;
      int most = Math.Min(source.Length, colored_text.Length) - Math.Min(start, colored_text.Length);
      int same_end = 0;

      while (same_end < most && source[^(same_end + 1)] == colored_text[^(same_end + 1)])
      {
         same_end++;
      }

      end -= same_end;

      for (int i = 1; i <= Math.Max(spans.Count, colored.Count); i++)
      {
         TextSpan? now = i <= spans.Count ? spans[^i] : null;
         TextSpan? before = i <= colored.Count ? colored[^i] with { start = colored[^i].start + shift } : null;

         if (now != before)
         {
            end = Math.Max(end, Math.Max(end_of(now), end_of(before)));
            break;
         }
      }

      return (Math.Clamp(start, 0, source.Length), Math.Clamp(end, start, source.Length));
   }

   private static int end_of(TextSpan? span) => span is TextSpan s ? s.start + s.length : 0;

   private static uint color_of(SpanKind kind)
   {
      return Dialogs.to_system(MapPainter.parse(kind switch
      {
         SpanKind.Keyword => "#0000c0",
         SpanKind.Command => "#795e26",
         SpanKind.Text => "#a31515",
         SpanKind.Number => "#098658",
         SpanKind.Comment => "#007000",
         SpanKind.Error => "#d00000",
         _ => "#001080",
      }));
   }

   /// <summary>Offers the words that may follow: always when asked for, else once a word has begun.</summary>
   private void complete(bool is_asked)
   {
      if (field.complete is null || field.read_only)
      {
         return;
      }

      string source = editor.source;
      int cursor = Math.Min(editor.selection.start, source.Length);

      if (!is_asked && (cursor < 1 || !is_word(source[cursor - 1])) ||
          field.complete(source, cursor) is not (int start, { Count: > 0 } offered) ||
          !is_asked && cursor - start < LETTERS_BEFORE_WORDS)
      {
         words.hide();
         return;
      }

      Point at = editor.place_of(cursor);
      Win32.ClientToScreen(editor.handle, ref at);
      words.show(offered, at, Fonts.measure("0", FontKind.Mono).h, word =>
      {
         editor.replace(start, editor.selection.start, word);

         // Putting it in counts as typing, which offers words.
         words.hide();
      });
   }

   private static bool is_word(char letter) => char.IsLetterOrDigit(letter) || letter == '_';

   /// <summary>Has a note come up about the text under the mouse.</summary>
   private void explain(Point mouse)
   {
      if (field.help is null)
      {
         return;
      }

      Win32.ScreenToClient(editor.handle, ref mouse);
      int place = editor.character_at(mouse);

      if (place != noted)
      {
         noted = place;
         notes.set(editor.handle, field.help(editor.source, place));
      }
   }

   /// <summary>The system's editor for formatted text.</summary>
   private sealed class Editor : SystemControl
   {
      private const uint STYLE = WindowStyle.TAB_STOP | WindowStyle.SCROLL_DOWN | WindowStyle.SCROLL_ACROSS |
                                 TextCode.EDIT_MULTILINE | TextCode.EDIT_SCROLL_ALONG | TextCode.EDIT_SCROLL_ACROSS |
                                 TextCode.EDIT_WANT_RETURN;

      public Editor(Element parent) : base(parent, "RichEdit20W", "", STYLE, WindowStyle.EX_CLIENT_EDGE, 0,
                                           FontKind.Mono)
      {
         const nint LONGEST = int.MaxValue - 1;
         send(RichCode.SET_LIMIT, 0, LONGEST);
         send(RichCode.SET_EVENTS, 0, (nint)(RichCode.HEARS_CHANGES | RichCode.HEARS_SCROLLING));

         // Taking typing back is the document's work.
         send(RichCode.SET_UNDO_LIMIT);
      }

      /// <summary>Raised on every letter typed.</summary>
      public event Action? typed;

      /// <summary>Raised when other lines are seen.</summary>
      public event Action? scrolled;

      /// <summary>Raised when the user goes on to something else.</summary>
      public event Action? gone;

      /// <summary>Raised with the mouse's place on the screen.</summary>
      public event Action<Point>? mouse_moved;

      /// <summary>The length of the text.</summary>
      public int source_length
      {
         get
         {
            LengthReading count = new() { flags = RichCode.COUNT_CHARACTERS, code_page = RichCode.UNICODE };
            return (int)send(RichCode.GET_LENGTH, (nint)(&count));
         }
      }

      /// <summary>The text, its lines ending in "\n".</summary>
      public string source
      {
         get
         {
            char[] letters = new char[source_length + 1];
            TextReading reading = new()
            {
               bytes = (uint)(letters.Length * sizeof(char)), code_page = RichCode.UNICODE,
            };

            fixed (char* start = letters)
            {
               int length = (int)send(RichCode.GET_TEXT, (nint)(&reading), (nint)start);
               return new string(start, 0, length).Replace("\r\n", "\n").Replace('\r', '\n');
            }
         }
         set
         {
            Point scroll = new();
            TextRange cursor = selection;
            send(RichCode.GET_SCROLL, 0, (nint)(&scroll));
            without_events(() => Win32.SetWindowTextW(handle, value.Replace("\n", "\r\n")));
            selection = cursor;
            send(RichCode.SET_SCROLL, 0, (nint)(&scroll));
         }
      }

      /// <summary>The marked part, or the cursor's place twice.</summary>
      public TextRange selection
      {
         get
         {
            TextRange range;
            send(RichCode.GET_SELECTION, 0, (nint)(&range));
            return range;
         }
         set => send(RichCode.SET_SELECTION, 0, (nint)(&value));
      }

      /// <summary>Whether it can only be read.</summary>
      public bool is_read_only
      {
         set => send(TextCode.EDIT_SET_READ_ONLY, value ? 1 : 0);
      }

      /// <summary>Changes how the text looks without showing each step or moving the cursor.</summary>
      public void without_showing(Action change)
      {
         TextRange cursor = selection;
         Point scroll = new();
         send(RichCode.GET_SCROLL, 0, (nint)(&scroll));
         send(WindowMessage.SET_REDRAW, 0);
         without_events(change);
         selection = cursor;
         send(RichCode.SET_SCROLL, 0, (nint)(&scroll));
         send(WindowMessage.SET_REDRAW, 1);
         Win32.InvalidateRect(handle, null, 0);
      }

      /// <summary>Changes how a part of the text looks.</summary>
      public void format(int start, int end, uint color, bool is_underlined)
      {
         selection = new TextRange { start = start, end = end };
         LetterFormat look = new()
         {
            size = (uint)sizeof(LetterFormat),
            mask = RichCode.FORMAT_COLOR | RichCode.FORMAT_UNDERLINE,
            effects = is_underlined ? RichCode.FORMAT_UNDERLINE : 0,
            color = color,
         };
         send(RichCode.SET_FORMAT, (nint)RichCode.FORMAT_SELECTION, (nint)(&look));
      }

      /// <summary>Puts a text in the place of a part, as if it was typed.</summary>
      public void replace(int start, int end, string word)
      {
         selection = new TextRange { start = start, end = end };
         Win32.send_text(handle, RichCode.REPLACE_SELECTION, 1, word);
      }

      /// <summary>Puts the clipboard's text in, without its look.</summary>
      public void paste() => send(RichCode.PASTE_AS, (nint)SystemCode.CLIPBOARD_TEXT);

      /// <summary>The letter at a place in the editor's pixels.</summary>
      public int character_at(Point place) => (int)send(RichCode.CHARACTER_AT, 0, (nint)(&place));

      /// <inheritdoc/>
      public override void see_mouse(in Message message) => mouse_moved?.Invoke(message.point);

      /// <summary>Goes to a line and a column in it, both counted from 1.</summary>
      public void go_to(int line, int column)
      {
         int start = (int)send(RichCode.LINE_START, line - 1);

         if (start >= 0)
         {
            int next = (int)send(RichCode.LINE_START, line);
            int end = next < 0 ? source_length : next - 1;
            start = Math.Clamp(start + column - 1, start, Math.Max(start, end));
            selection = new TextRange { start = start, end = start };
            send(RichCode.SCROLL_TO_CURSOR);
            take_focus();
         }
      }

      /// <summary>Where a letter is on the screen, in the editor's pixels.</summary>
      public Point place_of(int character)
      {
         Point at;
         send(RichCode.PLACE_OF_CHARACTER, (nint)(&at), character);
         return at;
      }

      /// <summary>The part of the text on the screen, whole lines.</summary>
      public (int start, int end) seen_part(int h)
      {
         int first = (int)send(RichCode.FIRST_LINE);
         int after = first + h / Math.Max(1, Fonts.measure("0", FontKind.Mono).h) + 1;
         int end = (int)send(RichCode.LINE_START, after);
         return ((int)send(RichCode.LINE_START, first), end < 0 ? int.MaxValue : end);
      }

      /// <summary>The lines on the screen, counted from 1, and where each begins.</summary>
      public IEnumerable<(int line, int top)> visible_lines(int h)
      {
         List<(int line, int top)> lines = [];
         int count = (int)send(RichCode.LINE_COUNT);

         for (int line = (int)send(RichCode.FIRST_LINE); line < count; line++)
         {
            const int FRAME = 2;
            int top = place_of((int)send(RichCode.LINE_START, line)).y + FRAME;

            if (top >= h)
            {
               break;
            }

            lines.Add((line + 1, top));
         }

         return lines;
      }

      /// <inheritdoc/>
      public override void on_command(int code)
      {
         switch (code)
         {
            case TextCode.EDIT_CHANGED when !is_quiet:
               typed?.Invoke();
               break;

            case RichCode.SCROLLED_DOWN or TextCode.EDIT_CHANGED:
               scrolled?.Invoke();
               break;

            case TextCode.EDIT_FOCUS_LOST:
               gone?.Invoke();
               break;
         }
      }

      private void without_events(Action change)
      {
         send(RichCode.SET_EVENTS);
         quietly(change);
         send(RichCode.SET_EVENTS, 0, (nint)(RichCode.HEARS_CHANGES | RichCode.HEARS_SCROLLING));
      }
   }
}
