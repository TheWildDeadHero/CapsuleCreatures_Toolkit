using System.Buffers.Binary;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Previews;

/// <summary>What happened to a creature on its way into another game.</summary>
/// <param name="record">Its values in the game it came to.</param>
/// <param name="received">The roles that arrived whole.</param>
/// <param name="is_narrowed">Whether a value was too high for its new role.</param>
/// <param name="is_dropped">Whether the new game has no place for something.</param>
/// <param name="is_defaulted">Whether something was not sent.</param>
/// <param name="is_egg">Whether it was an egg and the new game has no eggs.</param>
internal sealed record ImportedRecord(JsonObject record, IReadOnlySet<string> received, bool is_narrowed,
                                      bool is_dropped, bool is_defaulted, bool is_egg)
{
   /// <summary>What happened, in words.</summary>
   public List<string> flags =>
   [
      .. new[]
      {
         (is_narrowed, "narrowed"), (is_dropped, "dropped"), (is_defaulted, "defaulted"), (is_egg, "egg"),
      }.Where(one => one.Item1).Select(one => one.Item2),
   ];
}

/// <summary>Sends a creature's record from one game to another as the engine does.</summary>
internal static class RecordExchange
{
   private const byte VERSION = 2;
   private const int HEADER_BYTES = 2;
   private const int KEY_BYTES = sizeof(uint);
   private const int SHAPE_BYTES = 2;
   private const int MAX_BITS = 32;
   private const int BYTE_BITS = 8;

   private sealed record SentRole(bool is_custom, uint key, int width, int count, int bit);

   /// <summary>Packs a creature for any game.</summary>
   public static byte[] send(TransferTable table, JsonObject values)
   {
      byte[] record = RecordCodec.pack(table, values);
      List<int> held = RecordCodec.held(table, true);
      ulong mask = held.Where(role => role < RecordLayout.ROLES.Count).Aggregate(0UL,
                                                                                 (all, role) => all | (1UL << role));
      List<byte> sent = [VERSION, (byte)RecordLayout.ROLES.Count];
      sent.AddRange(BitConverter.GetBytes(mask).Take(RecordCodec.bytes_of(RecordLayout.ROLES.Count)));

      foreach ((IReadOnlyList<uint> keys, IReadOnlyList<int> order) in
               new[] { (table.custom_keys, table.custom_order), (table.stat_keys, table.stat_order) })
      {
         sent.Add((byte)keys.Count);
         sent.AddRange(order.SelectMany(i => RecordCodec.bytes_of(keys[i])));
      }

      List<(int role, int width, int count)> shapes = held.Select(role => (role, RecordCodec.shape_of(table, role)))
         .Select(one => (one.role, one.Item2.width, one.Item2.count)).ToList();
      sent.AddRange(shapes.SelectMany(shape => new[] { (byte)shape.width, (byte)shape.count }));
      byte[] values_sent = new byte[RecordCodec.bytes_of(shapes.Sum(shape => shape.width * shape.count))];
      int bit = 0;

      foreach ((int role, int width, int count) in shapes)
      {
         for (int element = 0; element < count; element++, bit += width)
         {
            int from = RecordCodec.is_per_stat(role) ? table.stat_order[element] : element;
            RecordCodec.write(values_sent, bit, width, RecordCodec.get(table, record, role, from));
         }
      }

      return [.. sent, .. values_sent];
   }

   /// <summary>Takes a creature that another game sent.</summary>
   /// <exception cref="DocumentError">The data is damaged.</exception>
   public static ImportedRecord receive(TransferTable table, byte[] data)
   {
      (List<SentRole> roles, List<uint> stats) = parse(data);
      return new Receiver(table, data, roles, stats).run();
   }

   private static (List<SentRole> roles, List<uint> stats) parse(byte[] data)
   {
      need(data, HEADER_BYTES);

      if (data[0] != VERSION)
      {
         throw new DocumentError("BadVersion");
      }

      int engine_count = data[1];
      int at = HEADER_BYTES + RecordCodec.bytes_of(engine_count);
      need(data, at);
      List<uint> own = Enumerable.Range(0, engine_count)
         .Where(id => RecordCodec.read(data, HEADER_BYTES * BYTE_BITS + id, 1) != 0).Select(id => (uint)id).ToList();
      List<uint> custom = keys_at(data, ref at);
      List<uint> stats = keys_at(data, ref at);
      int count = own.Count + custom.Count;
      need(data, at + SHAPE_BYTES * count);
      int bit = (at + SHAPE_BYTES * count) * BYTE_BITS;
      List<SentRole> roles = [];

      foreach ((bool is_custom, uint key) in own.Select(key => (false, key)).Concat(custom.Select(key => (true, key))))
      {
         (int width, int elements) = (data[at], data[at + 1]);

         if (width is < 1 or > MAX_BITS || elements < 1 ||
             (!is_custom && RecordCodec.is_per_stat((int)key) && elements != stats.Count))
         {
            throw new DocumentError("BadShape");
         }

         roles.Add(new SentRole(is_custom, key, width, elements, bit));
         bit += width * elements;
         at += SHAPE_BYTES;
      }

      need(data, RecordCodec.bytes_of(bit));
      return (roles, stats);
   }

