using System.Globalization;
using System.Numerics;
using System.Text;

namespace Jade.Core.Text;

/// <summary>Small rules of the engine's tools (written in Python) that .NET does another way.</summary>
public static class PythonText
{
   private const int HEX_BITS = 4;
   private const int OCTAL_BITS = 3;
   private const int BINARY_BITS = 1;
   private const int DECIMAL_BASE = 10;

   /// <summary>Order of code points, which is how Python sorts text.</summary>
   public static readonly IComparer<string> order = Comparer<string>.Create(compare);

   /// <summary>
   /// A whole number as Python's int(text, 0) reads it: decimal, or with a 0x, 0o or 0b prefix; single underscores may
   /// stand between digits. Null when the text is no such number.
   /// </summary>
   public static BigInteger? parse_integer(string text)
   {
      ReadOnlySpan<char> rest = text.AsSpan().Trim();
      bool is_negative = rest.StartsWith("-");

      if (is_negative || rest.StartsWith("+"))
      {
         rest = rest[1..];
      }

      int bits = 0;

      if (rest.Length > 1 && rest[0] == '0')
      {
         bits = char.ToLowerInvariant(rest[1]) switch
         {
            'x' => HEX_BITS,
            'o' => OCTAL_BITS,
            'b' => BINARY_BITS,
            _ => 0,
         };
      }

      bool has_prefix = bits > 0;
      string digits = (has_prefix ? rest[2..] : rest).ToString();

      // One underscore may follow the prefix or stand between two digits.
      if (has_prefix && digits.StartsWith('_'))
      {
         digits = digits[1..];
      }

      if (digits.Length == 0 || digits.StartsWith('_') || digits.EndsWith('_') || digits.Contains("__"))
      {
         return null;
      }

      digits = digits.Replace("_", "");
      BigInteger value = 0;
      int number_base = has_prefix ? 1 << bits : DECIMAL_BASE;

      foreach (char c in digits)
      {
         int digit = char.IsAsciiHexDigit(c) ? Convert.ToInt32(c.ToString(), 1 << HEX_BITS) : number_base;

         if (digit >= number_base)
         {
            return null;
         }

         value = value * number_base + digit;
      }

      // A decimal number has no leading zero, except zero itself.
      bool is_padded = !has_prefix && digits.Length > 1 && digits[0] == '0' && !value.IsZero;
      return is_padded ? null : is_negative ? -value : value;
   }

   /// <summary>A number with one digit after the point, a value halfway between two going to the even one.</summary>
   public static string one_decimal(double value)
   {
      // The decimal number holds the double exactly, so only true halves count as such.
      decimal exact = decimal.Parse(value.ToString("F28", CultureInfo.InvariantCulture), CultureInfo.InvariantCulture);
      return Math.Round(exact, 1, MidpointRounding.ToEven).ToString("0.0", CultureInfo.InvariantCulture);
   }

   /// <summary>Whether the first character of a text at a position is a combining mark (it belongs to the one before).
   /// </summary>
   public static bool is_combining(string text, int position)
   {
      return CharUnicodeInfo.GetUnicodeCategory(text, position) is UnicodeCategory.NonSpacingMark or
                                                                   UnicodeCategory.EnclosingMark;
   }

   /// <summary>Whether a text can name something in the tools: a letter or "_", then letters, digits or "_".</summary>
   public static bool is_identifier(string text)
   {
      return text.Length > 0 && text.EnumerateRunes().Index().All(
         c => c.Item.Value == '_' || Rune.IsLetter(c.Item) ||
              Rune.GetUnicodeCategory(c.Item) == UnicodeCategory.LetterNumber ||
              (c.Index > 0 && Rune.GetUnicodeCategory(c.Item) is
                 UnicodeCategory.DecimalDigitNumber or UnicodeCategory.NonSpacingMark or
                 UnicodeCategory.SpacingCombiningMark or UnicodeCategory.ConnectorPunctuation));
   }

   private static int compare(string? a, string? b)
   {
      if (a is null || b is null)
      {
         return string.CompareOrdinal(a, b);
      }

      using IEnumerator<System.Text.Rune> left = a.EnumerateRunes();
      using IEnumerator<System.Text.Rune> right = b.EnumerateRunes();

      while (true)
      {
         bool has_left = left.MoveNext();
         bool has_right = right.MoveNext();

         if (!has_left || !has_right)
         {
            return has_left.CompareTo(has_right);
         }

         int difference = left.Current.Value.CompareTo(right.Current.Value);

         if (difference != 0)
         {
            return difference;
         }
      }
   }
}
