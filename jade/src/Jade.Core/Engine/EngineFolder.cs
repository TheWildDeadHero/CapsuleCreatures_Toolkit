using System.Globalization;
using System.Text.RegularExpressions;
using Jade.Core.Documents;

namespace Jade.Core.Engine;

/// <summary>
/// The engine's files: its headers (whose limits the editor follows), fonts, sample games and build. The compilers are
/// Jade's own, so only building a game and these files need it.
/// </summary>
public static partial class EngineFolder
{
   /// <summary>Environment variable that names the engine's folder.</summary>
   public const string VARIABLE = "CAPSULE_ENGINE";

   private const string MARKER = "tools/asset_compiler.py";
   private const string HEADERS = "include";
   private const int HEX_BASE = 16;
   private const int BINARY_BASE = 2;
   private const int OCTAL_BASE = 8;
   private const int DECIMAL_BASE = 10;
   private const int PREFIX_LENGTH = 2;

   /// <summary>Names of an engine folder beside the program, or beside one of the folders above it.</summary>
   private static readonly string[] folder_names = ["engine", "CapsuleCreatures_Engine"];

   private static string? found;

   /// <summary>The engine's folder, or null when there is none.</summary>
   public static string? path => found ??= candidates().FirstOrDefault(is_engine);

   /// <summary>The engine's folder.</summary>
   /// <exception cref="DocumentError">There is none.</exception>
   public static string required => path ?? throw new DocumentError(
      $"the CapsuleCreatures engine was not found; set {VARIABLE} to its folder");

   /// <summary>Uses another engine folder, or searches again when null.</summary>
   public static void use(string? folder) => found = folder is null ? null : Path.GetFullPath(folder);

   /// <summary>Whether a folder holds the engine.</summary>
   public static bool is_engine(string folder) => File.Exists(Path.Combine(folder, MARKER));

   /// <summary>A whole number an engine header defines, or a default when the header or the number is missing.</summary>
   /// <param name="header">The header below include/, such as "capsule/gfx/sprites.h".</param>
   /// <param name="name">The constant's name.</param>
   /// <param name="missing">The default.</param>
   public static long header_constant(string header, string name, long missing)
   {
      if (path is null || !File.Exists(Path.Combine(path, HEADERS, header)))
      {
         return missing;
      }

      string text = File.ReadAllText(Path.Combine(path, HEADERS, header));

      foreach (Match line in definition().Matches(text))
      {
         if (line.Groups["name"].Value == name)
         {
            return literal(line.Groups["value"].Value) ?? missing;
         }
      }

      return missing;
   }

   private static IEnumerable<string> candidates()
   {
      if (Environment.GetEnvironmentVariable(VARIABLE) is { Length: > 0 } named)
      {
         yield return named;
      }

      for (string? folder = AppContext.BaseDirectory; folder is not null; folder = Path.GetDirectoryName(folder))
      {
         foreach (string name in folder_names)
         {
            yield return Path.Combine(folder, name);
         }
      }
   }

   /// <summary>The value of a C++ whole number, or null when it is none.</summary>
   private static long? literal(string text)
   {
      string digits = text.Replace("'", "").ToLowerInvariant();
      (string rest, int number_base) = digits switch
      {
         ['0', 'x', ..] => (digits[PREFIX_LENGTH..], HEX_BASE),
         ['0', 'b', ..] => (digits[PREFIX_LENGTH..], BINARY_BASE),
         ['0', _, ..] => (digits[1..], OCTAL_BASE),
         _ => (digits, DECIMAL_BASE),
      };

      try
      {
         return number_base == DECIMAL_BASE
            ? long.Parse(rest, CultureInfo.InvariantCulture)
            : Convert.ToInt64(rest, number_base);
      }
      catch (Exception e) when (e is FormatException or OverflowException or ArgumentException)
      {
         return null;
      }
   }

   [GeneratedRegex(@"\b(?<name>\w+)\s*=\s*(?<value>0[xX][0-9a-fA-F']+|0[bB][01']+|\d[\d']*)[uUlL]*\b")]
   private static partial Regex definition();
}
