using System.Buffers.Binary;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.TestSaves;

/// <summary>The bytes of a save's sections, as the engine reads them.</summary>
/// <param name="battle">The battle.</param>
internal sealed class SaveSections(BattleInfo battle)
{
   private const int BITS_PER_BYTE = 8;
   private const string VARIABLES = "vars";

   private readonly RecordLayout layout = battle.layout;

   /// <summary>The bag: each pocket's items with their counts.</summary>
   /// <param name="bag">The items' numbers and counts by the pockets' numbers.</param>
   public byte[] bag(IReadOnlyDictionary<int, List<(int item, int count)>> bag)
   {
      List<byte> made = [(byte)battle.inventory.pockets.Count];

      foreach ((int i, PocketInfo pocket) in battle.inventory.pockets.Index())
      {
         List<(int item, int count)> slots = sorted(pocket, bag.GetValueOrDefault(i) ?? []);
         made.AddRange(u16(slots.Count));

         foreach ((int item, int count) in slots)
         {
            made.AddRange(u32(battle.inventory.items[item]!.save_key));
            made.AddRange(u16(count));
         }
      }

      return [.. made];
   }

   /// <summary>A party without creatures.</summary>
   public byte[] party() => [.. u32(layout.record_hash), .. u16(layout.bytes), 0];

   /// <summary>The boxed creatures.</summary>
   /// <exception cref="DocumentError">A place is past the last box.</exception>
   public byte[] boxes(SortedDictionary<long, byte[]> records, long current)
   {
      StorageInfo storage = battle.storage;

      if (storage.slots == 0)
      {
         return [];
      }

      byte[] used = new byte[StorageCompiler.used_bytes(storage.slots)];

      foreach (long slot in records.Keys)
      {
         if (slot < 0 || slot >= storage.slots)
         {
            throw new DocumentError($"storage slot {slot}: the boxes have {storage.slots} slots");
         }

         used[slot / BITS_PER_BYTE] |= (byte)(1 << (int)(slot % BITS_PER_BYTE));
      }

      return
      [
         .. u32(layout.record_hash), .. u16(storage.record_bytes), (byte)storage.box_count, .. u16(storage.box_size),
         (byte)current, .. used, .. records.Values.SelectMany(record => sized(record, storage.record_bytes)),
      ];
   }

   /// <summary>The nurseries.</summary>
   public byte[] nurseries(IReadOnlyDictionary<int, NurseryRecords> held)
   {
      IReadOnlyList<NurseryInfo> all = battle.combine.nurseries;

      if (all.Count == 0)
      {
         return [];
      }

      List<byte> heads = [.. u32(layout.record_hash), .. u16(layout.bytes)];
      List<byte> body = [];
      heads.AddRange(all.Count > 1 ? [(byte)all.Count] : []);

      foreach ((int i, NurseryInfo one) in all.Index())
      {
         NurseryRecords own = held.GetValueOrDefault(i) ?? new NurseryRecords([], null);

         foreach ((long level, long gained, byte[] record) in own.held.Values)
         {
            body.AddRange([(byte)level, .. u32((uint)gained), .. sized(record, layout.bytes)]);
         }

         body.AddRange(own.result is byte[] waiting ? sized(waiting, layout.bytes) : []);
         heads.AddRange(all.Count > 1 ? u32(one.key) : []);
         heads.AddRange([(byte)one.slots, (byte)own.held.Keys.Sum(slot => 1 << (int)slot),
                         (byte)(own.result is null ? 0 : 1)]);
      }

      return [.. heads, .. body];
   }

   /// <summary>The contacts of the calls, none of them known yet.</summary>
   public byte[] contacts()
   {
      return battle.calls is not CallInfo calls ? [] :
      [
         .. u32(layout.record_hash), .. u16(layout.bytes), (byte)calls.lists.Count,
         .. calls.lists.SelectMany(list => (byte[])[.. u32(list.key), 0]),
      ];
   }

   /// <summary>The scripts' flags, variables and names; only the given variables hold something.</summary>
   /// <exception cref="DocumentError">There is no such variable.</exception>
   public static byte[] scripts(IReadOnlyList<SaveShape> shapes, IReadOnlyDictionary<string, long> values)
   {
      Dictionary<string, long> left = new(values);
      List<byte> body = [];
      int count = 0;

      foreach ((int i, SaveShape shape) in shapes.Index())
      {
         byte[] data = new byte[shape.bytes];

         foreach (JsonArray entry in shape.kind == VARIABLES ? shape.entries.OfType<JsonArray>() : [])
         {
            if (left.Remove((string)entry[0]!, out long value))
            {
               put(data, entry, value);
            }
         }

         if (shape.bytes > 0)
         {
            count++;
            body.AddRange([(byte)i, .. u32(shape.hash), .. u16(shape.bytes), .. data]);
         }
      }

      return left.Count > 0
         ? throw new DocumentError($"no script variable {string.Join(", ", left.Keys.Order(StringComparer.Ordinal))}")
         : count > 0 ? [(byte)count, .. body] : [];
   }

   private List<(int item, int count)> sorted(PocketInfo pocket, List<(int item, int count)> slots)
   {
      const int BY_INDEX = 1;
      const int BY_NAME = 2;
      return (pocket.flags & InventoryCompiler.KEEPS_EMPTY) != 0 ? slots : pocket.sort switch
      {
         BY_INDEX => slots.OrderBy(slot => slot.item).ToList(),
         BY_NAME => slots.OrderBy(slot => battle.items[slot.item - 1].name, Comparer<List<int>>.Create(compare))
                         .ThenBy(slot => slot.item).ToList(),
         _ => slots,
      };
   }

   private static int compare(List<int>? a, List<int>? b)
   {
      return a!.Zip(b!).Select(one => one.First.CompareTo(one.Second)).FirstOrDefault(one =>
                                                                                      one != 0) is var found and not 0
         ? found : a!.Count.CompareTo(b!.Count);
   }

   private static void put(byte[] data, JsonArray entry, long value)
   {
      const int PLAIN_FIELDS = 4;
      const int LOWEST_AT = 4;
      const int HIGHEST_AT = 5;
      int offset = (int)(long)entry[1]!;
      int width = (int)(long)entry[2]!;
      (long low, long high) = entry.Count > PLAIN_FIELDS ? ((long)entry[LOWEST_AT]!, (long)entry[HIGHEST_AT]!)
         : SaveShapes.usual_range(width);
      byte[] bytes = new byte[sizeof(long)];
      BinaryPrimitives.WriteInt64LittleEndian(bytes, Math.Clamp(value, low, high));
      bytes.AsSpan(0, width).CopyTo(data.AsSpan(offset));
   }

   private static byte[] sized(byte[] record, int size)
   {
      Array.Resize(ref record, size);
      return record;
   }

   private static byte[] u16(int value) => [(byte)value, (byte)(value >> BITS_PER_BYTE)];

   private static byte[] u32(uint value)
   {
      byte[] made = new byte[sizeof(uint)];
      BinaryPrimitives.WriteUInt32LittleEndian(made, value);
      return made;
   }
}
