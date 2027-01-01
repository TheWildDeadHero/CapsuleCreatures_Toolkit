using Jade.Core.Assets.Texts;
using Jade.Core.Compilers.Assets;
using Jade.Core.Text;

namespace Jade.Core.Assets.Boxes;

/// <summary>A text typed in a window, frame by frame.</summary>
public sealed class TypingRun
{
   /// <summary>Most frames of a run.</summary>
   public const int MOST_FRAMES = 3600;

   /// <summary>What the keys do: nothing, a press at each wait, or the button held down.</summary>
   public static readonly IReadOnlyList<string> KEYS = [NO_KEYS, ADVANCE, HOLD];

   /// <summary>The keys of a new preview.</summary>
   public const string ADVANCE = "advance";

   private const string NO_KEYS = "none";
   private const string HOLD = "hold";
   private const int PRESS_AFTER = 30;
   private const int RELEASE_FRAMES = 1;

   private TypingRun(TextWindow window)
   {
      (width, height) = (window.width, window.height);
      frames = [[.. window.pixels]];
   }

   /// <summary>Pixels across.</summary>
   public int width { get; }

   /// <summary>Pixels down.</summary>
   public int height { get; }

   /// <summary>The window's palette entries after each frame. Frames that show the same share an array.</summary>
   public List<byte[]> frames { get; }

   /// <summary>The frames at which it began to wait.</summary>
   public List<int> waits { get; } = [];

   /// <summary>The frames at which a button went down.</summary>
   public List<int> presses { get; } = [];

   /// <summary>The frame at which it was done, or null.</summary>
   public int? done { get; private set; }

   /// <summary>Frames that changed the picture.</summary>
   public int drawn { get; private set; }

   /// <summary>The sounds it asked for.</summary>
   public IReadOnlyList<TextSound> sounds { get; private set; } = [];

   /// <summary>The frames worth looking at: each wait, and the end.</summary>
   public List<int> wait_frames
   {
      get
      {
         int last = done ?? frames.Count - 1;
         return waits.Count > 0 && waits[^1] == last ? waits : [.. waits, last];
      }
   }

   /// <summary>Types a text.</summary>
   /// <param name="settings">The window.</param>
   /// <param name="font">Its font.</param>
   /// <param name="codes">The text.</param>
   /// <param name="keys">One of <see cref="KEYS"/>.</param>
   /// <param name="fonts">The fonts it can switch to.</param>
   /// <param name="placeholders">What placeholders stand for.</param>
   /// <param name="most">Most frames.</param>
   /// <param name="sound_frames">Frames a sound effect plays.</param>
   public static TypingRun of(TextWindowSettings settings, CompiledFont font, IReadOnlyList<int> codes,
                              string keys = ADVANCE, IReadOnlyDictionary<int, CompiledFont>? fonts = null,
                              IReadOnlyDictionary<int, IReadOnlyList<int>>? placeholders = null, int most = MOST_FRAMES,
                              int sound_frames = 0)
   {
      TextWindow window = new(settings, font, fonts, placeholders, sound_frames);
      window.print(codes);
      TypingRun run = new(window) { sounds = window.sounds };
      Fingers fingers = new(keys);
      int waited = 0;
      int frame = 0;

      while (window.is_busy && frame < most)
      {
         bool was_waiting = window.is_waiting;
         waited = was_waiting ? waited + 1 : 0;
         (bool is_pressed, bool is_held) = fingers.at(window, waited);
         window.update(is_pressed, is_held);
         frame++;
         run.keep(window, frame, is_pressed, !was_waiting);

         if (keys == NO_KEYS && window.is_waiting)
         {
            break;
         }
      }

      run.done = window.is_busy ? null : frame;
      return run;
   }

   /// <summary>The pixels of a frame, or of the nearest one there is.</summary>
   public byte[] frame_at(int number) => frames[Math.Clamp(number, 0, frames.Count - 1)];

   /// <summary>When it was done and when it waited.</summary>
   public override string ToString()
   {
      string end = done is int frame ? $"done at frame {frame}" : $"not done after {frames.Count - 1} frames";
      return $"{end}; waits begin at {(waits.Count > 0 ? string.Join(", ", waits) : "none")}; {drawn} frames drew";
   }

   /// <summary>Pixels of a line up to a line break, as the engine measures it.</summary>
   public static int line_width(CompiledFont font, IReadOnlyList<int> codes)
   {
      int min_spacing = 0;
      int width = 0;

      for (int i = 0; i < codes.Count && codes[i] is not (TextCodes.END or TextCodes.NEWLINE or TextCodes.PAGE_BREAK);)
      {
         int code = codes[i];

         if (code is TextCodes.CONTROL or TextCodes.PLACEHOLDER)
         {
            int next = i + 1 < codes.Count ? codes[i + 1] : TextCodes.END;
            int given = i + TextCodes.CONTROL_HEAD < codes.Count ? codes[i + TextCodes.CONTROL_HEAD] : TextCodes.END;
            TextControl? control = code == TextCodes.CONTROL ? TextCodes.control(next) : null;
            (width, min_spacing) = control is null ? (width, min_spacing)
               : control == TextCodes.CONTROLS["clear"] ? (width + given, min_spacing)
               : control == TextCodes.CONTROLS["skip_to"] ? (given, min_spacing)
               : control == TextCodes.CONTROLS["clear_to"] ? (Math.Max(given, width), min_spacing)
               : control == TextCodes.CONTROLS["min_spacing"] ? (width, given) : (width, min_spacing);
            i += escape_length(codes, i);
            continue;
         }

         if (code >= font.first && code < font.first + font.count)
         {
            // A least spacing takes the place of the space between letters.
            width += TextPicture.pen_after(font, code, min_spacing);
         }

         i++;
      }

      return width;
   }

   private static int escape_length(IReadOnlyList<int> codes, int at)
   {
      if (at + 1 >= codes.Count || codes[at + 1] == TextCodes.END)
      {
         return 1;
      }

      int length = codes[at] == TextCodes.CONTROL ? TextCodes.control_length(codes, at) : TextCodes.PLACEHOLDER_CODES;

      for (int i = TextCodes.CONTROL_HEAD; i < length; i++)
      {
         if (at + i >= codes.Count || codes[at + i] == TextCodes.END)
         {
            return i;
         }
      }

      return length;
   }

   private void keep(TextWindow window, int frame, bool is_pressed, bool was_typing)
   {
      if (is_pressed)
      {
         presses.Add(frame);
      }

      if (window.is_waiting && was_typing)
      {
         waits.Add(frame);
      }

      if (window.pixels.AsSpan().SequenceEqual(frames[^1]))
      {
         frames.Add(frames[^1]);
         return;
      }

      drawn++;
      frames.Add([.. window.pixels]);
   }

   /// <summary>The player's fingers.</summary>
   private sealed class Fingers(string keys)
   {
      private bool did_press;

      public (bool is_pressed, bool is_held) at(TextWindow window, int waited)
      {
         bool is_at_wait = window.is_waiting && waited >= PRESS_AFTER;

         if (keys != HOLD)
         {
            return keys == NO_KEYS ? default : (is_at_wait, is_at_wait);
         }

         if (window.is_waiting)
         {
            // Held through the text; let go for a frame before the next press.
            return (is_at_wait, waited < PRESS_AFTER - RELEASE_FRAMES || is_at_wait);
         }

         // One press while the text types, then held.
         bool is_pressed = !did_press && window is { is_reading: true, lead: 0 } &&
                           (window.timer != 0 || window.typing != TypingMode.Counter);
         did_press |= is_pressed;
         return (is_pressed, true);
      }
   }
}
