using System.Buffers.Binary;
using System.Numerics;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Audio;

/// <summary>How a sound file becomes a sample.</summary>
public sealed record SampleOptions
{
   /// <summary>Whether it is compressed.</summary>
   public bool is_compressed { get; init; }

   /// <summary>How many levels compressing looks at to choose a step.</summary>
   public int lookahead { get; init; } = Dpcm.LOOKAHEAD_DEFAULT;

   /// <summary>Whether the last compressed block is filled with silence.</summary>
   public bool pad { get; init; } = true;

   /// <summary>Where its loop starts, or null for the file's.</summary>
   public BigInteger? loop_start { get; init; }

   /// <summary>Its length, or null for the file's.</summary>
   public BigInteger? length { get; init; }

   /// <summary>Hundredths of a key it is tuned by, or null for the file's.</summary>
   public double? tune { get; init; }

   /// <summary>The key it was recorded at, or null for the file's.</summary>
   public BigInteger? key { get; init; }

   /// <summary>The options of a manifest's entry.</summary>
   public static SampleOptions of(JsonObject entry)
   {
      BigInteger lookahead = number(entry, "lookahead") ?? 0;

      return new SampleOptions
      {
         is_compressed = entry.text("format") == ConvertedSample.COMPRESSED,
         lookahead = lookahead.IsZero ? Dpcm.LOOKAHEAD_DEFAULT
            : (int)BigInteger.Max(Dpcm.LOOKAHEAD_MIN, BigInteger.Min(lookahead, Dpcm.LOOKAHEAD_MAX)),
         pad = PythonValues.is_true(entry.get("pad", true)), loop_start = number(entry, "loop_start"),
         length = number(entry, "length"), key = number(entry, "key"),
         tune = entry.get("tune_cents") is long or double or bool ? PythonValues.real(entry.get("tune_cents")) : null,
      };
   }

   private static BigInteger? number(JsonObject entry, string name)
   {
      return entry.get(name) is long or double or BigInteger ? PythonValues.whole(entry.get(name)) : null;
   }
}

/// <summary>A sample as the manifest and the ROM hold it.</summary>
/// <param name="format">Its format's name.</param>
/// <param name="pitch">Samples per second at the base key, times 1024.</param>
/// <param name="loop">Whether it loops.</param>
/// <param name="loop_start">Where the loop starts.</param>
/// <param name="length">Its length in samples.</param>
/// <param name="data">Its bytes.</param>
/// <param name="samples">How many samples the bytes hold.</param>
public sealed record ConvertedSample(string format, uint pitch, bool loop, BigInteger loop_start, long length,
                                     byte[] data, int samples)
{
   /// <summary>The format of whole bytes.</summary>
   public const string PLAIN = "pcm8";

   /// <summary>The compressed format.</summary>
   public const string COMPRESSED = "dpcm4";

   private const uint LOOP_FLAG = 1u << 30;
   private const int FIELDS = 4;

   /// <summary>The ROM's header of it.</summary>
   public byte[] header()
   {
      byte[] made = new byte[FIELDS * sizeof(uint)];
      uint flags = (format == COMPRESSED ? 1u : 0u) | (loop ? LOOP_FLAG : 0u);
      uint[] fields = [flags, pitch, (uint)(loop_start & uint.MaxValue), (uint)length];

      for (int i = 0; i < FIELDS; i++)
      {
         BinaryPrimitives.WriteUInt32LittleEndian(made.AsSpan(i * sizeof(uint)), fields[i]);
      }

      return made;
   }

   /// <summary>The manifest's entry of it.</summary>
   /// <param name="key">Its key.</param>
   /// <param name="path">The file with its bytes.</param>
   public JsonObject entry(string key, string path)
   {
      return new JsonObject
      {
         ["key"] = key, ["format"] = format, ["pitch"] = (long)pitch, ["loop"] = loop,
         ["loop_start"] = (long)loop_start, ["length"] = length, ["data"] = path,
      };
   }
}

/// <summary>Makes samples from sound files.</summary>
public static class SampleConverter
{
   private const double SEMITONES = 12;
   private const double CENTS_PER_OCTAVE = 1200;
   private const double PITCH_SCALE = 1024;
   private const int PLAIN_ALIGN = 4;

   /// <summary>Makes the sample of a manifest's entry that names a "wav".</summary>
   /// <exception cref="ManifestError">The file or an option is wrong.</exception>
   public static ConvertedSample convert_entry(JsonObject entry, string folder)
   {
      if (!entry.ContainsKey("wav"))
      {
         throw new ManifestError("an author-form sample needs 'wav'");
      }

      string path = Path.Combine(folder, PythonValues.text_of(entry.get("wav")));
      byte[] data;

      try
      {
         data = File.ReadAllBytes(path);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         throw new ManifestError(FileProblems.reason(e, path));
      }

      return convert(WavFile.read(data), SampleOptions.of(entry));
   }

   /// <summary>Makes a sample.</summary>
   public static ConvertedSample convert(WavFile file, SampleOptions options)
   {
      BigInteger start = file.loop_start;
      bool loop = file.loop;

      if (options.loop_start is BigInteger given)
      {
         start = BigInteger.Min(given, file.loop_end);
         loop = true;
      }

      int end = (int)BigInteger.Max(BigInteger.Min(options.length ?? file.loop_end, file.loop_end), int.MinValue);
      BigInteger key = options.key is BigInteger wanted
         ? BigInteger.Max(0, BigInteger.Min(SongFormat.MAX_KEY, wanted)) : file.key;
      uint pitch = file.stored_pitch != 0
         ? file.stored_pitch : pitch_of(file.rate, (int)key, options.tune ?? file.tune);
      int[] levels = new int[Math.Max(end, 0)];

      for (int i = 0; i < levels.Length; i++)
      {
         levels[i] = Dpcm.quantize(file.values[i]);
      }

      byte[] data = options.is_compressed
         ? Dpcm.encode(levels, options.lookahead, options.pad)
         : [.. levels.Select(v => (byte)v), .. new byte[-levels.Length & (PLAIN_ALIGN - 1)]];
      return new ConvertedSample(options.is_compressed ? ConvertedSample.COMPRESSED : ConvertedSample.PLAIN, pitch,
                                 loop, start, file.stored_length != 0 ? file.stored_length : end, data, end);
   }

   /// <summary>The pitch of a sample.</summary>
   /// <param name="rate">Samples per second.</param>
   /// <param name="key">The key it was recorded at.</param>
   /// <param name="cents">Hundredths of a key it is tuned by.</param>
   public static uint pitch_of(long rate, int key = WavFile.BASE_KEY, double cents = 0)
   {
      double frequency = key == WavFile.BASE_KEY && cents == 0
         ? rate : rate * Math.Pow(2, (WavFile.BASE_KEY - (double)key) / SEMITONES + cents / CENTS_PER_OCTAVE);
      return (uint)(PythonValues.whole(frequency * PITCH_SCALE) & uint.MaxValue);
   }
}
