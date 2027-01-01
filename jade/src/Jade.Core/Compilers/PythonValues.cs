using System.Globalization;
using System.Numerics;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers;

/// <summary>How the engine's tools read a JSON value where any kind of value may stand.</summary>
public static class PythonValues
{
   /// <summary>Whether a value counts as true: anything but null, false, 0 and what is empty.</summary>
   public static bool is_true(object? value)
   {
      return value switch
      {
         null => false,
         bool flag => flag,
         long number => number != 0,
         double number => number != 0,
         BigInteger => true,
         string text => text.Length > 0,
         JsonArray list => list.Count > 0,
         JsonObject entries => entries.Count > 0,
         _ => true,
      };
   }

   /// <summary>A value as a text shows it: a string as it is, anything else as a manifest message quotes it.</summary>
   public static string text_of(object? value) => value as string ?? JsonText.repr(value);

   /// <summary>A number without its fraction; a text may hold one too.</summary>
   /// <exception cref="ManifestError">It is none; the message is the tools' own.</exception>
   public static BigInteger whole(object? value)
   {
      return value switch
      {
         long number => number,
         BigInteger number => number,
         bool flag => flag ? 1 : 0,
         double number when double.IsFinite(number) => new BigInteger(Math.Truncate(number)),
         double number => throw new ManifestError(
            $"cannot convert float {(double.IsNaN(number) ? "NaN" : "infinity")} to integer"),
         string text => PythonText.parse_integer(text) ?? throw new ManifestError(
            $"invalid literal for int() with base 10: {JsonText.repr(text)}"),
         _ => throw new ManifestError("int() argument must be a string, a bytes-like object or a real number, not " +
                                      $"'{type_of(value)}'"),
      };
   }

   /// <summary>A number with its fraction; a text may hold one too.</summary>
   /// <exception cref="ManifestError">It is none; the message is the tools' own.</exception>
   public static double real(object? value)
   {
      return value switch
      {
         long number => number,
         BigInteger number => (double)number,
         bool flag => flag ? 1 : 0,
         double number => number,
         string text => double.TryParse(text.Trim(), NumberStyles.Float, CultureInfo.InvariantCulture,
                                        out double number)
            ? number : throw new ManifestError($"could not convert string to float: {JsonText.repr(text)}"),
         _ => throw new ManifestError($"float() argument must be a string or a real number, not '{type_of(value)}'"),
      };
   }

   private static string type_of(object? value)
   {
      return value switch
      {
         null => "NoneType",
         JsonArray => "list",
         _ => "dict",
      };
   }
}
