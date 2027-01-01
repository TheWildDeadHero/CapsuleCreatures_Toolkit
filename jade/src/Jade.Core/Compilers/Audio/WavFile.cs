using System.Buffers.Binary;
using System.Text;

namespace Jade.Core.Compilers.Audio;

/// <summary>A sound file with one channel: its samples from -1 to 1 and what it says about playing them.</summary>
public sealed class WavFile
{
   /// <summary>The key a sample plays at its own speed with.</summary>
   public const int BASE_KEY = 60;

   private const int CHUNK_HEAD = 8;
   private const int NAME_BYTES = 4;
   private const int KEY_MAX = 127;
   private const double FRACTION_SCALE = 4294967296.0 * 100.0;
   private const int FORMAT_CHANNELS = 2;
   private const int FORMAT_RATE = 4;
   private const int FORMAT_ALIGN = 12;
   private const int FORMAT_BITS = 14;
   private const int SAMPLER_KEY = 12;
   private const int SAMPLER_FRACTION = 16;
   private const int SAMPLER_LOOPS = 28;
   private const int SAMPLER_LOOP_TYPE = 40;
   private const int SAMPLER_LOOP_START = 44;
   private const int SAMPLER_LOOP_END = 48;
   private const int BYTE_BITS = 8;
   private const double BYTE_ZERO = 128;

   private static readonly Dictionary<(int tag, int align, int bits), Func<ReadOnlySpan<byte>, double>> kinds = new()
   {
      [(1, 1, 8)] = raw => (raw[0] - BYTE_ZERO) / BYTE_ZERO,
      [(1, 2, 16)] = raw => BinaryPrimitives.ReadInt16LittleEndian(raw) / (double)(1L << 15),
      [(1, 3, 24)] = raw => ((raw[0] << 8 | raw[1] << 16 | raw[2] << 24) >> BYTE_BITS) / (double)(1L << 23),
      [(1, 4, 32)] = raw => BinaryPrimitives.ReadInt32LittleEndian(raw) / (double)(1L << 31),
      [(3, 4, 32)] = raw => BinaryPrimitives.ReadSingleLittleEndian(raw),
      [(3, 8, 64)] = raw => BinaryPrimitives.ReadDoubleLittleEndian(raw),
   };

   /// <summary>Samples per second.</summary>
   public required uint rate { get; init; }

   /// <summary>The samples.</summary>
   public required IReadOnlyList<double> values { get; init; }

   /// <summary>Where the loop starts.</summary>
   public uint loop_start { get; private set; }

   /// <summary>Where the sample (and its loop) ends.</summary>
   public int loop_end { get; private set; }

   /// <summary>Whether it loops.</summary>
   public bool loop { get; private set; }

   /// <summary>The key it was recorded at.</summary>
   public int key { get; private set; } = BASE_KEY;

   /// <summary>Hundredths of a key it is tuned by.</summary>
   public double tune { get; private set; }

   /// <summary>The exact pitch another tool stored, or 0.</summary>
   public uint stored_pitch { get; private set; }

   /// <summary>The exact length another tool stored, or 0.</summary>
   public uint stored_length { get; private set; }

   /// <summary>Reads a file.</summary>
   /// <param name="data">Its bytes.</param>
   /// <exception cref="ManifestError">It is none, or one of a kind that is not read.</exception>
   public static WavFile read(byte[] data)
   {
      Dictionary<string, byte[]> chunks = chunks_of(data);
      (uint rate, Func<ReadOnlySpan<byte>, double> sample, int width) = format_of(chunks);
      byte[] raw = chunks.GetValueOrDefault("data") ?? throw new ManifestError("no data chunk");
      double[] values = new double[raw.Length / width];

      for (int i = 0; i < values.Length; i++)
      {
         values[i] = sample(raw.AsSpan(i * width, width));
      }

      WavFile file = new()
      {
         rate = rate, values = values, loop_end = values.Length, stored_pitch = stored(chunks, "agbp"),
         stored_length = stored(chunks, "agbl"),
      };

      if (chunks.TryGetValue("smpl", out byte[]? sampler))
      {
         file.read_sampler(sampler);
      }

      return file;
   }

