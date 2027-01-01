using Jade.Core.Assets.Texts;
using Jade.Core.Compilers.Assets;
using Jade.Core.Text;

namespace Jade.Core.Assets.Boxes;

/// <summary>What a window waits for.</summary>
public enum WindowPause
{
   /// <summary>Nothing: it types, or it is done.</summary>
   None,

   /// <summary>A button, then it goes on.</summary>
   Prompt,

   /// <summary>A button, then it clears.</summary>
   Page,

   /// <summary>A button, then it scrolls a line.</summary>
   Scroll,

   /// <summary>The end of a scroll.</summary>
   Scrolling,

   /// <summary>A button, without an arrow.</summary>
   Button,

   /// <summary>Some frames.</summary>
   Frames,

   /// <summary>The end of a sound.</summary>
   Sound,
}

/// <summary>A sound a text asks for.</summary>
/// <param name="frame">The frame.</param>
/// <param name="name">The control: se, bgm, pause_music or resume_music.</param>
/// <param name="argument">The sound's number.</param>
public readonly record struct TextSound(int frame, string name, int argument);

/// <summary>A window that types texts pixel by pixel, frame by frame, as the engine's does.</summary>
public sealed class TextWindow
{
   private const int ARROW_BLINK_FRAMES = 16;
   private const int BLINK_PHASES = 2;
   private const int MAX_CODES_PER_FRAME = 4096;
   private const int ARROW_WIDTH = TextBoxCompiler.ARROW_WIDTH;
   private const int PIXEL_BITS = 4;
   private const int PIXEL_MASK = 15;
   private const int BYTE_BITS = 8;
   private const int BACKGROUND_AT = TextCodes.CONTROL_HEAD + 1;
   private const int SHADOW_AT = TextCodes.CONTROL_HEAD + 2;

   private static readonly Dictionary<int, string> control_names =
      TextCodes.CONTROLS.ToDictionary(entry => entry.Value.code, entry => entry.Key);

   private readonly TextWindowSettings c;
   private readonly CompiledFont font;
   private readonly IReadOnlyDictionary<int, CompiledFont> fonts;
   private readonly IReadOnlyDictionary<int, IReadOnlyList<int>> placeholders;
   private readonly int sound_frames;
   private readonly bool open;

   private IReadOnlyList<int>? source;
   private int place;
   private (IReadOnlyList<int> source, int place)? resume;
   private int pen_x;
   private int line_y;
   private int line;
   private int ink;
   private int shadow;
   private int background;
   private int frames;
   private CompiledFont glyphs;
   private int scrolled;
   private int blink;
   private bool arrow_shown;
   private int arrow_step;
   private int arrow_wait;
   private bool instant;
   private bool is_sped_up;
   private int start_x;
   private int start_y;
   private int min_spacing;
   private int sound_left;
   private int sound_frame;

   /// <summary>Opens a window.</summary>
   /// <param name="settings">Its settings.</param>
   /// <param name="font">Its font.</param>
   /// <param name="fonts">The fonts texts can switch to, by number.</param>
   /// <param name="placeholders">What placeholders stand for.</param>
   /// <param name="sound_frames">Frames a sound effect plays.</param>
   public TextWindow(TextWindowSettings settings, CompiledFont font,
                     IReadOnlyDictionary<int, CompiledFont>? fonts = null,
                     IReadOnlyDictionary<int, IReadOnlyList<int>>? placeholders = null, int sound_frames = 0)
   {
      (c, this.font, glyphs, this.sound_frames) = (settings, font, font, Math.Max(0, sound_frames));
      this.fonts = fonts ?? new Dictionary<int, CompiledFont>();
      this.placeholders = placeholders ?? new Dictionary<int, IReadOnlyList<int>>();
      int columns = Math.Max(0, settings.width);
      int rows = Math.Max(0, settings.height);

      // Only the rows for which there are tiles.
      rows = (long)columns * rows > BoxLimits.MAX_TILES ? BoxLimits.MAX_TILES / Math.Max(columns, 1) : rows;
      (width, height) = (columns * BoxLimits.TILE, rows * BoxLimits.TILE);
      pixels = new byte[width * height];
      open = width > 0 && height > 0;
      (start_x, start_y) = (settings.left, settings.top);
      (ink, shadow, background) = (settings.ink, settings.shadow, settings.background);
      clear_all();
   }

   /// <summary>Pixels across.</summary>
   public int width { get; }

