using System.Globalization;
using System.Text;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Text;

namespace Jade.Core.Assets.Texts;

/// <summary>
/// The engine's 8 x 8 font (text files of code points and rows of "." and "#"), as the text layers show it.
/// </summary>
public static class CellFont
{
   /// <summary>Pixels of a cell each way.</summary>
   public const int CELL = 8;

   /// <summary>A pixel of the letter.</summary>
   public const byte INK = 1;

   /// <summary>A pixel of the letter's shadow.</summary>
   public const byte SHADOW = 2;

   private const string DEFAULT_FILE = "assets/fonts/default_8x8.txt";
   private const int GLYPH_WIDTH = 5;
   private const int LEFT = 1;
   private const int MIN_ROWS = 7;
   private const int MAX_ROWS = 8;
   private const int PREFIX_LENGTH = 2;

   /// <summary>The engine's own font file.</summary>
   public static string default_file => Path.Combine(EngineFolder.required, DEFAULT_FILE);

   /// <summary>The glyphs of a code page's characters, 64 pixels each, by code.</summary>
   /// <param name="page">The code page.</param>
   /// <param name="files">The font files, or null for the engine's; the first one that has a character counts.</param>
   public static Dictionary<int, byte[]> glyphs(CodePage page, IReadOnlyList<string>? files = null)
   {
      Dictionary<string, string[]> characters = [];

      foreach (string file in files is { Count: > 0 } ? files : [default_file])
      {
         foreach ((string character, string[] rows) in parse(file))
         {
            characters.TryAdd(character, rows);
         }
      }

      return page.characters.Where(entry => characters.ContainsKey(entry.Value))
                 .ToDictionary(entry => entry.Key, entry => render(characters[entry.Value]));
   }

   /// <summary>Reads a font file: the rows of each character.</summary>
   /// <exception cref="DocumentError">It cannot be read or breaks a rule.</exception>
   public static OrderedDictionary<string, string[]> parse(string file)
   {
      OrderedDictionary<string, string[]> found = [];
      string[] lines = read(file);

      for (int n = 0; n < lines.Length; n++)
      {
         string[] words = lines[n].Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries);

         if (words.Length == 0 || words[0].StartsWith('#'))
         {
            continue;
         }

         string where = $"{file}:{n + 1}: error: ";
         string character = character_of(words[0]) ?? throw new DocumentError(
            $"{where}expected a code point (0x41 or U+0041), got {Json.JsonText.repr(words[0])}");
         string[] rows = words[1..];
         check(rows, label(character), where);

         if (!found.TryAdd(character, rows))
         {
            throw new DocumentError($"{where}character {label(character)} is defined twice");
         }
      }

      return found;
   }

   private static string[] read(string file)
   {
      try
      {
         return File.ReadAllLines(file);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         throw new DocumentError($"{file}: cannot read ({e.Message})");
      }
   }

   private static void check(string[] rows, string name, string where)
   {
      if (rows.Length is < MIN_ROWS or > MAX_ROWS)
      {
         throw new DocumentError($"{where}glyph {name} has {rows.Length} rows, expected {MIN_ROWS}-{MAX_ROWS}");
      }

      foreach (string row in rows.Where(r => r.Length != GLYPH_WIDTH || r.Any(c => c is not ('.' or '#'))))
      {
         throw new DocumentError(
            $"{where}glyph {name}: row {Json.JsonText.repr(row)} must be {GLYPH_WIDTH} of '.' or '#'");
      }
   }

   private static string? character_of(string word)
   {
      StringBuilder text = new();

      foreach (string part in word.Split('+', StringSplitOptions.None).Aggregate(new List<string>(), join_prefix))
      {
         bool is_code = part.StartsWith("0x", StringComparison.OrdinalIgnoreCase) ||
                        part.StartsWith("U+", StringComparison.OrdinalIgnoreCase);

         if (!is_code || !int.TryParse(part.AsSpan(PREFIX_LENGTH), NumberStyles.AllowHexSpecifier,
                                       CultureInfo.InvariantCulture, out int code) || !Rune.IsValid(code))
         {
            return null;
         }

         text.Append(new Rune(code));
      }

      return text.Length > 0 ? text.ToString() : null;
   }

   /// <summary>"U+0041+0x301" splits at each "+"; the one of a "U+" belongs to its number.</summary>
   private static List<string> join_prefix(List<string> parts, string next)
   {
      if (parts.Count > 0 && parts[^1].Equals("U", StringComparison.OrdinalIgnoreCase))
      {
         parts[^1] += $"+{next}";
      }
      else
      {
         parts.Add(next);
      }

      return parts;
   }

   private static string label(string character)
   {
      return character switch
      {
         "\\" => "backslash",
         [>= ' ' and <= '~'] => character,
         _ => string.Join(' ', character.EnumerateRunes().Select(c => $"U+{c.Value:X4}")),
      };
   }

   /// <summary>Draws a glyph; ink casts a shadow one pixel down and right, onto empty pixels only.</summary>
   private static byte[] render(string[] rows)
   {
      byte[] cell = new byte[Tile.PIXELS];

      for (int y = 0; y < rows.Length; y++)
      {
         for (int x = 0; x < GLYPH_WIDTH; x++)
         {
            cell[y * CELL + x + LEFT] = rows[y][x] == '#' ? INK : (byte)0;
         }
      }

      for (int y = 0; y < CELL - 1; y++)
      {
         for (int x = 0; x < CELL - 1; x++)
         {
            int below = (y + 1) * CELL + x + 1;

            if (cell[y * CELL + x] == INK && cell[below] == 0)
            {
               cell[below] = SHADOW;
            }
         }
      }

      return cell;
   }
}
