using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Projects;

/// <summary>A build setting of a game.</summary>
/// <param name="setting">The setting.</param>
/// <param name="value">The value the build takes.</param>
/// <param name="is_given">Whether the project manifest sets it.</param>
/// <param name="problem">Why the manifest's value does not count, or null.</param>
internal sealed record SettingRow(BuildSetting setting, int value, bool is_given, string? problem = null)
{
   public string shown => setting.show(value);
}

/// <summary>The build settings of a project manifest.</summary>
internal static partial class BuildSettings
{
   /// <summary>The key of the memory of a game's screens.</summary>
   public const string SCREEN_ARENA = "screen_arena_bytes";

   private const string BUILD = "build";
   private const string BUDGETS = "memory_budgets";
   private const string OWNERS = "owners";
   private const string GLOBAL_OWNER = "(global)";
   private const int KILOBYTE = 1024;
   private const int WORD = 4;
   private const int MIN_SLOTS = 4;
   private const int MAX_SLOTS = 128;

   /// <summary>Cycles in one vertical blank: its lines and the cycles of each.</summary>
   private const int BLANK_CYCLES = 68 * 1232;

   /// <summary>Cycles of the largest piece copied at once; the budget must be more than four of them.</summary>
   private const int PIECE_CYCLES = 64 + 4 * KILOBYTE / WORD * 6;

   private const int PIECES = 4;

   /// <summary>The settings, in the order they are shown.</summary>
   public static readonly IReadOnlyList<BuildSetting> all =
   [
      new("vram_must_land_slots", 32, MIN_SLOTS, MAX_SLOTS,
          "VRAM queue: must-land ring slots (palettes, tilemap rows; all land at the next VBlank)")
      {
         is_power_of_two = true,
      },
      new("vram_streaming_slots", 64, MIN_SLOTS, MAX_SLOTS,
          "VRAM queue: streaming ring slots (tiles and large loads, 4 KB pieces while the budget lasts)")
      {
         is_power_of_two = true,
      },
      new("vram_budget_cycles", BLANK_CYCLES - 16 * KILOBYTE, PIECES * (PIECE_CYCLES + 1), BLANK_CYCLES,
          "VRAM queue: cycles of each VBlank for uploads (the rest is register and OAM copies and, later, the audio " +
          "mix)"),
      new(BuildSetting.WAIT_STATES, 0x4014, 0, ushort.MaxValue,
          "GBA: WAITCNT at start-up (ROM and SRAM wait states, prefetch); the queue's cost table assumes the default " +
          "ROM 3/1")
      {
         is_hex = true,
      },
      new(SCREEN_ARENA, 32 * KILOBYTE, KILOBYTE, 192 * KILOBYTE,
          "Screens: bytes of the screen arena (EWRAM on the GBA) the open screens borrow their buffers from; it " +
          "holds the deepest chain of screens open at once (capsule/screen/arena.h)")
      {
         multiple = WORD,
      },
   ];

   /// <summary>The memory regions a budget may name, and their size.</summary>
   private static readonly OrderedDictionary<string, int> regions = new()
   {
      ["iwram"] = 32 * KILOBYTE, ["iwram_code"] = 32 * KILOBYTE, ["iwram_data"] = 32 * KILOBYTE,
      ["ewram"] = 256 * KILOBYTE,
   };

   /// <summary>The values a manifest's "build" sets.</summary>
   /// <exception cref="DocumentError">The build would refuse it.</exception>
   public static OrderedDictionary<string, int> parse(object? build)
   {
      OrderedDictionary<string, int> found = [];

      foreach ((string key, object? raw) in build switch
               {
                  null => [],
                  JsonObject given => given,
                  _ => throw new DocumentError("\"build\" must be an object"),
               })
      {
         if (key == BUDGETS)
         {
            check_budgets(raw);
         }
         else
         {
            BuildSetting setting = all.FirstOrDefault(known => known.key == key) ??
                                   throw new DocumentError($"unknown build setting {JsonText.repr(key)} (known: " +
                                                           $"{known_keys}, {BUDGETS})");
            found[key] = setting.parse(raw);
         }
      }

      return found;
   }

   /// <summary>Every setting with the value the build takes.</summary>
   /// <exception cref="DocumentError">The manifest's "build" is no object.</exception>
   public static List<SettingRow> rows(Document project)
   {
      JsonObject build = section(project);
      return all.Select(setting =>
      {
         if (!build.ContainsKey(setting.key))
         {
            return new SettingRow(setting, setting.missing, false);
         }

         try
         {
            return new SettingRow(setting, setting.parse(build[setting.key]), true);
         }
         catch (DocumentError e)
         {
            return new SettingRow(setting, setting.missing, true, e.Message);
         }
      }).ToList();
   }

