using System.Globalization;
using System.Text;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Scripts;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.TestSaves;

/// <summary>A part of a save that keeps flags, variables or names of the scripts, with what it holds.</summary>
/// <param name="bank">Its name.</param>
/// <param name="bytes">Its size.</param>
/// <param name="entries">Flags by name, variables as [name, offset, width, signed] or with their range, names as
/// [name, offset, length].</param>
internal sealed record SaveShape(string bank, int bytes, JsonArray entries)
{
   private const uint HASH_BASIS = 0x811C9DC5;
   private const uint HASH_PRIME = 0x01000193;

   /// <summary>What it keeps: flags, vars or names.</summary>
   public string kind => bank.Split('.')[0];

   /// <summary>Stands for what it holds; 0 when it is empty.</summary>
   public uint hash => entries.Count == 0 ? 0 : hash_of(string.Join('\n', entries.Select(text).Prepend(kind)));

   private static string text(object? entry)
   {
      return entry is JsonArray parts ? string.Join(':', parts.Select(Checks.shown)) : Checks.shown(entry);
   }

   private static uint hash_of(string text)
   {
      return Encoding.UTF8.GetBytes(text).Aggregate(HASH_BASIS, (hash, one) => unchecked((hash ^ one) * HASH_PRIME));
   }
}

/// <summary>
/// The shapes of the scripts' flags, variables and names in a save. The recorded ones of older versions of the game let
/// their saves load after flags or variables changed.
/// </summary>
internal static class SaveShapes
{
   private const string FORMAT = "capsule.save_history/1";
   private const string KEY = "save_history";
   private const string DEFAULT_FILE = "save_history.json";
   private const string FLAGS = "flags";
   private const string VARIABLES = "vars";
   private const string NAMES = "names";
   private const string SHAPES = "shapes";
   private const int HASH_DIGITS = 8;
   private const int NAME_WIDTH = 16;

   private static readonly string[] lifetimes = ["permanent", "daily", "area", "map"];
   private static readonly Dictionary<int, (long low, long high)> usual_ranges =
      new() { [1] = (0, byte.MaxValue), [sizeof(ushort)] = (0, ushort.MaxValue), [sizeof(int)] = (0, int.MaxValue) };

   /// <summary>The range of a variable without one of its own.</summary>
   public static (long low, long high) usual_range(int width) => usual_ranges[width];

   /// <summary>The shapes of a game's scripts as they are saved now.</summary>
   /// <exception cref="DocumentError">The scripts do not compile.</exception>
   public static List<SaveShape> of(string scripts)
   {
      (ScriptCompiler program, CompiledScripts result) = compile(scripts);
      return shapes_of(program, result, names_of(scripts));
   }

   private static (ScriptCompiler program, CompiledScripts result) compile(string scripts)
   {
      ScriptBuild build;

      try
      {
         build = ScriptBuild.load(scripts);
      }
      catch (UnreadableFile error)
      {
         throw new DocumentError(error.Message);
      }

      if (build.messages.FirstOrDefault(one => one.is_error) is ScriptMessage wrong || build.result is null)
      {
         throw new DocumentError($"{scripts}: the scripts do not compile " +
                                 $"({build.messages.FirstOrDefault(one => one.is_error)?.message})");
      }

      return (build.program, build.result);
   }

   /// <summary>Adds the shapes the save history lacks.</summary>
   /// <returns>How many there were.</returns>
   public static int record(string scripts)
   {
      string path = history_file(scripts);
      List<SaveShape> old = history(path);
      List<SaveShape> made = of(scripts).Where(one => one.hash != 0 && !old.Any(known => is_same(known, one))).ToList();

      if (made.Count > 0)
      {
         JsonObject data = new()
         {
            ["format"] = FORMAT,
            [SHAPES] = new JsonArray(old.Concat(made).Select(one => new JsonObject
            {
               ["bank"] = one.bank, ["bytes"] = (long)one.bytes, ["entries"] = one.entries,
            })),
         };
         File.WriteAllText(path, new JsonLayout(1, true).format(data) + "\n");
      }

      return made.Count;
   }

