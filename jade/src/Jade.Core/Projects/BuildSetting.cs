using System.Globalization;
using System.Numerics;
using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Projects;

/// <summary>A number of a game's build that its project manifest may set.</summary>
/// <param name="key">Its key in the manifest's "build".</param>
/// <param name="missing">The engine's own value.</param>
/// <param name="lowest">The smallest value.</param>
/// <param name="highest">The largest value.</param>
/// <param name="text">What it is.</param>
internal sealed partial record BuildSetting(string key, int missing, int lowest, int highest, string text)
{
   /// <summary>The key of the cartridge's wait states, whose bits have meanings of their own.</summary>
   public const string WAIT_STATES = "gba_waitcnt";

   private const string HEX_PREFIX = "0x";

   /// <summary>Bits of the wait states that must be 0: an unused one and the cartridge type.</summary>
   private const int RESERVED_BITS = 0xA000;

   public bool is_power_of_two { get; init; }

   /// <summary>Whether it is shown and stored as a hexadecimal text.</summary>
   public bool is_hex { get; init; }

   public int multiple { get; init; } = 1;

   /// <summary>Reads a value: a whole number, or a decimal or 0x text.</summary>
   /// <exception cref="DocumentError">It is no number, or breaks one of the setting's rules.</exception>
   public int parse(object? raw)
   {
      BigInteger value = raw switch
      {
         long number => number,
         BigInteger number => number,
         string typed => number_of(typed) ?? throw new DocumentError($"{key}: {JsonText.repr(raw)} is not a number"),
         _ => throw new DocumentError($"{key}: expected a number, got {JsonText.repr(raw)}"),
      };

      if (value < lowest || value > highest)
      {
         throw new DocumentError($"{key}: {show(value)} is outside {show(lowest)}..{show(highest)}");
      }

      if (is_power_of_two && !value.IsZero && !value.IsPowerOfTwo)
      {
         throw new DocumentError($"{key}: {value} is not a power of two");
      }

      if (value % multiple != 0)
      {
         throw new DocumentError($"{key}: {value} is not a multiple of {multiple}");
      }

      return key == WAIT_STATES && (value & RESERVED_BITS) != 0
         ? throw new DocumentError($"{key}: bits 13 and 15 of WAITCNT must be 0 ({show(value)})")
         : (int)value;
   }

   /// <summary>A value as it is shown.</summary>
   public string show(BigInteger value)
   {
      if (!is_hex)
      {
         return value.ToString(CultureInfo.InvariantCulture);
      }

      string digits = BigInteger.Abs(value).ToString("X", CultureInfo.InvariantCulture).TrimStart('0');
      return value < 0 ? $"0x-{digits.PadLeft(3, '0')}" : HEX_PREFIX + digits.PadLeft(4, '0');
   }

   /// <summary>A value as the manifest stores it.</summary>
   public object stored(int value) => is_hex ? show(value) : (long)value;

   private static BigInteger? number_of(string text)
   {
      string typed = text.Trim();

      if (hex_number().IsMatch(typed))
      {
         string digits = typed[HEX_PREFIX.Length..].Replace("_", "");
         return BigInteger.Parse("0" + digits, NumberStyles.AllowHexSpecifier, CultureInfo.InvariantCulture);
      }

      return decimal_number().IsMatch(typed)
         ? BigInteger.Parse(typed.Replace("_", ""), NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture)
         : null;
   }

   [GeneratedRegex(@"^0[xX](_?[0-9a-fA-F]+)+\z")]
   private static partial Regex hex_number();

   [GeneratedRegex(@"^[+-]?[0-9]+(_[0-9]+)*\z")]
   private static partial Regex decimal_number();
}
