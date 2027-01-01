using System.Globalization;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Menus;

/// <summary>The keys of one frame, as bits.</summary>
/// <param name="held">Those down.</param>
/// <param name="pressed">Those that went down.</param>
/// <param name="repeated">Those that went down or repeat.</param>
public readonly record struct PadFrame(int held, int pressed, int repeated);

/// <summary>Reads the pad frame by frame, with the repeats of held keys.</summary>
/// <param name="start">Frames before the first repeat; 0 for none.</param>
/// <param name="every">Frames between repeats.</param>
public sealed class PadReader(int start, int every)
{
   private int held;
   private int counter;

   /// <summary>Reads a frame.</summary>
   public PadFrame read(int now)
   {
      int pressed = now & ~held;
      int repeated = pressed;

      if (now != 0 && now == held && start != 0)
      {
         counter = Math.Max(0, counter - 1);

         if (counter == 0)
         {
            (repeated, counter) = (now, every);
         }
      }
      else
      {
         counter = start;
      }

      held = now;
      return new PadFrame(now, pressed, repeated);
   }
}

/// <summary>The pad's keys and the scripts that press them.</summary>
public static class MenuKeys
{
   private const string WAIT = "wait";
   private const char HOLD_MARK = '*';

   private static readonly OrderedDictionary<string, string> words = new()
   {
      ["a"] = "A", ["b"] = "B", ["select"] = "SELECT", ["start"] = "START", ["right"] = "RIGHT", ["left"] = "LEFT",
      ["up"] = "UP", ["down"] = "DOWN", ["r"] = "R", ["l"] = "L", ["x"] = "X", ["y"] = "Y",
   };

   /// <summary>The bits of keys.</summary>
   public static int bits(params IEnumerable<string> keys)
   {
      return keys.Select(k => TextBoxCompiler.PAD_KEYS.ToList().IndexOf(k)).Where(i => i >= 0)
                 .Aggregate(0, (all, i) => all | 1 << i);
   }

   /// <summary>A script's keys, frame by frame: KEY presses, KEY*n holds, KEY+KEY presses both, wait n waits.</summary>
   /// <param name="script">The script.</param>
   /// <param name="most">Most frames that are made of it.</param>
   /// <exception cref="DocumentError">A word is none of these.</exception>
   public static List<int> parse(string script, int most = MenuRun.MOST_FRAMES)
   {
      List<int> frames = [];
      Queue<string> left = new(script.Replace(',', ' ').Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries));

      void add(int held, int count) =>
         frames.AddRange(Enumerable.Repeat(held, Math.Clamp(most - frames.Count, 0, count)));

      while (left.TryDequeue(out string? given))
      {
         string word = given.ToLowerInvariant();

         if (word == WAIT)
         {
            add(0, left.TryDequeue(out string? count) && frames_of(count) is int wait ? wait
                      : throw new DocumentError("wait takes a number of frames"));
            continue;
         }

         string[] parts = word.Split(HOLD_MARK, 1 + 1);
         int? hold = parts.Length == 1 || parts[1].Length == 0 ? 1 : frames_of(parts[1]);

         if (hold is null)
         {
            throw new DocumentError($"{JsonText.repr(word)}: KEY*n holds a key n frames");
         }

         List<string?> keys = parts[0].Split('+').Select(k => words.GetValueOrDefault(k)).ToList();

         if (keys.Contains(null))
         {
            throw new DocumentError($"{JsonText.repr(word)}: the keys are {string.Join(", ", words.Keys)} " +
                                    "(KEY*n holds, wait n waits)");
         }

         add(bits(keys!), hold.Value);
         add(0, 1);
      }

      return frames;
   }

   private static int? frames_of(string text)
   {
      return !text.All(char.IsAsciiDigit) || text.Length == 0 ? null
         : int.TryParse(text, NumberStyles.None, CultureInfo.InvariantCulture, out int count) ? count : int.MaxValue;
   }
}