   /// <summary>What is wrong with the settings, and what may make the game slow.</summary>
   public static List<(bool is_error, string text)> problems(Document project)
   {
      OrderedDictionary<string, int> values;

      try
      {
         values = parse(project.data.get(BUILD));
      }
      catch (DocumentError e)
      {
         return [(true, e.Message)];
      }

      int value = values.GetValueOrDefault(BuildSetting.WAIT_STATES, of(BuildSetting.WAIT_STATES).missing);
      Dictionary<string, object> waits = WaitStates.fields.ToDictionary(
         field => field.name, field => field.choices[WaitStates.choice(field, value)]);
      List<(bool is_error, string text)> found = [];

      if (waits["ws0_first"] is not 3L || waits["ws0_second"] is not 1L)
      {
         found.Add((false, $"ROM wait states are {waits["ws0_first"]}/{waits["ws0_second"]}: the VRAM queue's cost " +
                           "table assumes 3/1, so ROM uploads may take longer than it estimates"));
      }

      if (waits["prefetch"] is not "on")
      {
         found.Add((false, "the prefetch buffer is off: code in ROM runs noticeably slower"));
      }

      return found;
   }

   /// <summary>Sets a value.</summary>
   /// <exception cref="DocumentError">The build would refuse it.</exception>
   public static void set(Document project, string key, object? raw)
   {
      BuildSetting setting = of(key);
      object stored = setting.stored(setting.parse(raw));
      section(project);
      project.edit($"Set {key}", () => project.data.child_or_new(BUILD)[key] = stored);
   }

   /// <summary>Goes back to the engine's value.</summary>
   public static void clear(Document project, string key)
   {
      if (!section(project).ContainsKey(of(key).key))
      {
         return;
      }

      project.edit($"Use the default {key}", () =>
      {
         JsonObject build = project.data.child(BUILD)!;
         build.Remove(key);

         if (build.Count == 0)
         {
            project.data.Remove(BUILD);
         }
      });
   }

   /// <summary>Changes one field of the wait states.</summary>
   /// <exception cref="DocumentError">The field has no such choice.</exception>
   public static void set_wait_field(Document project, WaitField field, object? wanted)
   {
      int now = rows(project).First(row => row.setting.key == BuildSetting.WAIT_STATES).value;
      set(project, BuildSetting.WAIT_STATES, (long)WaitStates.with(now, field, wanted));
   }

   private static string known_keys => string.Join(", ", all.Select(setting => setting.key));

   private static BuildSetting of(string key)
   {
      return all.FirstOrDefault(setting => setting.key == key) ??
             throw new DocumentError($"unknown build setting {JsonText.repr(key)} (known: {known_keys})");
   }

   private static JsonObject section(Document project)
   {
      return project.data.get(BUILD, new JsonObject()) as JsonObject ??
             throw new DocumentError("\"build\" must be an object; fix project.json by hand");
   }

   /// <summary>Checks the most memory the parts of a GBA build may take.</summary>
   private static void check_budgets(object? raw)
   {
      if (raw is null)
      {
         return;
      }

      JsonObject given = raw as JsonObject ?? throw new DocumentError($"{BUDGETS} must be an object");
      JsonObject owners = given.get(OWNERS, new JsonObject()) as JsonObject ??
                          throw new DocumentError($"{BUDGETS}.{OWNERS} must be an object of owner -> region budgets");

      foreach ((string owner, object? budgets) in owners)
      {
         if (owner != GLOBAL_OWNER && !owner_name().IsMatch(owner))
         {
            throw new DocumentError($"{BUDGETS}: owner {JsonText.repr(owner)} is not a namespace (such as " +
                                    $"capsule::audio) or {GLOBAL_OWNER}");
         }

         check_regions(budgets, $"{BUDGETS}.{OWNERS}.{owner}");
      }

      check_regions(given, BUDGETS, OWNERS);
   }

   private static void check_regions(object? raw, string where, string? skipped = null)
   {
      string known = string.Join(", ", regions.Keys);
      JsonObject given = raw as JsonObject ??
                         throw new DocumentError($"{where} must be an object of region budgets ({known})");

      foreach ((string region, object? value) in given.Where(entry => entry.Key != skipped))
      {
         if (!regions.TryGetValue(region, out int most))
         {
            throw new DocumentError($"{where}: unknown region {JsonText.repr(region)} (regions: {known})");
         }

         new BuildSetting($"{where}.{region}", 0, 0, most, where).parse(value);
      }
   }

   [GeneratedRegex(@"^[A-Za-z_]\w*(::[A-Za-z_]\w*)*\z")]
   private static partial Regex owner_name();
}
