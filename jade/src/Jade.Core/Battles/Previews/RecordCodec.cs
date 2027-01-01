using System.Buffers.Binary;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Battles.Previews;

/// <summary>A creature's record as the engine stores it: its values packed into bits and read back.</summary>
internal static class RecordCodec
{
   private const int BYTE_BITS = 8;

   private static readonly HashSet<int> all_ones =
      [RecordLayout.number_of("moves"), RecordLayout.number_of("nickname")];

   private static readonly List<int> per_stat = [.. RecordLayout.PER_STAT_ROLES.Select(RecordLayout.number_of)];

   /// <summary>The roles the record holds: the engine's by number, then the custom ones.</summary>
   /// <param name="table">The game's transfer table.</param>
   /// <param name="is_canonical">Whether the custom roles come in the order of their keys.</param>
   public static List<int> held(TransferTable table, bool is_canonical = false)
   {
      IEnumerable<int> own = is_canonical ? table.custom_order : Enumerable.Range(0, table.custom_keys.Count);
      return [.. Enumerable.Range(0, RecordLayout.ROLES.Count).Where(id =>
                                                                     table.layout.offsets[id] != RecordLayout.ABSENT),
              .. own.Select(i => RecordLayout.FIRST_CUSTOM + i)];
   }

   /// <summary>Whether a role has an element per stat.</summary>
   public static bool is_per_stat(int role) => per_stat.Contains(role);

   /// <summary>Whether a role's empty value has every bit set.</summary>
   public static bool is_all_ones(int role) => all_ones.Contains(role);

   /// <summary>The name, bits, elements and first bit of a role.</summary>
   public static (string name, int width, int count, int offset) shape_of(TransferTable table, int role)
   {
      if (role < RecordLayout.FIRST_CUSTOM)
      {
         return (RecordLayout.ROLE_NAMES[role], table.layout.widths[role], table.layout.counts[role],
                 table.layout.offsets[role]);
      }

      CustomRole own = table.layout.custom[role - RecordLayout.FIRST_CUSTOM];
      return (own.name, own.width, own.count, own.offset ?? 0);
   }

   /// <summary>The highest value of a role.</summary>
   public static long highest(TransferTable table, int role) => (1L << shape_of(table, role).width) - 1;

   /// <summary>What a role holds when a transfer doesn't say.</summary>
   public static long usual(TransferTable table, int role, int element)
   {
      return role >= RecordLayout.FIRST_CUSTOM ? table.layout.custom[role - RecordLayout.FIRST_CUSTOM].default_value
         : is_all_ones(role) ? highest(table, role)
         : is_per_stat(role) ? table.stat_defaults[element][per_stat.IndexOf(role)] : 0;
   }

   /// <summary>Reads some bits, the lowest first.</summary>
   public static long read(ReadOnlySpan<byte> data, int bit, int bits)
   {
      long value = 0;

      for (int i = 0; i < bits; i++)
      {
         int at = bit + i;
         value |= (long)((data[at / BYTE_BITS] >> (at % BYTE_BITS)) & 1) << i;
      }

      return value;
   }

   /// <summary>Writes some bits, the lowest first.</summary>
   public static void write(Span<byte> data, int bit, int bits, long value)
   {
      for (int i = 0; i < bits; i++)
      {
         int at = bit + i;
         int mask = 1 << (at % BYTE_BITS);
         data[at / BYTE_BITS] = (byte)(((value >> i) & 1) != 0 ? data[at / BYTE_BITS] | mask
                                       : data[at / BYTE_BITS] & ~mask);
      }
   }

   /// <summary>An element of a role in a record.</summary>
   public static long get(TransferTable table, ReadOnlySpan<byte> record, int role, int element)
   {
      (_, int width, _, int offset) = shape_of(table, role);
      return read(record, offset + element * width, width);
   }

   /// <summary>Sets an element of a role in a record.</summary>
   public static void put(TransferTable table, Span<byte> record, int role, int element, long value)
   {
      (_, int width, _, int offset) = shape_of(table, role);
      write(record, offset + element * width, width, value);
   }

   /// <summary>Packs values by role: a number, a list, or a number per stat.</summary>
   /// <exception cref="DocumentError">The layout cannot hold a value.</exception>
   public static byte[] pack(TransferTable table, JsonObject values)
   {
      byte[] record = new byte[table.layout.bytes];

      foreach (CustomRole own in table.layout.custom)
      {
         for (int element = 0; element < own.count; element++)
         {
            put(table, record, own.id, element, own.default_value);
         }
      }

      foreach ((string name, object? value) in values)
      {
         int role = table.layout.find(name)?.id ??
                    throw new DocumentError($"the layout holds no role {Checks.quote(name)}");

         foreach ((int element, object? one) in elements_of(table, role, name, value))
         {
            if (one is not long number || number < 0 || number > highest(table, role))
            {
               throw new DocumentError($"{name}[{element}]: {JsonText.repr(one)} does not fit " +
                                       $"{shape_of(table, role).width} bits");
            }

            put(table, record, role, element, number);
         }
      }

      return record;
   }

   /// <summary>The values of a record by role.</summary>
   public static JsonObject unpack(TransferTable table, byte[] record)
   {
      JsonObject found = [];

      foreach (int role in held(table))
      {
         (string name, _, int count, _) = shape_of(table, role);
         List<object?> values = [.. Enumerable.Range(0, count).Select(i => (object?)get(table, record, role, i))];
         bool is_single = role >= RecordLayout.FIRST_CUSTOM ? count == 1
            : RecordLayout.ROLES[role].rule == CountRule.One;
         found[name] = is_per_stat(role)
            ? new JsonObject(table.stat_names.Zip(values, (stat, value) => KeyValuePair.Create(stat, value)))
            : is_single ? values[0] : new JsonArray(values);
      }

      return found;
   }

   /// <summary>The bytes that hold some bits.</summary>
   public static int bytes_of(int bits) => (bits + BYTE_BITS - 1) / BYTE_BITS;

   /// <summary>A key as its bytes, the lowest first.</summary>
   public static byte[] bytes_of(uint key)
   {
      byte[] bytes = new byte[sizeof(uint)];
      BinaryPrimitives.WriteUInt32LittleEndian(bytes, key);
      return bytes;
   }

   private static IEnumerable<(int element, object? value)> elements_of(TransferTable table, int role, string name,
                                                                        object? value)
   {
      if (is_per_stat(role))
      {
         JsonObject given = value as JsonObject ??
                            throw new DocumentError($"{name}: a per-stat role takes {{stat name: value}}");
         List<string> unknown = [.. given.Keys.Where(stat => !table.stat_names.Contains(stat)).Order(PythonText.order)];
         return unknown.Count == 0
            ? given.Select(one => (table.stat_names.ToList().IndexOf(one.Key), one.Value))
            : throw new DocumentError($"{name}: no stat {string.Join(", ", unknown)}");
      }

      if (value is not JsonArray all)
      {
         return [(0, value)];
      }

      int most = shape_of(table, role).count;
      return all.Count <= most ? all.Select((one, i) => (i, one))
         : throw new DocumentError($"{name}: at most {most} elements");
   }
}