   /// <summary>Pixels down.</summary>
   public int height { get; }

   /// <summary>Its pixels: palette entries, row by row.</summary>
   public byte[] pixels { get; }

   /// <summary>The background's palette entry in its settings.</summary>
   public int paper => c.background;

   /// <summary>What it waits for.</summary>
   public WindowPause pause { get; private set; }

   /// <summary>Frames until the next letter.</summary>
   public int timer { get; private set; }

   /// <summary>Frames left before the first code is read.</summary>
   public int lead { get; private set; }

   /// <summary>How it types.</summary>
   public TypingMode typing => c.typing;

   /// <summary>The sounds asked for so far.</summary>
   public List<TextSound> sounds { get; } = [];

   /// <summary>Whether it types or waits.</summary>
   public bool is_busy => open && (source is not null || pause != WindowPause.None);

   /// <summary>Whether it waits for a button.</summary>
   public bool is_waiting => open && (has_arrow || pause == WindowPause.Button);

   /// <summary>Whether it reads codes now.</summary>
   public bool is_reading => source is not null && pause == WindowPause.None;

   private bool has_arrow => pause is WindowPause.Prompt or WindowPause.Page or WindowPause.Scroll;

   // -- typing ------------------------------------------------------------------------------------------------------

   /// <summary>Starts a text in the cleared window.</summary>
   public void print(IReadOnlyList<int> codes)
   {
      if (!open)
      {
         return;
      }

      (ink, shadow, background) = (c.ink, c.shadow, c.background);
      (start_x, start_y, min_spacing) = (c.left, c.top, 0);
      clear_all();
      (source, place, resume) = (codes, 0, null);
      (pause, timer, lead, is_sped_up) = (WindowPause.None, 0, c.lead_frames, false);
      (glyphs, arrow_step, arrow_wait) = (font, 0, 0);
      instant = typing == TypingMode.Interval && c.frames_per_char == 0;

      if (instant)
      {
         type(true);
      }
   }

   /// <summary>Goes on by a frame.</summary>
   /// <param name="is_pressed">Whether a button went down.</param>
   /// <param name="is_held">Whether one is down.</param>
   public void update(bool is_pressed, bool is_held)
   {
      if (!open)
      {
         return;
      }

      sound_frame++;
      sound_left = Math.Max(0, sound_left - 1);

      if (typing == TypingMode.Counter)
      {
         counter_frame(is_pressed, is_held);
         return;
      }

      bool did_sound_end = interval_pause(is_pressed);

      if (!is_reading || did_sound_end)
      {
         return;
      }

      if (instant || is_held)
      {
         type(true);
      }
      else if (timer > 0)
      {
         timer--;
      }
      else
      {
         type(false);
         timer = Math.Max(c.frames_per_char - 1, 0);
      }
   }

   /// <summary>Handles what a window with a fixed typing speed waits for.</summary>
   /// <returns>Whether a sound ended this frame; the text goes on in the next one.</returns>
   private bool interval_pause(bool is_pressed)
   {
      switch (pause)
      {
         case WindowPause.Prompt or WindowPause.Page or WindowPause.Scroll:
            wait_with_arrow(is_pressed);
            break;

         case WindowPause.Button when is_pressed:
            pause = WindowPause.None;
            break;

         case WindowPause.Scrolling:
            scroll_pixels();

            if (scrolled >= font.line_height)
            {
               pause = WindowPause.None;
               pen_x = start_x;
            }

            break;

         case WindowPause.Frames:
            frames = Math.Max(0, frames - 1);
            pause = frames == 0 ? WindowPause.None : pause;
            break;

         case WindowPause.Sound when sound_left == 0:
            pause = WindowPause.None;
            return true;
      }

      return false;
   }

   private void counter_frame(bool is_pressed, bool is_held)
   {
      if (lead > 0)
      {
         lead--;
         return;
      }

      bool is_rushing = c.speedup == SpeedupMode.Rest && is_held;

      for (int reads = 0; reads < MAX_CODES_PER_FRAME; reads++)
      {
         if (pause != WindowPause.None)
         {
            counter_pause(is_pressed);
            return;
         }

         if (source is null || counts(is_pressed, is_held, is_rushing))
         {
            return;
         }

         int code = code_at();

         // Going into and out of a placeholder's text takes no time.
         if (code == TextCodes.END && resume is not null)
         {
            end_or_resume();
            continue;
         }

         if (is_field())
         {
            expand();
            continue;
         }

         timer = c.char_delay;

         if (code == TextCodes.END)
         {
            end_or_resume();
            return;
         }

         if (does_counted_code_end_frame(code, is_rushing))
         {
            return;
         }
      }
   }

