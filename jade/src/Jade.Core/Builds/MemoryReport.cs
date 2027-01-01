using System.Globalization;
using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Engine;

namespace Jade.Core.Builds;

/// <summary>The memory a linked GBA program takes.</summary>
/// <param name="name">The program.</param>
/// <param name="ewram_used">Bytes of the large memory it uses.</param>
/// <param name="ewram_bytes">Bytes of the large memory there are.</param>
/// <param name="iwram_used">Bytes of the fast memory its code and data use.</param>
/// <param name="iwram_bytes">Bytes of the fast memory there are.</param>
/// <param name="stack">Bytes left for the stack.</param>
/// <param name="reserve">Bytes that must be left for it.</param>
internal sealed partial record MemoryReport(string name, long ewram_used, long ewram_bytes, long iwram_used,
                                            long iwram_bytes, long stack, long reserve)
{
   private const string DATA_END = "__sbss_end__";
   private const string STACK_END = "__iheap_start";
   private const string STACK_START = "__sp_usr";
   private const int PERCENT = 100;

   private static readonly string[] symbols = [DATA_END, STACK_END, STACK_START];

   public long ewram_free => ewram_bytes - ewram_used;

   public bool fits => ewram_free >= 0 && stack >= reserve;

   /// <summary>What does not fit, with what to do about it.</summary>
   public List<string> problems
   {
      get
      {
         List<string> found = [];

         if (ewram_free < 0)
         {
            found.Add($"EWRAM is {-ewram_free} B over its {ewram_bytes} B: move screen state into the screen arena " +
                      "(capsule/screen/arena.h)");
         }

         if (stack < reserve)
         {
            found.Add($"IWRAM leaves {stack} B of stack, less than the {reserve} B reserve: move statics to " +
                      "CAPSULE_EWRAM_BSS");
         }

         return found;
      }
   }

   /// <summary>How much of the used memory is the screens'.</summary>
   public string arena_share(int arena)
   {
      return arena > ewram_used
         ? $"the screen arena ({arena} B) is more than the {ewram_used} B of EWRAM it uses: this program links no " +
           "arena (it opens no screens) or a smaller one"
         : $"the screen arena ({arena} B) is {(long)arena * PERCENT / ewram_used}% of the {ewram_used} B " +
           "of EWRAM it uses";
   }

   /// <summary>The reports and failures in what a build printed.</summary>
   public static (List<MemoryReport> reports, List<string> failures) read_log(string text)
   {
      List<MemoryReport> reports = [];
      List<string> failures = [];

      foreach (string line in text.Split('\n'))
      {
         if (report_line().Match(line) is { Success: true } found)
         {
            reports.Add(new MemoryReport(found.Groups["name"].Value, number("ewram_used"), number("ewram_bytes"),
                                         number("iwram_used"), number("iwram_bytes"), number("stack"),
                                         number("reserve")));

            long number(string group) => long.Parse(found.Groups[group].Value, CultureInfo.InvariantCulture);
         }
         else if (failure().Match(line) is { Success: true } failed && !failures.Contains(failed.Value))
         {
            failures.Add(failed.Value.TrimEnd('.', ';', ' '));
         }
      }

      return (reports, failures);
   }

   /// <summary>The report of a program from the listing of its symbols.</summary>
   /// <exception cref="DocumentError">It is no GBA program of the engine.</exception>
   public static MemoryReport of_symbols(string listing, string name, int reserve)
   {
      Dictionary<string, long> found = [];

      foreach (string line in listing.Split('\n'))
      {
         if (symbol_line().Match(line.Trim()) is { Success: true } symbol &&
             symbols.Contains(symbol.Groups["name"].Value))
         {
            found[symbol.Groups["name"].Value] = long.Parse(symbol.Groups["address"].Value,
                                                            NumberStyles.AllowHexSpecifier,
                                                            CultureInfo.InvariantCulture);
         }
      }

      List<string> missing = symbols.Where(symbol => !found.ContainsKey(symbol)).ToList();

      if (missing.Count > 0)
      {
         throw new DocumentError(
            $"{name} has no {string.Join(", ", missing)} (not a GBA program linked by the engine)");
      }

      Dictionary<string, long> regions = read_regions();
      return new MemoryReport(name, found[DATA_END] - regions["ewram_start"], regions["ewram_bytes"],
                              found[STACK_END] - regions["iwram_start"], regions["iwram_bytes"],
                              found[STACK_START] - found[STACK_END], reserve);
   }

   /// <summary>The memory regions' starts and sizes, as the engine's own report has them.</summary>
   private static Dictionary<string, long> read_regions()
   {
      Dictionary<string, long> regions = new()
      {
         ["ewram_start"] = 0x02000000, ["ewram_bytes"] = 262144, ["iwram_start"] = 0x03000000, ["iwram_bytes"] = 32768,
      };
      string? file = EngineFolder.path is string engine
         ? Path.Combine(engine, "cmake", "gba_memory_report.cmake") : null;

      foreach (Match line in region_line().Matches(File.Exists(file) ? File.ReadAllText(file) : ""))
      {
         if (regions.ContainsKey(line.Groups["name"].Value))
         {
            string value = line.Groups["value"].Value;
            regions[line.Groups["name"].Value] = value.StartsWith("0x", StringComparison.Ordinal)
               ? long.Parse(value.AsSpan("0x".Length), NumberStyles.AllowHexSpecifier, CultureInfo.InvariantCulture)
               : long.Parse(value, CultureInfo.InvariantCulture);
         }
      }

      return regions;
   }

   [GeneratedRegex(@"GBA memory \((?<name>[^)]*)\): EWRAM (?<ewram_used>-?\d+) of (?<ewram_bytes>\d+) B " +
                   @"\((-?\d+) B free\); IWRAM code \+ data (?<iwram_used>-?\d+) of (?<iwram_bytes>\d+) B, " +
                   @"stack (?<stack>-?\d+) B \(reserve (?<reserve>\d+) B\)")]
   private static partial Regex report_line();

   [GeneratedRegex(@"GBA memory: (EWRAM|IWRAM) [^""\n]*")]
   private static partial Regex failure();

   [GeneratedRegex(@"^(?<address>[0-9a-fA-F]+) [A-Za-z] (?<name>\S+)$")]
   private static partial Regex symbol_line();

   [GeneratedRegex(@"set\((?<name>\w+)\s+(?<value>0x[0-9a-fA-F]+|\d+)\)")]
   private static partial Regex region_line();
}