   /// <summary>The shapes and what became of the recorded ones, a line each.</summary>
   public static List<string> lines(string scripts)
   {
      (ScriptCompiler program, CompiledScripts result) = compile(scripts);
      List<SaveShape> now = shapes_of(program, result, names_of(scripts));
      List<SaveShape> old = history(history_file(scripts));
      Dictionary<string, HashSet<string>> names = new()
      {
         [FLAGS] = [.. result.flag_names], [VARIABLES] = [.. result.variable_names],
         [NAMES] = [.. now[^1].entries.Select(name_of)],
      };
      List<string> found = now.Select(one => $"{one.bank.PadRight(NAME_WIDTH)} {shown(one.hash)} {one.bytes} B " +
         $"{one.entries.Count} " +
         $"entries{(one.hash == 0 || old.Any(known => is_same(known, one)) ? "" : "  (not recorded)")}")
         .ToList();
      HashSet<(string, uint)> seen = [];

      foreach (SaveShape one in old)
      {
         if (one.hash == 0 || now.Any(today => is_same(today, one)) || !seen.Add((one.bank, one.hash)))
         {
            continue;
         }

         int kept = one.entries.Count(entry => names[one.kind].Contains(name_of(entry)));
         found.Add($"recorded {one.bank} {shown(one.hash)}: {kept} kept, {one.entries.Count - kept} dropped");
      }

      return found;
   }

   private static List<SaveShape> shapes_of(ScriptCompiler program, CompiledScripts result, List<string> names)
   {
      List<SaveShape> made = lifetimes.Select((life, i) => new SaveShape($"{FLAGS}.{life}", result.flag_bytes[i],
         new JsonArray(result.flag_names.Where(name => program.flags[name].text("lifetime") == life)))).ToList();
      made.AddRange(lifetimes.Select((life, i) => new SaveShape($"{VARIABLES}.{life}", result.var_bytes[i],
                                                                new JsonArray(
         result.variables.Zip(result.variable_names).Where(one => one.First.lifetime == i)
               .OrderBy(one => one.First.offset).Select(one => entry_of(one.Second, one.First))))));
      made.Add(new SaveShape(NAMES, result.name_bytes, new JsonArray(
         result.placeholders.Zip(names).Where(one => one.First.kind == 0)
               .Select(one => new JsonArray { one.Second, (long)one.First.text, one.First.value }))));
      return made;
   }

   private static JsonArray entry_of(string name, CompiledVariable one)
   {
      JsonArray made = [name, (long)one.offset, (long)one.width, one.lowest < 0 ? 1L : 0L];

      if (!usual_ranges.TryGetValue(one.width, out (long, long) usual) || usual != (one.lowest, one.highest))
      {
         made.Add(one.lowest);
         made.Add(one.highest);
      }

      return made;
   }

   private static List<string> names_of(string scripts)
   {
      return JsonText.load(scripts).child("placeholders")?.Keys.ToList() ?? [];
   }

   private static string history_file(string scripts)
   {
      return Path.Combine(Path.GetDirectoryName(scripts)!, JsonText.load(scripts).text(KEY) ?? DEFAULT_FILE);
   }

   private static List<SaveShape> history(string path)
   {
      if (!File.Exists(path))
      {
         return [];
      }

      // The scripts' compiler checked the file's form before.
      return JsonText.load(path).objects(SHAPES).Select(one => new SaveShape(
         one.text("bank") ?? "", (int)one.integer("bytes", 0), one.array("entries") ?? [])).ToList();
   }

   private static bool is_same(SaveShape a, SaveShape b) => a.bank == b.bank && a.hash == b.hash;

   private static string name_of(object? entry) => Checks.shown(entry is JsonArray parts ? parts[0] : entry);

   private static string shown(uint hash)
   {
      return "0x" + hash.ToString($"X{HASH_DIGITS}", CultureInfo.InvariantCulture);
   }
}
