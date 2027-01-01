using System.Globalization;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Assets.Doors;

/// <summary>A map entry of a door as the table shows it: "t3 p2 h" for a tile of the frame, "0x1234" for a plain one.
/// </summary>
public static class DoorEntry
{
   private const string TILE = "tile";
   private const string PALETTE = "palette";
   private const string FLIP = "flip";

   private static readonly string[] flips = ["h", "v", "hv"];

   /// <summary>An entry as text.</summary>
   public static string text_of(object? value)
   {
      if (value is not JsonObject entry)
      {
         return value is long number ? $"0x{number:x4}" : "?";
      }

      List<string> words = [$"t{PythonValues.text_of(entry.get(TILE, 0L))}"];

      if (PythonValues.is_true(entry.get(PALETTE)))
      {
         words.Add($"p{PythonValues.text_of(entry.get(PALETTE))}");
      }

      if (PythonValues.is_true(entry.get(FLIP)))
      {
         words.Add(PythonValues.text_of(entry.get(FLIP)));
      }

      return string.Join(' ', words);
   }

   /// <summary>The entry a text says.</summary>
   /// <exception cref="DocumentError">It says none.</exception>
   public static object parse(string text)
   {
      string[] words = text.ToLowerInvariant().Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries);

      if (words.Length == 0)
      {
         throw new DocumentError("an entry is tK [pB] [h|v|hv], or a map entry");
      }

      if (number_after('t', words[0]) is not long tile)
      {
         return PythonText.parse_integer(words[0]) is { } plain && plain >= long.MinValue && plain <= long.MaxValue
            ? (long)plain
            : throw new DocumentError($"{JsonText.repr(text)} is not an entry (tK [pB] [h|v|hv], or a map entry)");
      }

      JsonObject entry = new() { [TILE] = tile };

      foreach (string word in words[1..])
      {
         if (number_after('p', word) is long bank)
         {
            entry[PALETTE] = bank;
         }
         else if (flips.Contains(word))
         {
            entry[FLIP] = word;
         }
         else
         {
            throw new DocumentError($"{JsonText.repr(word)}: an entry's words are tK, pB and h, v or hv");
         }
      }

      return entry;
   }

   /// <summary>An entry without the parts that say nothing: bank 0 and no flip.</summary>
   internal static object? tidied(object? value)
   {
      if (value is not JsonObject entry)
      {
         return value;
      }

      JsonObject kept = JsonValues.copy_object(entry);

      if (kept.get(PALETTE) is 0L)
      {
         kept.Remove(PALETTE);
      }

      if (!PythonValues.is_true(kept.get(FLIP)))
      {
         kept.Remove(FLIP);
      }

      return kept;
   }

   private static long? number_after(char letter, string word)
   {
      return word.Length > 1 && word[0] == letter &&
             long.TryParse(word.AsSpan(1), NumberStyles.None, CultureInfo.InvariantCulture, out long number)
         ? number
         : null;
   }
}