   private void counter_pause(bool is_pressed)
   {
      bool is_over = false;

      switch (pause)
      {
         case WindowPause.Frames:
            is_over = frames == 0;
            frames = Math.Max(0, frames - 1);
            break;

         case WindowPause.Button:
            is_over = is_pressed;
            break;

         case WindowPause.Scrolling:
            is_over = scroll_pixels();
            break;

         case WindowPause.Sound:
            is_over = sound_left == 0;
            break;

         default:
            wait_with_arrow(is_pressed);
            break;
      }

      if (is_over)
      {
         pause = WindowPause.None;
      }
   }

   /// <summary>Runs the counter between two codes.</summary>
   /// <returns>Whether it still ran.</returns>
   private bool counts(bool is_pressed, bool is_held, bool is_rushing)
   {
      if (c.speedup == SpeedupMode.PerFrame && is_held && is_sped_up)
      {
         timer = 0;
      }

      if (timer == 0 || c.char_delay == 0 || is_rushing)
      {
         return false;
      }

      timer--;

      if (c.speedup == SpeedupMode.PerFrame && is_pressed)
      {
         (is_sped_up, timer) = (true, 0);
      }

      return true;
   }

   private bool does_counted_code_end_frame(int code, bool is_rushing)
   {
      if (code is TextCodes.CONTROL or TextCodes.PLACEHOLDER)
      {
         bool is_drawn = read_escape(code);

         if (pause is WindowPause.Button or WindowPause.Scroll or WindowPause.Sound)
         {
            blink = 0;
            return true;
         }

         return is_drawn && !is_rushing;
      }

      place++;

      switch (code)
      {
         case TextCodes.NEWLINE:
            new_line();
            return false;

         case TextCodes.PROMPT or TextCodes.PAGE_BREAK:
            pause = code == TextCodes.PROMPT ? WindowPause.Prompt : WindowPause.Page;
            blink = 0;
            return true;

         default:
            type_glyph(code);
            return !is_rushing;
      }
   }

   private void type(bool all)
   {
      while (is_reading)
      {
         int code = code_at();

         if (code == TextCodes.END)
         {
            if (!end_or_resume())
            {
               return;
            }

            continue;
         }

         if (is_field())
         {
            expand();
            continue;
         }

         if (code is TextCodes.CONTROL or TextCodes.PLACEHOLDER)
         {
            if (read_escape(code) && !all)
            {
               return;
            }

            continue;
         }

         place++;

         switch (code)
         {
            case TextCodes.NEWLINE:
               new_line();
               continue;

            case TextCodes.PROMPT or TextCodes.PAGE_BREAK:
               pause = code == TextCodes.PROMPT ? WindowPause.Prompt : WindowPause.Page;
               return;
         }

         type_glyph(code);

         if (!all)
         {
            return;
         }
      }
   }

   // -- codes -------------------------------------------------------------------------------------------------------

   private int code_at(int ahead = 0)
   {
      return source is not null && place + ahead < source.Count ? source[place + ahead] : TextCodes.END;
   }

   private bool is_field()
   {
      return code_at() == TextCodes.PLACEHOLDER && code_at(1) is >= TextCodes.FIRST_FIELD and <= TextCodes.LAST_FIELD &&
             resume is null;
   }

   private void expand()
   {
      IReadOnlyList<int> text = placeholders.GetValueOrDefault(code_at(1)) ?? [];
      resume = (source!, place + TextCodes.PLACEHOLDER_CODES);
      (source, place) = (text, 0);
   }

   private bool end_or_resume()
   {
      if (resume is (IReadOnlyList<int> text, int at))
      {
         (source, place, resume) = (text, at, null);
         return true;
      }

      source = null;
      return false;
   }

   /// <summary>Does what a control says and goes past it.</summary>
   /// <returns>Whether it drew as a glyph does.</returns>
   private bool read_escape(int code)
   {
      bool is_drawn = code == TextCodes.CONTROL && code_at(1) != TextCodes.END && control();
      place += escape_length();
      return is_drawn;
   }

