using System.Globalization;
using System.Text.RegularExpressions;

namespace Jade.Core.Builds;

/// <summary>Reads the names a C++ compiler gives symbols.</summary>
internal static partial class SymbolNames
{
   private const string START = "_Z";
   private const string STANDARD = "St";
   private const string ANONYMOUS = "_GLOBAL__N_1";
   private const string ENGINE = "capsule";

   /// <summary>Marks of a name that belongs to another one: guard variables, tables, type data, veneers.</summary>
   private static readonly string[] special = ["GV", "TV", "TI", "TS", "TT", "TH", "TW", "Z"];

   /// <summary>Engine namespaces whose code is in a module of another name.</summary>
   private static readonly Dictionary<string, string> moved = new()
   {
      ["rng"] = "core", ["clock"] = "core", ["rules"] = "battle", ["video"] = "gfx",
   };

   /// <summary>The engine module a symbol is part of, or null.</summary>
   /// <param name="symbol">The symbol; a section's name may stand before it.</param>
   /// <param name="modules">The engine's modules.</param>
   public static string? module_of(string symbol, IReadOnlySet<string> modules)
   {
      int start = symbol.IndexOf(START, StringComparison.Ordinal);

      if (start < 0)
      {
         return null;
      }

      // A jump the linker added counts as the function it jumps to.
      string name = symbol[start..];
      List<string> scopes =
         scopes_of(jump().Match(name) is { Success: true } found ? found.Groups["target"].Value : name);

      if (scopes is not [ENGINE, string scope, ..])
      {
         return null;
      }

      string module = moved.GetValueOrDefault(scope, scope);
      return modules.Contains(module) ? module : null;
   }

   /// <summary>The namespaces and classes around a symbol, and its own name.</summary>
   public static List<string> scopes_of(string symbol)
   {
      List<string> path = [];

      if (!symbol.StartsWith(START, StringComparison.Ordinal))
      {
         return path;
      }

      string body = symbol[START.Length..];

      while (special.FirstOrDefault(mark => body.StartsWith(mark, StringComparison.Ordinal)) is string mark)
      {
         body = body[mark.Length..];
      }

      ReadOnlySpan<char> rest = body;

      if (rest.StartsWith(STANDARD))
      {
         path.Add("std");
         rest = rest[STANDARD.Length..];
         read_name(ref rest, path);
         return path;
      }

      if (!rest.StartsWith("N"))
      {
         read_name(ref rest, path);
         return path;
      }

      rest = rest[1..].TrimStart("rVKRO");

      if (rest.StartsWith(STANDARD))
      {
         path.Add("std");
         rest = rest[STANDARD.Length..];
      }

      while (read_name(ref rest, path))
      {
      }

      return path;
   }

   /// <summary>Reads one name: its length, then its letters.</summary>
   private static bool read_name(ref ReadOnlySpan<char> rest, List<string> path)
   {
      if (rest.StartsWith("L"))
      {
         rest = rest[1..];
      }

      int end = rest.IndexOfAnyExceptInRange('0', '9');
      int digits = end < 0 ? rest.Length : end;

      if (digits == 0)
      {
         return false;
      }

      int length = (int)Math.Min(long.Parse(rest[..digits], CultureInfo.InvariantCulture), rest.Length - digits);
      string name = rest.Slice(digits, length).ToString();
      rest = rest[(digits + length)..];

      if (name != ANONYMOUS)
      {
         path.Add(name);
      }

      return true;
   }

   [GeneratedRegex("^__(?<target>.+)_from_(arm|thumb)$")]
   private static partial Regex jump();
}
