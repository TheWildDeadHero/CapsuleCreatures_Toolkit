using System.Globalization;
using System.Text.RegularExpressions;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Assets.Screens;

/// <summary>A cell of a screen's map: a tile, its palette bank and its flips.</summary>
/// <param name="tile">The tile's number.</param>
/// <param name="bank">The palette bank.</param>
/// <param name="is_flipped_h">Whether it is mirrored left to right.</param>
/// <param name="is_flipped_v">Whether it is mirrored top to bottom.</param>
public readonly partial record struct MapEntry(int tile, int bank = 0, bool is_flipped_h = false,
                                               bool is_flipped_v = false)
{
   /// <summary>The highest tile number.</summary>
   public const int MAX_TILE = CompiledMap.ENTRY_TILE_MASK;

   /// <summary>Palette banks there are.</summary>
   public const int BANKS = 16;

   /// <summary>The highest palette bank.</summary>
   public const int MAX_BANK = BANKS - 1;

   /// <summary>The highest tile of a map that turns and scales.</summary>
   public const int MAX_AFFINE_TILE = byte.MaxValue;

   /// <summary>The entry as the GBA reads it.</summary>
   /// <exception cref="DocumentError">The tile or the bank does not fit.</exception>
   public int number => tile is < 0 or > MAX_TILE || bank is < 0 or > MAX_BANK
      ? throw new DocumentError($"tile 0-{MAX_TILE}, bank 0-{MAX_BANK}")
      : tile | (is_flipped_h ? Tile.FLIP_H : 0) | (is_flipped_v ? Tile.FLIP_V
                                                   : 0) | bank << CompiledMap.ENTRY_BANK_SHIFT;

   /// <summary>The parts of an entry.</summary>
   public static MapEntry of(int number)
   {
      return new MapEntry(number & MAX_TILE, number >> CompiledMap.ENTRY_BANK_SHIFT, (number & Tile.FLIP_H) != 0,
                          (number & Tile.FLIP_V) != 0);
   }

   /// <summary>An entry in words: "t12 p3 h".</summary>
   public static string text_of(int number, bool is_affine = false)
   {
      if (is_affine)
      {
         return $"t{number}";
      }

      MapEntry entry = of(number);
      string flips = $"{(entry.is_flipped_h ? "h" : "")}{(entry.is_flipped_v ? "v" : "")}";
      return $"t{entry.tile} p{entry.bank}{(flips.Length > 0 ? $" {flips}" : "")}";
   }

   /// <summary>Reads an entry from words or a number.</summary>
   /// <exception cref="DocumentError">It is neither, or does not fit.</exception>
   public static int parse(string text, bool is_affine = false)
   {
      string words = text.Trim().ToLowerInvariant();

      if (PythonText.parse_integer(words) is { } number)
      {
         return (int)number;
      }

      MapEntry entry = new(0);

      foreach (string word in words.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries))
      {
         Match match = entry_word().Match(word);

         if (!match.Success)
         {
            throw new DocumentError($"{JsonText.repr(text)}: an entry is 't12 p3 h' (tile, bank, h / v / hv) or a number");
         }

         int value = !match.Groups["number"].Success ? 0
            : int.TryParse(match.Groups["number"].Value, CultureInfo.InvariantCulture, out int given) ? given
               : int.MaxValue;
         entry = match.Groups["field"].Value switch
         {
            "t" => entry with { tile = value },
            "p" => entry with { bank = value },
            _ => entry with { is_flipped_h = word.Contains('h'), is_flipped_v = word.Contains('v') },
         };
      }

      if (!is_affine)
      {
         return entry.number;
      }

      return entry is { bank: 0, is_flipped_h: false, is_flipped_v: false, tile: <= MAX_AFFINE_TILE } ? entry.tile
         : throw new DocumentError($"an affine map's entry is a tile 0-{MAX_AFFINE_TILE}");
   }

   [GeneratedRegex(@"^(?:(?<field>[tp])(?<number>[0-9]+)|(?:h|v|hv|vh))\z")]
   private static partial Regex entry_word();
}