   private int escape_length()
   {
      if (code_at(1) == TextCodes.END)
      {
         return 1;
      }

      int length = TextCodes.CONTROL_HEAD +
                   (code_at() == TextCodes.CONTROL ? TextCodes.control(code_at(1))?.widths.Sum() ?? 0 : 0);

      for (int i = TextCodes.CONTROL_HEAD; i < length; i++)
      {
         if (code_at(i) == TextCodes.END)
         {
            // Cut short: it stops at the end code.
            return i;
         }
      }

      return length;
   }

   private bool control()
   {
      int given = code_at(TextCodes.CONTROL_HEAD);
      string? name = control_names.GetValueOrDefault(code_at(1));

      switch (name)
      {
         case "color":
            ink = given;
            break;

         case "highlight":
            background = given;
            break;

         case "shadow":
            shadow = given;
            break;

         case "colors":
            (ink, background, shadow) = (given, code_at(BACKGROUND_AT), code_at(SHADOW_AT));
            break;

         case "pause" when !instant:
            (frames, pause, timer) = (given, WindowPause.Frames, 0);
            break;

         case "wait_button":
            pause = WindowPause.Button;
            break;

         case "wait_se":
            pause = WindowPause.Sound;
            break;

         case "scroll":
            pause = WindowPause.Scroll;
            break;

         case "shift_right" or "skip_to":
            pen_x = start_x + given;
            break;

         case "shift_down":
            line_y = start_y + given;
            break;

         case "fill":
            fill_rect(0, 0, width, height, background);
            (pen_x, line_y, line) = (start_x, start_y, 0);
            break;

         case "clear":
            return clear_to(pen_x + given);

         case "clear_to":
            return clear_to(start_x + given);

         case "min_spacing":
            min_spacing = given;
            break;

         case "font":
            glyphs = fonts.GetValueOrDefault(given) ?? glyphs;
            break;

         case "reset_font":
            glyphs = font;
            break;

         case "se" or "bgm":
            play(name, given | code_at(TextCodes.CONTROL_HEAD + 1) << BYTE_BITS);
            break;

         case "pause_music" or "resume_music":
            play(name, 0);
            break;
      }

      return false;
   }

   private void play(string name, int argument)
   {
      sounds.Add(new TextSound(sound_frame, name, argument));

      if (name == "se")
      {
         sound_left = sound_frames;
      }
   }

   private bool clear_to(int x)
   {
      if (x <= pen_x)
      {
         return false;
      }

      clear_span(x - pen_x);
      pen_x = x;
      return true;
   }

   private void new_line()
   {
      pen_x = start_x;

      if (line + 1 < c.lines)
      {
         line++;
         line_y += font.line_height;
         return;
      }

      (pause, scrolled) = (WindowPause.Scrolling, 0);
   }

   /// <summary>Scrolls by a frame's pixels.</summary>
   /// <returns>Whether the line was scrolled already.</returns>
   private bool scroll_pixels()
   {
      int left = font.line_height - scrolled;

      if (left <= 0)
      {
         return true;
      }

      int step = c.scroll_speed == 0 || c.scroll_speed > left ? left : c.scroll_speed;
      int kept = Math.Max(0, height - step) * width;
      pixels.AsSpan(pixels.Length - kept).CopyTo(pixels);
      pixels.AsSpan(kept).Fill((byte)background);
      scrolled += step;
      return false;
   }

   // -- waiting -----------------------------------------------------------------------------------------------------

   private void wait_with_arrow(bool is_pressed)
   {
      if (c.picture is not null)
      {
         step_picture(c.picture);
      }
      else
      {
         blink = (blink + 1) & byte.MaxValue;
         show_arrow(blink / ARROW_BLINK_FRAMES % BLINK_PHASES == 0);
      }

      if (!is_pressed)
      {
         return;
      }

      if (c.picture is not null)
      {
         erase_picture(c.picture);
         (arrow_step, arrow_wait) = (0, 0);
      }
      else
      {
         show_arrow(false);
      }

      if (pause == WindowPause.Page)
      {
         clear_all();
      }
      else if (pause == WindowPause.Scroll)
      {
         (scrolled, pen_x) = (0, start_x);
      }

      pause = pause == WindowPause.Scroll ? WindowPause.Scrolling : WindowPause.None;
      blink = 0;
   }

   private void show_arrow(bool on)
   {
      if (c.arrow is not int arrow || arrow == TextCodes.END || on == arrow_shown)
      {
         return;
      }

      int across = TextPicture.advance(font, arrow);
      int x = width - across - c.left;
      fill_rect(x, line_y, across, font.cell_h, background);

      if (on)
      {
         draw_glyph(font, arrow, x, line_y);
      }

      arrow_shown = on;
   }

