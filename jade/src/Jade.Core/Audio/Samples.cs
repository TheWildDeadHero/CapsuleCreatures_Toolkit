using Jade.Core.Compilers;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Audio;

/// <summary>How a WAV file is imported.</summary>
public sealed record WavOptions
{
   /// <summary>The sample's format.</summary>
   public string format { get; init; } = ConvertedSample.PLAIN;

   /// <summary>How many levels compressing looks at to choose a step.</summary>
   public int lookahead { get; init; } = 1;

   /// <summary>Whether the last compressed block is filled with silence.</summary>
   public bool pad { get; init; } = true;

   /// <summary>Where the loop starts, or null for the file's.</summary>
   public int? loop_start { get; init; }

   /// <summary>The length, or null for the file's.</summary>
   public int? length { get; init; }

   /// <summary>The key it was recorded at, or null for the file's.</summary>
   public int? key { get; init; }

   /// <summary>Hundredths of a key it is tuned by, or null for the file's.</summary>
   public double? tune_cents { get; init; }

   /// <summary>The manifest's entry of a file with these options.</summary>
   public JsonObject entry(string file)
   {
      JsonObject made = new()
      {
         ["wav"] = file, ["format"] = format, ["lookahead"] = (long)lookahead, ["pad"] = pad,
      };

      foreach ((string name, object? value) in new (string, object?)[]
               {
                  ("loop_start", (long?)loop_start), ("length", (long?)length), ("key", (long?)key),
                  ("tune_cents", tune_cents),
               })
      {
         if (value is not null)
         {
            made[name] = value;
         }
      }

      return made;
   }
}

/// <summary>Samples and waves: importing WAV files, reading levels, changing fields.</summary>
public static class Samples
{
   private const string KIND = "sample";
   private const string WAVE = "wave";
   private const string FOLDER = "samples";
   private const string SUFFIX = ".bin";
   private const string DIGITS = "0123456789ABCDEF";
   private static readonly string[] fields = ["pitch", "loop", "loop_start", "length", "format"];

   /// <summary>Makes a sample of a WAV file.</summary>
   /// <exception cref="DocumentError">The file or an option is wrong.</exception>
   public static ConvertedSample convert_wav(string path, WavOptions options)
   {
      if (!AudioRules.SAMPLE_FORMATS.Contains(options.format))
      {
         throw new DocumentError($"format must be one of {string.Join(", ", AudioRules.SAMPLE_FORMATS)}");
      }

      string full = Path.GetFullPath(path);
      string name = Path.GetFileName(full);

      try
      {
         return SampleConverter.convert_entry(options.entry(name), Path.GetDirectoryName(full)!);
      }
      catch (ManifestError e)
      {
         throw new DocumentError($"{name}: {e.Message}");
      }
   }

   /// <summary>Imports a WAV file as a sample.</summary>
   /// <param name="document">The manifest.</param>
   /// <param name="path">The file.</param>
   /// <param name="name">The sample's name.</param>
   /// <param name="options">How.</param>
   /// <param name="replace">Whether it may take the place of a sample with that name.</param>
   /// <returns>The sample's entry.</returns>
   public static JsonObject import_wav(Document document, string path, string name, WavOptions options,
                                       bool replace = false)
   {
      string key = AudioEntries.full_key(name, KIND);
      JsonObject? old = replace && AudioEntries.keys(document, KIND).Contains(key)
         ? AudioEntries.entry(document, key) : null;

      if (old is null)
      {
         _ = AudioEntries.new_key(document, key, KIND);
      }

      ConvertedSample sample = convert_wav(path, options);
      string relative = old?.text("data") ??
                        AudioEntries.unique_file(document, FOLDER, file_stem(key), SUFFIX);
      JsonObject entry = sample.entry(key, relative);
      AudioEntries.edit_with_file(document, $"Import {Path.GetFileName(path)} as {key}", relative, sample.data,
                                  data => put(data.array_or_new("samples"), key, old is not null, entry));
      return entry;
   }

   /// <summary>The bytes of a sample.</summary>
   public static byte[] bytes(Document document, string key)
   {
      return AudioEntries.file_bytes(document, AudioEntries.entry(document, key).text("data") ??
                                               throw new DocumentError($"{key}: no 'data' file"));
   }

   /// <summary>The levels of a sample, -128 to 127.</summary>
   /// <param name="document">The manifest.</param>
   /// <param name="key">The sample.</param>
   /// <param name="limit">Most levels, or null for all.</param>
   public static List<int> levels(Document document, string key, int? limit = null)
   {
      JsonObject entry = AudioEntries.entry(document, key);
      byte[] data = bytes(document, key);
      int count = (int)Math.Min(entry.integer("length", 0), limit ?? int.MaxValue);

      if (entry.text("format") == ConvertedSample.COMPRESSED)
      {
         try
         {
            return Dpcm.decode(data, count);
         }
         catch (ManifestError e)
         {
            throw new DocumentError($"{key}: {e.Message}");
         }
      }

      return data.Length >= count
         ? [.. data.Take(count).Select(b => (int)(sbyte)b)]
         : throw new DocumentError($"{key}: {data.Length} bytes for {count} samples");
   }

   /// <summary>The levels of a sample that is not in a manifest yet.</summary>
   /// <exception cref="ManifestError">Its bytes are damaged.</exception>
   public static List<int> levels(ConvertedSample sample)
   {
      int count = (int)sample.length;
      return sample.format == ConvertedSample.COMPRESSED ? Dpcm.decode(sample.data, count)
         : [.. sample.data.Take(count).Select(b => (int)(sbyte)b)];
   }

   /// <summary>Sets a field of a sample.</summary>
   public static void set_field(Document document, string key, string name, object? value)
   {
      if (!fields.Contains(name))
      {
         throw new DocumentError($"{name}: a sample's fields are {string.Join(", ", fields)}");
      }

      _ = AudioEntries.entry(document, key);
      AudioEntries.edit(document, $"{name} of {key}", _ => AudioEntries.entry(document, key)[name] = value);
   }

   /// <summary>The levels of a wave, 0 to 15.</summary>
   public static List<int> wave_levels(string text) => [.. text.Select(c => DIGITS.IndexOf(char.ToUpperInvariant(c)))];

   /// <summary>Adds a wave of 32 levels from 0 to 15.</summary>
   /// <returns>Its key.</returns>
   public static string add_wave(Document document, string name, IReadOnlyList<int> levels)
   {
      string key = AudioEntries.new_key(document, name, WAVE);

      if (levels.Count != AudioRules.WAVE_DIGITS || levels.Any(v => v < 0 || v >= DIGITS.Length))
      {
         throw new DocumentError($"a wave has {AudioRules.WAVE_DIGITS} levels 0-{DIGITS.Length - 1}");
      }

      string text = string.Concat(levels.Select(v => DIGITS[v]));
      AudioEntries.edit(document, $"Add {key}", data => data.array_or_new("waves").Add(
         new JsonObject { ["key"] = key, ["data"] = text }));
      return key;
   }

   /// <summary>The name of a file for an entry.</summary>
   internal static string file_stem(string key) => key[(key.IndexOf(':') + 1)..].Replace('/', '_');

   /// <summary>Adds an entry, or puts it in the place of the one with its key.</summary>
   internal static void put(JsonArray entries, string key, bool replaces, JsonObject entry)
   {
      if (replaces)
      {
         entries[entries.FindIndex(e => (e as JsonObject)?.text("key") == key)] = entry;
      }
      else
      {
         entries.Add(entry);
      }
   }
}
