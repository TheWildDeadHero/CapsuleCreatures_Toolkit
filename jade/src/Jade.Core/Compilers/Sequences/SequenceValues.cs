using System.Numerics;
using System.Text.RegularExpressions;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Sequences;

/// <summary>Reads the values of sequence commands, with the engine compiler's rules and refusals.</summary>
internal static partial class SequenceValues
{
   private const int Q8_ONE = 256;
   private const int U8_BITS = 8;
   private const int PALETTES = 16;

   private static readonly string[] keys = ["A", "B", "SELECT", "START", "RIGHT", "LEFT", "UP", "DOWN", "R", "L"];

   private static readonly OrderedDictionary<string, int> layers = new()
   {
      ["bg0"] = 1, ["bg1"] = 2, ["bg2"] = 4, ["bg3"] = 8, ["obj"] = 16, ["backdrop"] = 32,
   };

   /// <summary>The entries of a list; a text counts as its letters and an object as its keys.</summary>
   public static IEnumerable<object?> items(object? value, string where)
   {
      return value switch
      {
         JsonArray list => list,
         string text => text.EnumerateRunes().Select(letter => (object?)letter.ToString()),
         JsonObject entries => entries.Keys,
         _ => throw new ManifestError($"{where}: {JsonText.repr(value)} is not a list"),
      };
   }

   /// <summary>The names of a list, each a text.</summary>
   public static List<string> names(object? value, string where)
   {
      return items(value, where).Select(name => name as string ??
         throw new ManifestError($"{where}: {JsonText.repr(name)} is not a name")).ToList();
   }

   /// <summary>An object.</summary>
   public static JsonObject entries(object? value, string where)
   {
      return value as JsonObject ?? throw new ManifestError($"{where}: {JsonText.repr(value)} is not an object");
   }

   /// <summary>A number of so many bits.</summary>
   public static uint unsigned(object? value, int bits, string where, string name)
   {
      if (value is null)
      {
         throw new ManifestError($"{where}: missing {name}");
      }

      long highest = (1L << bits) - 1;
      BigInteger number = PythonValues.whole(value);
      return number >= 0 && number <= highest ? (uint)number : throw new ManifestError(
         $"{where}: {name} {PythonValues.text_of(value)} out of range 0..{highest}");
   }

   /// <summary>A position, as the 16 bits the engine reads.</summary>
   public static uint position(object? value, string where)
   {
      BigInteger number = PythonValues.whole(value);
      return number >= short.MinValue && number <= short.MaxValue ? (ushort)(short)number : throw new ManifestError(
         $"{where}: {PythonValues.text_of(value)} out of int16 range");
   }

   /// <summary>A speed in 256ths of a pixel, as the 16 bits the engine reads.</summary>
   public static uint speed(object? value, string where)
   {
      double number = rounded(PythonValues.real(value) * Q8_ONE, where);
      return number is >= short.MinValue and <= short.MaxValue ? (ushort)(short)number : throw new ManifestError(
         $"{where}: {PythonValues.text_of(value)} out of Q8.8 range");
   }

   /// <summary>The nearest whole number; a half goes to the even one.</summary>
   public static double rounded(double value, string where)
   {
      return double.IsFinite(value) ? Math.Round(value, MidpointRounding.ToEven)
         : throw new ManifestError($"{where}: not a number");
   }

   /// <summary>The keys of the console as bits.</summary>
   public static uint key_mask(object? value, string where)
   {
      uint mask = 0;

      foreach (object? name in PythonValues.is_true(value) ? items(value, where) : [])
      {
         int place = name is string text ? Array.IndexOf(keys, text.ToUpperInvariant()) : -1;
         mask |= place >= 0 ? 1u << place : throw new ManifestError(
            $"{where}: unknown key {JsonText.repr(name)} (expected one of {JsonText.repr(new JsonArray(keys))})");
      }

      return mask;
   }

   /// <summary>The layers of a blend as bits.</summary>
   public static uint layer_mask(object? value, string where)
   {
      uint mask = 0;

      foreach (object? name in PythonValues.is_true(value) ? items(value, where) : [])
      {
         mask |= name is string text && layers.TryGetValue(text, out int bit) ? (uint)bit
            : throw new ManifestError($"{where}: unknown layer {JsonText.repr(name)}");
      }

      return mask;
   }

   /// <summary>The palettes of a fade as bits: the backgrounds' in the low half, the sprites' above.</summary>
   public static uint palette_mask(object? value, string where)
   {
      uint mask = 0;

      foreach (object? item in PythonValues.is_true(value) ? items(value, where) : [])
      {
         Match match = palettes().Match(PythonValues.text_of(item));

         if (!match.Success)
         {
            throw new ManifestError(
               $"{where}: palette spec {JsonText.repr(item)} must look like 'bg:0-3', 'obj:5', 'bg:all'");
         }

         string range = match.Groups["range"].Value;
         (BigInteger low, BigInteger high) = range == "all" ? (0, PALETTES - 1)
            : range.Split('-') is [string first, string last] ? (BigInteger.Parse(first), BigInteger.Parse(last))
            : (BigInteger.Parse(range), BigInteger.Parse(range));

         if (low > high || high >= PALETTES)
         {
            throw new ManifestError($"{where}: palette range {JsonText.repr(item)} outside 0-15");
         }

         int start = match.Groups["bank"].Value == "bg" ? 0 : PALETTES;

         for (int i = (int)low; i <= (int)high; i++)
         {
            mask |= 1u << (start + i);
         }
      }

      return mask != 0 ? mask : throw new ManifestError($"{where}: pal_fade needs at least one palette");
   }

   /// <summary>A color as the console stores it.</summary>
   public static uint color(object? value, string where)
   {
      return value is string text && hex_color().IsMatch(text)
         ? (uint)Color5.parse(text, where).bgr555
         : throw new ManifestError($"{where}: color must be '#rrggbb'");
   }

   /// <summary>Four numbers packed into one, the first in the lowest byte.</summary>
   public static uint packed(JsonObject from, string where, params ReadOnlySpan<string> names)
   {
      uint value = 0;

      for (int i = 0; i < names.Length; i++)
      {
         value |= unsigned(from.get(names[i]), U8_BITS, where, names[i]) << (U8_BITS * i);
      }

      return value;
   }

   /// <summary>The place of a word in a list, or -1.</summary>
   public static int place_of(IReadOnlyList<string> words, object? word)
   {
      return word is string text ? words.IndexOf(text) : -1;
   }

   private static int IndexOf(this IReadOnlyList<string> words, string word)
   {
      for (int i = 0; i < words.Count; i++)
      {
         if (words[i] == word)
         {
            return i;
         }
      }

      return -1;
   }

   [GeneratedRegex(@"^(?<bank>bg|obj):(?<range>all|[0-9]+(-[0-9]+)?)\z")]
   private static partial Regex palettes();

   [GeneratedRegex(@"^#[0-9a-fA-F]{6}\z")]
   private static partial Regex hex_color();
}
