using Jade.Core.Compilers;
using Jade.Core.Compilers.Audio;
using Jade.Core.Drawing;
using Jade.Core.Panels;

namespace Jade.Core.Audio.Editors;

/// <summary>The Audio page's pictures that stand still.</summary>
internal static class AudioPictures
{
   private const int WIDTH = 640;
   private const int ENVELOPE_HEIGHT = 120;
   private const int LETTER_HEIGHT = 8;
   private const int DASH = 4;
   private const int KEY_WIDTH = 7;
   private const int KEYS_HEIGHT = 34;
   private const int KEY_LABEL = 12;
   private const int BLACK = 200;
   private const int LOWEST_OCTAVE = 1;
   private const int BANK_ROW = 18;
   private const int BANK_LABEL = 240;
   private const double VOICE_WIDTH = 4;
   private const int OTHER_WINDOW = 120;
   private const int INSET = 2;
   private static readonly int[] black_keys = [1, 3, 6, 8, 10];

   /// <summary>Draws a dashed upright line.</summary>
   public static void dashes(this PixelImage image, int x, int top, int bottom, (byte, byte, byte) color,
                             int dash = DASH)
   {
      for (int y = top; y < bottom; y += dash * 2)
      {
         image.fill(x, y, 1, Math.Min(dash, bottom - y), color);
      }
   }

   /// <summary>A line in the middle of an empty picture.</summary>
   public static void say(this PixelImage image, string text)
   {
      image.write(Math.Max(0, (image.w - text.Length * LETTER_HEIGHT) / 2), (image.h - LETTER_HEIGHT) / 2, text,
                  AudioColors.TEXT);
   }

   /// <summary>How loud a held note is in every frame.</summary>
   /// <param name="levels">The levels; empty for a voice without an envelope.</param>
   /// <param name="highest">The highest level there can be.</param>
   /// <param name="held">The frames the note is held.</param>
   public static Canvas envelope(IReadOnlyList<int> levels, int highest, int held)
   {
      long revision = levels.Aggregate((long)held, (sum, level) => HashCode.Combine(sum, level));
      return new Canvas(WIDTH, ENVELOPE_HEIGHT, revision, () =>
      {
         PixelImage image = empty(WIDTH, ENVELOPE_HEIGHT);

         if (levels.Count == 0)
         {
            image.say("This voice has no envelope");
            return image;
         }

         int span = Math.Max(levels.Count, held + 1);
         int y_of(int level) => ENVELOPE_HEIGHT - INSET - level * (ENVELOPE_HEIGHT - INSET * 2) / Math.Max(highest, 1);
         image.dashes(held * (WIDTH - 1) / span, 0, ENVELOPE_HEIGHT, AudioColors.LOOP);

         for (int i = 1; i < levels.Count; i++)
         {
            image.line((i - 1) * (WIDTH - 1) / span, y_of(levels[i - 1]), i * (WIDTH - 1) / span, y_of(levels[i]),
                       AudioColors.of_track(0));
         }

         image.write(INSET * 2, ENVELOPE_HEIGHT - LETTER_HEIGHT - INSET * 2,
                     $"{levels.Count} frames, note held {held}, full {highest}", AudioColors.TEXT);
         return image;
      }) { key = "envelope", checkered = false };
   }

   /// <summary>All keys, colored by the voice each plays.</summary>
   /// <param name="values">The voice's number for each key; empty for none.</param>
   /// <param name="selected">The chosen keys, or null.</param>
   /// <param name="pick">Told the keys of a click; with Shift it is a range.</param>
   public static Canvas keys(IReadOnlyList<int> values, (int first, int last)? selected, Action<int, int> pick)
   {
      long revision = values.Aggregate((long)selected.GetHashCode(), (sum, value) => HashCode.Combine(sum, value));
      return new Canvas(KEY_WIDTH * AudioRules.KEYS + 1, KEYS_HEIGHT, revision, () => draw_keys(values, selected))
      {
         key = "keys", checkered = false, pointer = input =>
         {
            int key = input.x / KEY_WIDTH;

            if (input is { phase: PointerPhase.Press, x: >= 0 } && key < AudioRules.KEYS)
            {
               int start = input.shift && selected is not null ? selected.Value.first : key;
               pick(Math.Min(start, key), Math.Max(start, key));
            }
         },
      };
   }

