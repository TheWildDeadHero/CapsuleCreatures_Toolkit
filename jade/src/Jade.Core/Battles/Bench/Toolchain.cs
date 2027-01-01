using System.Globalization;
using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Engine;

namespace Jade.Core.Battles.Bench;

/// <summary>The programs that build the bench: CMake and a C++ compiler.</summary>
internal static partial class Toolchain
{
   /// <summary>CMake.</summary>
   public const string CMAKE = "cmake";

   private const string COMPILER_VARIABLE = "CXX";
   private const int NEEDED_MAJOR = 3;
   private const int NEEDED_MINOR = 24;

   private static readonly string[] compilers = ["c++", "g++", "clang++", "cl"];
   private static readonly TimeSpan patience = TimeSpan.FromSeconds(20);

   /// <summary>What is missing to build the bench.</summary>
   public static List<string> missing() => new[] { missing_cmake(), missing_compiler() }.OfType<string>().ToList();

   /// <summary>What to tell about missing programs.</summary>
   public static string advice(IReadOnlyList<string> missing)
   {
      return $"The bench is a compiled engine program: building it needs {string.Join("; ", missing)}. Install them " +
             "(the studio's installer offers them) and run again; scenarios can be edited, validated and saved " +
             "meanwhile.";
   }

   private static string? missing_cmake()
   {
      string needed = $"CMake {NEEDED_MAJOR}.{NEEDED_MINOR} or newer";

      if (Programs.find(CMAKE) is not string program)
      {
         return $"{needed} ({CMAKE} on PATH)";
      }

      Match found;

      try
      {
         found = version().Match(Programs.run([program, "--version"], patience).output);
      }
      catch (DocumentError)
      {
         found = Match.Empty;
      }

      return found.Success && (part("major"), part("minor")).CompareTo((NEEDED_MAJOR, NEEDED_MINOR)) >= 0 ? null
         : $"{needed} (found {(found.Success ? found.Value : "unknown")})";

      int part(string name) => int.Parse(found.Groups[name].ValueSpan, CultureInfo.InvariantCulture);
   }

   private static string? missing_compiler()
   {
      string? named = Environment.GetEnvironmentVariable(COMPILER_VARIABLE)?.Split(' ')[0];
      return compilers.Prepend(named).Any(name => name is { Length: > 0 } && Programs.find(name) is not null) ? null
         : $"a C++20 compiler ({string.Join(", ", compilers)} on PATH, or {COMPILER_VARIABLE})";
   }

   [GeneratedRegex(@"(?<major>[0-9]+)\.(?<minor>[0-9]+)")]
   private static partial Regex version();
}
