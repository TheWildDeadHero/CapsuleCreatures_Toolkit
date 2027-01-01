using System.Globalization;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>The boxes where the player keeps creatures.</summary>
internal static class Storage
{
   /// <summary>The structure's key.</summary>
   public const string KEY = "storage";

   /// <summary>How many boxes there are.</summary>
   public const string COUNT = "box_count";

   /// <summary>How many creatures a box holds.</summary>
   public const string SIZE = "box_size";

   private const string NAMES = "names";
   private const long NEW_COUNT = 8;
   private const long NEW_SIZE = 30;

   /// <summary>Whether the game has boxes.</summary>
   public static bool is_stated(BattleProject project) => project.structure.data.child(KEY) is not null;

   /// <summary>How many boxes there are and how many creatures each holds.</summary>
   public static (long count, long size) sizes(BattleProject project)
   {
      JsonObject? given = project.structure.data.child(KEY);
      return (given?.get(COUNT) as long? ?? 0, given?.get(SIZE) as long? ?? 0);
   }

   /// <summary>The text all boxes are named by, or null while each has its own name.</summary>
   public static string? pattern(BattleProject project)
   {
      return (project.structure.data.child(KEY)?.get(NAMES, StorageCompiler.DEFAULT_NAMES) ??
              StorageCompiler.DEFAULT_NAMES) as string;
   }

   /// <summary>The names of the boxes.</summary>
   public static List<string> names(BattleProject project)
   {
      return pattern(project) is string text
         ? Enumerable.Range(1, (int)sizes(project).count).Select(number => named(text, number)).ToList()
         : project.structure.data.child(KEY)!.array(NAMES)?.Select(StructureWords.shown).ToList() ?? [];
   }

   /// <summary>Gives the game boxes.</summary>
   public static void enable(BattleProject project, long count = NEW_COUNT, long size = NEW_SIZE)
   {
      if (is_stated(project))
      {
         throw new DocumentError("the structure states storage boxes already");
      }

      JsonObject made = new() { [COUNT] = whole(count, COUNT), [SIZE] = whole(size, SIZE) };
      project.guarded(() => project.structure.data[KEY] = made);
   }

   /// <summary>Takes the boxes away.</summary>
   public static void disable(BattleProject project)
   {
      live(project);
      project.guarded(() => project.structure.data.Remove(KEY));
   }

   /// <summary>Changes the number of boxes or their size.</summary>
   public static void set(BattleProject project, string field, long value)
   {
      whole(value, field);
      JsonObject given = live(project);
      project.guarded(() =>
      {
         given[field] = value;

         if (field == COUNT && given.array(NAMES) is JsonArray names)
         {
            IEnumerable<object?> more = Enumerable.Range(names.Count + 1, (int)Math.Max(0, value - names.Count))
                                                  .Select(number => named(StorageCompiler.DEFAULT_NAMES, number));
            given[NAMES] = new JsonArray(names.Concat(more).Take((int)value));
         }
      });
   }

   /// <summary>Names all boxes by a text with their number.</summary>
   public static void set_pattern(BattleProject project, string text) => set_names(project, text);

   /// <summary>Gives one box a name of its own; then each has one.</summary>
   public static void rename(BattleProject project, int box, string name)
   {
      List<string> all = names(project);

      if (box < 0 || box >= all.Count)
      {
         throw new DocumentError($"no box {box} ({all.Count} boxes)");
      }

      all[box] = name.Trim();
      set_names(project, new JsonArray(all));
   }

   /// <summary>How much the boxes take of what the platforms have.</summary>
   public static (string text, bool is_over) budget(BattleProject project)
   {
      List<string> targets = project.targets();
      (long count, long size) = sizes(project);
      long bytes = count * size * (project.compile(targets[0]).battle?.layout.bytes ?? 0);
      int boxes = Targets.least(targets, one => one.max_boxes);
      int slots = Targets.least(targets, one => one.max_box_slots);
      int room = Targets.least(targets, one => one.max_storage_bytes);
      return ($"{count}/{boxes} boxes, {count * size}/{slots} slots, {bytes}/{room} B of records " +
              $"({string.Join(", ", targets)})", count > boxes || count * size > slots || bytes > room);
   }

   private static void set_names(BattleProject project, object names)
   {
      JsonObject given = live(project);
      project.guarded(() => given.put(NAMES, Equals(names, StorageCompiler.DEFAULT_NAMES) ? null : names));
   }

   private static string named(string text, int number)
   {
      return text.Replace(StorageCompiler.NUMBER, number.ToString(CultureInfo.InvariantCulture),
                          StringComparison.Ordinal);
   }

   private static JsonObject live(BattleProject project)
   {
      return project.structure.data.child(KEY) ??
             throw new DocumentError("the structure states no storage boxes: enable them first");
   }

   private static long whole(long value, string field)
   {
      return value >= 1 ? value : throw new DocumentError($"{field}: 1 or more (got {value})");
   }
}