   private static List<uint> keys_at(byte[] data, ref int at)
   {
      need(data, at + 1);
      int first = at + 1;
      at = first + data[at] * KEY_BYTES;
      need(data, at);
      List<uint> keys = [];

      for (int i = first; i < at; i += KEY_BYTES)
      {
         keys.Add(BinaryPrimitives.ReadUInt32LittleEndian(data.AsSpan(i)));
      }

      return keys.Zip(keys.Skip(1)).All(pair => pair.First < pair.Second) ? keys : throw new DocumentError("BadShape");
   }

   private static void need(byte[] data, int bytes)
   {
      if (data.Length < bytes)
      {
         throw new DocumentError("Truncated");
      }
   }

   private sealed class Receiver(TransferTable table, byte[] data, List<SentRole> roles, List<uint> stats)
   {
      private readonly byte[] record = new byte[table.layout.bytes];
      private readonly HashSet<int> narrowed = [];
      private bool is_dropped;
      private bool is_egg;

      public ImportedRecord run()
      {
         List<int> held = RecordCodec.held(table);

         foreach (int role in held)
         {
            for (int element = 0; element < RecordCodec.shape_of(table, role).count; element++)
            {
               RecordCodec.put(table, record, role, element, RecordCodec.usual(table, role, element));
            }
         }

         foreach (SentRole sent in roles)
         {
            take(sent, held);
         }

         List<int> whole = held.Where(is_whole).ToList();
         HashSet<string> received = [.. whole.Where(role => !narrowed.Contains(role))
                                             .Select(role => RecordCodec.shape_of(table, role).name)];
         return new ImportedRecord(RecordCodec.unpack(table, record), received, narrowed.Count > 0, is_dropped,
                                   whole.Count < held.Count, is_egg);
      }

      private int? role_of(SentRole sent, List<int> held)
      {
         int at = sent.is_custom ? table.custom_keys.ToList().IndexOf(sent.key) : -1;
         int role = sent.is_custom ? RecordLayout.FIRST_CUSTOM + at : (int)sent.key;
         return (sent.is_custom && at < 0) || !held.Contains(role) ? null : role;
      }

      private void take(SentRole sent, List<int> held)
      {
         if (role_of(sent, held) is not int role)
         {
            is_dropped = true;
            is_egg |= sent.is_custom && sent.key == LayoutCompiler.role_key(TransferTable.EGG_ROLE) &&
                      RecordCodec.read(data, sent.bit, sent.width) != 0;
            return;
         }

         for (int element = 0; element < sent.count; element++)
         {
            take(sent, role, element);
         }
      }

      private void take(SentRole sent, int role, int element)
      {
         long value = RecordCodec.read(data, sent.bit + element * sent.width, sent.width);
         long top = RecordCodec.highest(table, role);
         bool is_empty = RecordCodec.is_all_ones(role) && value == (1L << sent.width) - 1;
         bool is_cut = !is_empty && value > top;
         value = is_empty || is_cut ? top : value;
         int to = RecordCodec.is_per_stat(role) ? table.stat_keys.ToList().IndexOf(stats[element]) : element;

         if (to < 0)
         {
            is_dropped = true;
         }
         else if (to >= RecordCodec.shape_of(table, role).count)
         {
            is_dropped |= value != RecordCodec.usual(table, role, element);
         }
         else
         {
            if (is_cut)
            {
               narrowed.Add(role);
            }

            RecordCodec.put(table, record, role, to, value);
         }
      }

      private bool is_whole(int role)
      {
         bool is_custom = role >= RecordLayout.FIRST_CUSTOM;
         uint key = is_custom ? table.custom_keys[role - RecordLayout.FIRST_CUSTOM] : (uint)role;
         SentRole? sent = roles.FirstOrDefault(one => one.is_custom == is_custom && one.key == key);
         return sent is not null && (RecordCodec.is_per_stat(role) ? table.stat_keys.All(stats.Contains)
                                        : RecordCodec.shape_of(table, role).count <= sent.count);
      }
   }
}