   /// <summary>The banks and which part of them each instrument set reads.</summary>
   public static Canvas banks(IReadOnlyList<BankWindows> banks, string? current)
   {
      int h = (banks.Sum(b => b.windows.Count + 1) + 1) * BANK_ROW;
      string revision = current + string.Concat(banks.Select(
         b => $"|{b.key} {b.length} {string.Join(',', b.windows)}"));
      return new Canvas(WIDTH, h, revision, () =>
      {
         PixelImage image = empty(WIDTH, h);
         int y = 0;

         foreach (BankWindows bank in banks)
         {
            int span = bank.windows.Select(w => w.offset + AudioRules.SET_VOICES).Append(bank.length).Append(1).Max();
            double scale = Math.Min(VOICE_WIDTH, (WIDTH - BANK_LABEL - INSET) / (double)span);

            void row(string label, int first, int count, (byte, byte, byte) color)
            {
               image.write(INSET, y + INSET * 2, label, AudioColors.TEXT, BANK_LABEL - INSET);
               image.fill(BANK_LABEL + (int)(first * scale), y + INSET, Math.Max(1, (int)(count * scale)),
                          BANK_ROW - INSET * 2, color);
               y += BANK_ROW;
            }

            row($"{bank.key} ({bank.length})", 0, bank.length, AudioColors.GRID);

            foreach ((int i, (string set, int offset)) in bank.windows.Index())
            {
               (byte, byte, byte) color = AudioColors.of_track(i);
               row(set, offset, AudioRules.SET_VOICES,
                   set == current ? color : AudioColors.faint(color, OTHER_WINDOW));
            }
         }

         return image;
      }) { key = "banks", checkered = false };
   }

   /// <summary>An empty picture.</summary>
   public static PixelImage empty(int w, int h)
   {
      PixelImage image = new(w, h);
      image.fill(0, 0, w, h, AudioColors.BACKGROUND);
      return image;
   }

   private static PixelImage draw_keys(IReadOnlyList<int> values, (int first, int last)? selected)
   {
      PixelImage image = empty(KEY_WIDTH * AudioRules.KEYS + 1, KEYS_HEIGHT);

      for (int key = 0; key < AudioRules.KEYS; key++)
      {
         int x = key * KEY_WIDTH;
         int pitch = key % SongFormat.OCTAVE;
         (byte, byte, byte) color = key < values.Count ? AudioColors.of_track(values[key]) : AudioColors.GRID;
         image.fill(x, 0, KEY_WIDTH - 1, KEYS_HEIGHT,
                    black_keys.Contains(pitch) ? AudioColors.darker(color, BLACK) : color);

         if (key >= selected?.first && key <= selected?.last)
         {
            image.frame(x, 1, KEY_WIDTH - 1, KEYS_HEIGHT - INSET, AudioColors.PLAYHEAD);
         }
      }

      for (int key = 0; key < AudioRules.KEYS; key += SongFormat.OCTAVE)
      {
         string octave = $"{key / SongFormat.OCTAVE - LOWEST_OCTAVE}";
         image.fill(key * KEY_WIDTH, KEYS_HEIGHT - KEY_LABEL, octave.Length * LETTER_HEIGHT + INSET, KEY_LABEL,
                    AudioColors.BACKGROUND);
         image.write(key * KEY_WIDTH + 1, KEYS_HEIGHT - KEY_LABEL + INSET, octave, AudioColors.TEXT);
      }

      return image;
   }
}