   private static Dictionary<string, byte[]> chunks_of(byte[] data)
   {
      if (data.Length < CHUNK_HEAD + NAME_BYTES || name_at(data, 0) != "RIFF")
      {
         throw new ManifestError("not a RIFF file");
      }

      if ((long)word(data, NAME_BYTES) + CHUNK_HEAD != data.Length)
      {
         throw new ManifestError("the RIFF length does not match the file");
      }

      if (name_at(data, CHUNK_HEAD) != "WAVE")
      {
         throw new ManifestError("not a WAVE file");
      }

      Dictionary<string, byte[]> chunks = [];
      long position = CHUNK_HEAD + NAME_BYTES;

      while (position + CHUNK_HEAD <= data.Length)
      {
         string name = name_at(data, (int)position);
         uint size = word(data, (int)position + NAME_BYTES);
         long start = position + CHUNK_HEAD;

         if (start + size > data.Length)
         {
            throw new ManifestError($"a chunk runs past the end of the file (offset {position})");
         }

         byte[] body = data[(int)start..(int)(start + size)];

         if (name == "fmt ")
         {
            // A wrong one is refused where it stands, before what follows it.
            check_format(body);
         }

         if (!name.StartsWith("agb") || size >= sizeof(uint))
         {
            chunks[name] = body;
         }

         position = start + size + (size & 1);
      }

      return chunks;
   }

   private static (int tag, int align, int bits) check_format(byte[] format)
   {
      if (half(format, FORMAT_CHANNELS) != 1)
      {
         throw new ManifestError("not mono");
      }

      (int, int, int) kind = (half(format, 0), half(format, FORMAT_ALIGN), half(format, FORMAT_BITS));
      return kinds.ContainsKey(kind)
         ? kind : throw new ManifestError($"unsupported sample format (tag, align, bits) {kind}");
   }

   private static (uint rate, Func<ReadOnlySpan<byte>, double> sample, int width) format_of(
      Dictionary<string, byte[]> chunks)
   {
      byte[] format = chunks.GetValueOrDefault("fmt ") ?? throw new ManifestError("no fmt chunk");
      (int tag, int align, int bits) kind = check_format(format);
      return (word(format, FORMAT_RATE), kinds[kind], kind.align);
   }

   private static uint stored(Dictionary<string, byte[]> chunks, string name)
   {
      return chunks.TryGetValue(name, out byte[]? body) ? word(body, 0) : 0;
   }

   private void read_sampler(byte[] sampler)
   {
      key = (int)Math.Min(word(sampler, SAMPLER_KEY), KEY_MAX);
      tune = word(sampler, SAMPLER_FRACTION) / FRACTION_SCALE;
      uint loops = word(sampler, SAMPLER_LOOPS);

      if (loops > 1)
      {
         throw new ManifestError("more than one loop in the smpl chunk");
      }

      if (loops == 0)
      {
         return;
      }

      if (word(sampler, SAMPLER_LOOP_TYPE) != 0)
      {
         throw new ManifestError("an unsupported loop type");
      }

      loop_start = word(sampler, SAMPLER_LOOP_START);
      loop_end = (int)Math.Min(unchecked(word(sampler, SAMPLER_LOOP_END) + 1), (uint)values.Count);
      loop = true;
   }

   private static string name_at(byte[] data, int at) => Encoding.Latin1.GetString(data, at, NAME_BYTES);

   private static int half(byte[] data, int at)
   {
      return at + sizeof(ushort) <= data.Length
         ? BinaryPrimitives.ReadUInt16LittleEndian(data.AsSpan(at)) : throw new ManifestError("a chunk is too short");
   }

   private static uint word(byte[] data, int at)
   {
      return at + sizeof(uint) <= data.Length
         ? BinaryPrimitives.ReadUInt32LittleEndian(data.AsSpan(at)) : throw new ManifestError("a chunk is too short");
   }
}
