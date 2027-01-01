using System.Globalization;
using System.Numerics;
using System.Text.RegularExpressions;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Battles;

/// <summary>The checks every section of a battle's data uses, with the engine compilers' wording.</summary>
internal static partial class Checks
{
   /// <summary>Largest value of 8 bits.</summary>
   public const long U8_MAX = 0xFF;

   /// <summary>Largest value of 16 bits.</summary>
   public const long U16_MAX = 0xFFFF;

   /// <summary>Largest value of 16 bits with a sign.</summary>
   public const long I16_MAX = 0x7FFF;

   /// <summary>"None" in 8 bits.</summary>
   public const int NONE8 = 0xFF;

   /// <summary>"None" in 16 bits.</summary>
   public const int NONE16 = 0xFFFF;

   /// <summary>x1 as a multiplier with 8 bits after the point.</summary>
   public const long Q8_ONE = 256;

   /// <summary>The whole of a percentage.</summary>
   public const int PERCENT = 100;

   /// <summary>Entries of a pair.</summary>
   public const int PAIR = 2;

   /// <summary>The largest lower part of a fraction read from a decimal number.</summary>
   private const int DECIMAL_LIMIT = 4096;

   private const string ITEM_REFERENCE = "$item";
   private const uint ITEM_ASSET = 0xFFFFFFFF;

   private const string NONE = "none";

   /// <summary>Whether Python counts a value as true.</summary>
   public static bool is_true(object? value)
   {
      return value is not (null or false or 0L or 0.0 or "" or JsonArray { Count: 0 } or JsonObject { Count: 0 });
   }

   /// <summary>A value as Python's str() shows it.</summary>
   public static string shown(object? value) => value as string ?? JsonText.repr(value);

   /// <summary>A value as Python's repr() shows it.</summary>
   public static string quote(object? value) => JsonText.repr(value);

   /// <summary>Characters as Python counts them: a surrogate pair is one.</summary>
   public static int length(string text) => text.Length - text.Count(char.IsLowSurrogate);

   /// <summary>Names with commas between them, or a word for none.</summary>
   public static string listed(IEnumerable<string?> names, string missing = NONE)
   {
      string all = string.Join(", ", names);
      return all.Length > 0 ? all : missing;
   }

   /// <summary>Refuses anything but an object with known keys.</summary>
   public static JsonObject check_keys(object? value, IReadOnlySet<string> allowed, string where)
   {
      if (value is not JsonObject found)
      {
         throw new ManifestError($"{where}: must be an object");
      }

      List<string> unknown = found.Keys.Where(key => !allowed.Contains(key)).Order(PythonText.order).ToList();
      return unknown.Count == 0
         ? found
         : throw new ManifestError($"{where}: unknown key(s) {string.Join(", ", unknown)}");
   }

   /// <summary>A whole number inside a range.</summary>
   public static int integer(object? value, long lowest, long highest, string where)
   {
      return (int)whole(value, lowest, highest, where);
   }

   /// <summary>A whole number inside a range that may pass 32 bits.</summary>
   public static long whole(object? value, long lowest, long highest, string where)
   {
      return value is long number && number >= lowest && number <= highest
         ? number
         : throw new ManifestError($"{where}: must be an integer {lowest}-{highest}, got {quote(value)}");
   }

   /// <summary>True or false, or a default when the key is missing.</summary>
   public static bool flag(JsonObject from, string key, bool missing, string where)
   {
      return from.get(key, missing) as bool? ?? throw new ManifestError($"{where}.{key}: true or false");
   }

   /// <summary>
   /// A list, or an empty one when the key is missing. The engine's tools go through the letters of a text and the keys
   /// of an object too, and refuse the first one.
   /// </summary>
   public static JsonArray list_of(JsonObject from, string key)
   {
      return from.get(key, new JsonArray()) switch
      {
         JsonArray list => list, string text => new JsonArray(text.Select(letter => (object?)$"{letter}")),
         JsonObject given => new JsonArray(given.Keys), _ => throw new ManifestError($"{key}: must be a list"),
      };
   }

   /// <summary>The key of an asset named "namespace:NAME".</summary>
   public static uint asset_key(object? value, string where)
   {
      if (value is ITEM_REFERENCE)
      {
         return ITEM_ASSET;
      }

      if (value is not string text || text.IndexOf(':') is < 0)
      {
         throw new ManifestError($"{where}: asset reference must be 'namespace:NAME', got {quote(value)}");
      }

      return Manifests.asset_key(text[..text.IndexOf(':')], text[(text.IndexOf(':') + 1)..], where);
   }

