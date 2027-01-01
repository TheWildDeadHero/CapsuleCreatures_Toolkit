using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>The storage boxes.</summary>
internal sealed class StorageInfo
{
   /// <summary>The number of boxes.</summary>
   public int box_count { get; init; }

   /// <summary>The places of a box.</summary>
   public int box_size { get; init; }

   /// <summary>The bytes of a boxed creature.</summary>
   public required int record_bytes { get; init; }

   /// <summary>The boxes' names.</summary>
   public IReadOnlyList<string> names { get; init; } = [];

   /// <summary>The names' codes.</summary>
   public IReadOnlyList<List<int>> name_codes { get; init; } = [];

   /// <summary>The places of all boxes.</summary>
   public int slots => box_count * box_size;

   /// <summary>The bytes of all boxes.</summary>
   public int bytes => slots * record_bytes;
}

/// <summary>Checks the storage boxes.</summary>
internal static class StorageCompiler
{
   /// <summary>Stands for a box's number in a name.</summary>
   public const string NUMBER = "{n}";

   /// <summary>The names where nothing is said.</summary>
   public const string DEFAULT_NAMES = "Box {n}";

   /// <summary>Most characters of a name.</summary>
   public const int MAX_NAME_CHARACTERS = 16;

   private const int BITS_PER_BYTE = 8;

   private static readonly HashSet<string> keys = ["box_count", "box_size", "names"];

   /// <summary>Checks the section; null: no boxes.</summary>
   public static StorageInfo compile(object? value, RecordLayout layout, PlatformLimits limits, string where,
                                     BattleTexts texts)
   {
      int bytes = layout.box_bytes;

      if (value is null)
      {
         return new StorageInfo { record_bytes = bytes };
      }

      string place = $"{where}: storage";
      JsonObject given = check_keys(value, keys, place);
      int count = integer(given.get("box_count"), 1, limits.max_boxes, $"{place}.box_count");
      int size = integer(given.get("box_size"), 1, limits.max_box_slots, $"{place}.box_size");

      if (count * size > limits.max_box_slots)
      {
         throw new ManifestError($"{place}: {count} boxes of {size} slots are {count * size} slots; this platform " +
                                 $"holds {limits.max_box_slots} (max_box_slots)");
      }

      if (count * size * bytes > limits.max_storage_bytes)
      {
         throw new ManifestError($"{place}: {count * size} records of {bytes} bytes are {count * size * bytes} " +
                                 $"bytes; this platform holds {limits.max_storage_bytes} (max_storage_bytes)");
      }

      List<string> names = names_of(given.get("names", DEFAULT_NAMES), count, place);
      return new StorageInfo
      {
         box_count = count, box_size = size, record_bytes = bytes, names = names,
         name_codes = names.Select((name, i) => texts.text(name, $"{place}.names[{i}]")).ToList(),
      };
   }

   /// <summary>The engine's table.</summary>
   public static List<string> write(StorageInfo storage)
   {
      string names = string.Join(", ", storage.name_codes.Select((_, i) => $"kBoxName{i}"));
      return
      [
         "", "namespace capsule::storage {", "", "namespace {", "",
         .. storage.name_codes.Select((codes, i) => $"const text::Code kBoxName{i}[] = {{" +
                                                    string.Join(", ", codes.Select(c => $"0x{c:X2}")) +
                                                    $"}};   // {storage.names[i]}"),
         $"const text::Code* const kBoxNames[] = {{{(names.Length > 0 ? names : "nullptr")}}};",
         "", "} // namespace", "",
         $"const StorageData kStorage = {{kBoxNames, {storage.box_size}, {storage.box_count}, 0}};",
         $"static_assert({storage.slots} <= kMaxBoxSlots && {storage.box_count} <= kMaxBoxes);",
         $"static_assert({storage.bytes} <= kMaxStorageBytes, \"more boxed record bytes than this platform's engine " +
         "holds\");",
         "", "} // namespace capsule::storage", "",
      ];
   }

   /// <summary>The constants for the game's code.</summary>
   public static List<string> write_ids(StorageInfo storage)
   {
      return
      [
         $"inline constexpr int NUM_BOXES = {storage.box_count};",
         $"inline constexpr int BOX_SIZE = {storage.box_size};",
         "/// Record bytes of every storage slot (capsule::storage::Buffer's first size).",
         $"inline constexpr uint32_t STORAGE_BYTES = {storage.bytes};",
         "/// Bytes of the storage slots' used bits (capsule::storage::Buffer's second size).",
         $"inline constexpr uint32_t STORAGE_USED_BYTES = {used_bytes(storage.slots)};", "",
      ];
   }

   /// <summary>The bytes that tell which places are used, a bit each.</summary>
   public static int used_bytes(int slots) => (slots + BITS_PER_BYTE - 1) / BITS_PER_BYTE;

   private static List<string> names_of(object? value, int count, string place)
   {
      if (value is string pattern)
      {
         value = new JsonArray(Enumerable.Range(1, count).Select(i => pattern.Replace(NUMBER, i.ToString())));
      }

      if (value is not JsonArray names || names.Count != count || names.Any(name => name is not string))
      {
         throw new ManifestError($"{place}.names: a list of {count} names, or one name with {NUMBER}");
      }

      for (int i = 0; i < names.Count; i++)
      {
         if (length((string)names[i]!) is 0 or > MAX_NAME_CHARACTERS)
         {
            throw new ManifestError($"{place}.names[{i}]: 1 to {MAX_NAME_CHARACTERS} letters, got {quote(names[i])}");
         }
      }

      return names.Cast<string>().ToList();
   }
}