   private void step_picture(CompiledArrow arrow)
   {
      if (arrow_wait > 0)
      {
         arrow_wait--;
         return;
      }

      fill_rect(pen_x, line_y, ARROW_WIDTH, arrow.height, background);
      int first = arrow.steps[arrow_step % arrow.steps.Count];

      for (int y = 0; y < arrow.height && first + y < arrow.rows.Count; y++)
      {
         for (int x = 0; x < ARROW_WIDTH; x++)
         {
            int entry = (int)(arrow.rows[first + y] >> (x * PIXEL_BITS) & PIXEL_MASK);

            if (entry != 0)
            {
               put(pen_x + x, line_y + y, entry);
            }
         }
      }

      (arrow_shown, arrow_wait) = (true, arrow.delay);
      arrow_step = (arrow_step + 1) % arrow.steps.Count;
   }

   private void erase_picture(CompiledArrow arrow)
   {
      if (arrow_shown)
      {
         fill_rect(pen_x, line_y, ARROW_WIDTH, arrow.height, background);
      }

      arrow_shown = false;
   }

   // -- what menus draw with ----------------------------------------------------------------------------------------

   /// <summary>Draws a text at a place, at once; the window's own text stays as it is.</summary>
   public void print_at(int x, int y, IReadOnlyList<int> codes)
   {
      if (!open)
      {
         return;
      }

      (IReadOnlyList<int>?, int, (IReadOnlyList<int>, int)?, WindowPause) kept = (source, place, resume, pause);
      (pen_x, line_y, glyphs) = (x, y, font);
      (start_x, start_y, min_spacing) = (x, y, 0);
      (source, place, resume, pause) = (codes, 0, null, WindowPause.None);

      while (source is not null)
      {
         int code = code_at();

         if (code == TextCodes.END)
         {
            end_or_resume();
         }
         else if (is_field())
         {
            expand();
         }
         else if (code is TextCodes.CONTROL or TextCodes.PLACEHOLDER)
         {
            // Nothing types here, so nothing waits.
            read_escape(code);
            pause = WindowPause.None;
         }
         else
         {
            place++;

            if (code == TextCodes.NEWLINE)
            {
               (pen_x, line_y) = (x, line_y + font.line_height);
            }
            else if (code is not (TextCodes.PROMPT or TextCodes.PAGE_BREAK))
            {
               type_glyph(code);
            }
         }
      }

      glyphs = font;
      (source, place, resume, pause) = kept;
   }

   /// <summary>Fills a rectangle with a palette entry.</summary>
   public void fill_rect(int left, int top, int w, int h, int entry)
   {
      for (int y = Math.Max(0, top); y < Math.Min(height, top + h); y++)
      {
         for (int x = Math.Max(0, left); x < Math.Min(width, left + w); x++)
         {
            pixels[y * width + x] = (byte)entry;
         }
      }
   }

   // -- pixels ------------------------------------------------------------------------------------------------------

   private void put(int x, int y, int entry)
   {
      if (x >= 0 && x < width && y >= 0 && y < height)
      {
         pixels[y * width + x] = (byte)entry;
      }
   }

   private void type_glyph(int code)
   {
      draw_glyph(glyphs, code, pen_x, line_y);

      if (min_spacing == 0)
      {
         pen_x += TextPicture.advance(glyphs, code);
         return;
      }

      int across = TextPicture.glyph_width(glyphs, code);
      pen_x += across;
      clear_to(pen_x + min_spacing - across);
   }

   private void draw_glyph(CompiledFont from, int code, int left, int top)
   {
      int[][] rows = TextPicture.drawn_pixels(from, code);

      for (int y = 0; y < rows.Length; y++)
      {
         for (int x = 0; x < rows[y].Length; x++)
         {
            int entry = TextPicture.glyph_entry(rows[y][x], ink, shadow, background);

            if (entry != 0)
            {
               put(left + x, top + y, entry);
            }
         }
      }
   }

   private void clear_span(int across)
   {
      if (background != 0)
      {
         fill_rect(pen_x, line_y, across, TextPicture.glyph_rows(glyphs), background);
      }
   }

   private void clear_all()
   {
      pixels.AsSpan().Fill((byte)background);
      (pen_x, line_y, line, arrow_shown) = (start_x, start_y, 0, false);
   }
}