   /// <summary>The position of a name among some, or a refusal.</summary>
   public static int choice(object? value, IReadOnlyList<string> names, string where, string rule = "one of")
   {
      int index = position(names, value);
      return index >= 0
         ? index
         : throw new ManifestError($"{where}: {rule} {string.Join(", ", names)}, got {quote(value)}");
   }

   /// <summary>A name out of some, or a refusal that lists them.</summary>
   public static string one_of(object? value, IReadOnlyList<string> names, string where)
   {
      return position(names, value) >= 0
         ? (string)value!
         : throw new ManifestError($"{where}: one of {string.Join(", ", names)}");
   }

   /// <summary>The position of a name among some, or -1.</summary>
   public static int position(IReadOnlyList<string?> names, object? value)
   {
      for (int i = 0; value is string name && i < names.Count; i++)
      {
         if (names[i] == name)
         {
            return i;
         }
      }

      return -1;
   }

   /// <summary>A list of different names.</summary>
   public static List<string> name_list(object? value, string where)
   {
      return value is JsonArray list && list.All(entry => entry is string) && list.Distinct().Count() == list.Count
         ? list.Cast<string>().ToList()
         : throw new ManifestError($"{where} must be a list of distinct names");
   }

   /// <summary>Whether a text is a lower-case identifier, as stats, pools and fields are named.</summary>
   public static bool is_identifier(object? value) => value is string text && identifier().IsMatch(text);

   /// <summary>A fraction given as "1/8", "50%" or a number.</summary>
   public static Fraction fraction(object? value, string where)
   {
      switch (value)
      {
         case bool:
            throw new ManifestError($"{where}: expected a fraction");

         case long number:
            return new Fraction(number, 1);

         case BigInteger number:
            return new Fraction(number, 1);

         case double number when double.IsFinite(number):
            return Fraction.of(number).limited(DECIMAL_LIMIT);

         case string text when Fraction.parse(text) is Fraction given:
            return given;
      }

      throw new ManifestError($"{where}: expected a fraction like \"1/8\", \"30%\" or 0.125, got {quote(value)}");
   }

   /// <summary>A multiplier with 8 bits after the point, rounded to the nearest.</summary>
   public static int q8(object? value, string where, long lowest = 0, long highest = I16_MAX)
   {
      Fraction given = fraction(value, where);
      BigInteger rounded = Fraction.floor(given.numerator * Q8_ONE * 2 + given.denominator,
                                          given.denominator * 2);
      return rounded >= lowest && rounded <= highest
         ? (int)rounded
         : throw new ManifestError($"{where}: {quote(value)} is out of range");
   }

   /// <summary>Odds given as "1/3", "30%" or [n, m].</summary>
   public static (int number, int of) odds(object? value, string where, long most = U16_MAX)
   {
      BigInteger number;
      BigInteger of;

      if (value is JsonArray { Count: PAIR } pair)
      {
         number = integer(pair[0], 0, most, where);
         of = integer(pair[1], 1, most, where);
      }
      else
      {
         (number, of) = written(value, where);
      }

      return of <= most && number <= of && number >= int.MinValue
         ? ((int)number, (int)of)
         : throw new ManifestError($"{where}: odds {quote(value)} must be at most 1 with a denominator up to {most}");
   }

   /// <summary>A C++ name made of any name: capitals and underscores.</summary>
   public static string ident(string name)
   {
      string made = other_characters().Replace(name, "_").Trim('_').ToUpperInvariant();
      return made.Length == 0 ? "_" : char.IsAsciiDigit(made[0]) ? "_" + made : made;
   }

   /// <summary>A fraction's parts as they are written, not reduced: a list of odds keeps its numbers.</summary>
   private static (BigInteger number, BigInteger of) written(object? value, string where)
   {
      if (value is string text && quotient().Match(text) is { Success: true } parts &&
          BigInteger.Parse(parts.Groups["d"].Value) is { IsZero: false } of)
      {
         return (BigInteger.Parse(parts.Groups["n"].Value), of);
      }

      Fraction given = fraction(value, where);
      return (given.numerator, given.denominator);
   }

   [GeneratedRegex(@"^\s*(?<n>[0-9]+)\s*/\s*(?<d>[0-9]+)\s*\z")]
   private static partial Regex quotient();

   [GeneratedRegex("[^A-Za-z0-9]+")]
   private static partial Regex other_characters();

   [GeneratedRegex(@"^[a-z][a-z0-9_]*\z")]
   private static partial Regex identifier();
}
