using System.Buffers.Binary;

namespace Jade.Core.Saves;

/// <summary>A save as the engine writes it: a head with a checksum, a table of sections and their bytes.</summary>
/// <param name="sequence">Counts the saves; of several copies the highest is the newest.</param>
/// <param name="sections">Each section's bytes by its name.</param>
internal sealed record SaveImage(uint sequence, IReadOnlyDictionary<string, byte[]> sections)
{
   /// <summary>The versions of sections written another way than usual, by their names.</summary>
   public IReadOnlyDictionary<string, byte> versions { get; init; } = new Dictionary<string, byte>();

   private const uint MAGIC = 0x56534343;
   private const int HEADER_BYTES = 32;
   private const int COUNT_AT = 6;
   private const int SEQUENCE_AT = 8;
   private const int SIZE_AT = 12;
   private const int CHECKSUM_AT = 16;
   private const int CHECKSUM_BYTES = 4;
   private const int ENTRY_BYTES = 12;
   private const int ENTRY_VERSION_AT = 1;
   private const int ENTRY_SIZE_AT = 4;
   private const int ENTRY_CHECKSUM_AT = 8;
   private const int COPY_ALIGNMENT = 4;
   private const byte FORMAT_VERSION = 3;
   private const int VERSION_AT = 4;
   private const uint HASH_BASIS = 0x811C9DC5;
   private const uint HASH_PRIME = 0x01000193;

   private static readonly IReadOnlyList<(string name, byte version)> kinds =
   [
      ("bag", 2), ("party", 1), ("boxes", 1), ("script", 1), ("nursery", 1), ("game", 1), ("clock", 2), ("plots", 1),
      ("stats", 1), ("dex", 1), ("bestiary", 1), ("contacts", 1),
   ];

   /// <summary>Reads the image at the start of some bytes; null when there is none, or it is damaged.</summary>
   public static SaveImage? read(ReadOnlySpan<byte> bytes)
   {
      if (bytes.Length < HEADER_BYTES || number(bytes) != MAGIC)
      {
         return null;
      }

      uint size = number(bytes[SIZE_AT..]);
      int count = bytes[COUNT_AT];
      ReadOnlySpan<byte> all = bytes[HEADER_BYTES..];

      if (all.Length < size || all.Length < count * ENTRY_BYTES)
      {
         return null;
      }

      ReadOnlySpan<byte> table = all[..(count * ENTRY_BYTES)];
      uint head = hash(bytes[(CHECKSUM_AT + CHECKSUM_BYTES)..HEADER_BYTES], hash(bytes[..CHECKSUM_AT]));

      if (hash(table, head) != number(bytes[CHECKSUM_AT..]))
      {
         return null;
      }

      ReadOnlySpan<byte> rest = all[table.Length..];
      Dictionary<string, byte[]> found = [];
      Dictionary<string, byte> versions = [];

      for (int i = 0; i < count; i++)
      {
         ReadOnlySpan<byte> entry = table[(i * ENTRY_BYTES)..];
         uint length = number(entry[ENTRY_SIZE_AT..]);

         if (entry[0] >= kinds.Count || length > rest.Length ||
             hash(rest[..(int)length]) != number(entry[ENTRY_CHECKSUM_AT..]))
         {
            return null;
         }

         found[kinds[entry[0]].name] = rest[..(int)length].ToArray();
         versions[kinds[entry[0]].name] = entry[ENTRY_VERSION_AT];
         rest = rest[(int)length..];
      }

      return new SaveImage(number(bytes[SEQUENCE_AT..]), found) { versions = versions };
   }

   /// <summary>The newest undamaged image in a save file, or null.</summary>
   public static SaveImage? newest(byte[] file)
   {
      SaveImage? best = null;

      for (int at = 0; at + HEADER_BYTES <= file.Length; at += COPY_ALIGNMENT)
      {
         if (read(file.AsSpan(at)) is SaveImage found && (best is null || found.sequence > best.sequence))
         {
            best = found;
         }
      }

      return best;
   }

   /// <summary>The image as the engine reads it; empty sections are left out.</summary>
   public byte[] bytes()
   {
      List<int> present = Enumerable.Range(0, kinds.Count)
                                    .Where(i => sections.GetValueOrDefault(kinds[i].name) is { Length: > 0 }).ToList();
      byte[] table = new byte[present.Count * ENTRY_BYTES];
      List<byte> body = [];

      for (int i = 0; i < present.Count; i++)
      {
         (string name, byte version) = kinds[present[i]];
         Span<byte> entry = table.AsSpan(i * ENTRY_BYTES);
         entry[0] = (byte)present[i];
         entry[ENTRY_VERSION_AT] = versions.GetValueOrDefault(name, version);
         put(entry[ENTRY_SIZE_AT..], (uint)sections[name].Length);
         put(entry[ENTRY_CHECKSUM_AT..], hash(sections[name]));
         body.AddRange(sections[name]);
      }

      byte[] head = new byte[HEADER_BYTES];
      put(head, MAGIC);
      head[VERSION_AT] = FORMAT_VERSION;
      head[COUNT_AT] = (byte)present.Count;
      put(head.AsSpan(SEQUENCE_AT), sequence);
      put(head.AsSpan(SIZE_AT), (uint)(table.Length + body.Count));
      put(head.AsSpan(CHECKSUM_AT), hash(table, hash(head.AsSpan(CHECKSUM_AT + CHECKSUM_BYTES),
                                                     hash(head.AsSpan(0, CHECKSUM_AT)))));
      return [.. head, .. table, .. body];
   }

   private static void put(Span<byte> to, uint value) => BinaryPrimitives.WriteUInt32LittleEndian(to, value);

   private static uint number(ReadOnlySpan<byte> bytes) => BinaryPrimitives.ReadUInt32LittleEndian(bytes);

   private static uint hash(ReadOnlySpan<byte> bytes, uint start = HASH_BASIS)
   {
      uint value = start;

      foreach (byte b in bytes)
      {
         value = unchecked((value ^ b) * HASH_PRIME);
      }

      return value;
   }
}
