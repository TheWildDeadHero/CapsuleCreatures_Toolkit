using Jade.Core.Json;

namespace Jade.Core.Compilers.Audio;

/// <summary>The keys an audio manifest has.</summary>
public sealed class AudioKeys
{
   private readonly Dictionary<string, HashSet<string>> kinds = AudioRules.SECTIONS.ToDictionary(
      s => s.kind, _ => new HashSet<string>());

   /// <summary>The compressed samples, or null when nobody looked.</summary>
   public IReadOnlySet<string>? compressed { get; init; }

   /// <summary>The keys of a kind.</summary>
   public HashSet<string> this[string kind] => kinds[kind];

   /// <summary>The keys of a manifest, without a word about wrong entries.</summary>
   public static AudioKeys of(JsonObject manifest)
   {
      AudioKeys keys = new();

      foreach ((string section, string kind) in AudioRules.SECTIONS)
      {
         keys[kind].UnionWith((manifest.array(section) ?? []).objects().Select(e => e.text("key")).OfType<string>());
      }

      return keys;
   }
}

/// <summary>Checks a voice: its kind, its numbers and what it names.</summary>
/// <param name="where">What messages call it.</param>
/// <param name="keys">The manifest's keys.</param>
/// <param name="problems">Gets what is wrong.</param>
public sealed class VoiceChecks(string where, AudioKeys keys, List<string> problems)
{
   private static readonly string[] sample_fields = ["attack", "decay", "sustain", "release", "pan_sweep"];
   private static readonly string[] envelope_fields = ["attack", "decay", "release"];

   /// <summary>Checks one.</summary>
   public void check(object? value)
   {
      JsonObject? voice = value as JsonObject;

      if (voice?.text("kind") is not string kind || !AudioRules.VOICE_KINDS.Contains(kind))
      {
         problems.Add($"{where}: a voice needs a 'kind' of {string.Join(", ", AudioRules.VOICE_KINDS)}");
         return;
      }

      if (kind is "split" or "drums")
      {
         check_reference(voice, "instruments");

         if (kind == "split")
         {
            check_reference(voice, "keymap");
         }

         return;
      }

      if (kind == "none")
      {
         return;
      }

      check_number(voice, "key", 0, SongFormat.MAX_KEY, AudioRules.DEFAULT_KEY);

      if (kind == "sample")
      {
         check_reference(voice, "sample");
         check_numbers(voice, sample_fields, byte.MaxValue);
         check_compressed(voice);
         return;
      }

      check_tone(voice, kind);
   }

   /// <summary>A number of an entry; what is wrong with it goes to the list.</summary>
   /// <param name="entry">The entry.</param>
   /// <param name="name">The field.</param>
   /// <param name="lowest">Smallest number taken.</param>
   /// <param name="highest">Largest number taken.</param>
   /// <param name="missing">The default, or null when it must be there.</param>
   /// <returns>It, or the smallest.</returns>
   public long check_number(JsonObject entry, string name, long lowest, long highest, long? missing = 0)
   {
      object? value = entry.get(name, missing);

      if (value is long number && number >= lowest && number <= highest)
      {
         return number;
      }

      problems.Add($"{where}: '{name}' must be an integer {lowest}-{highest}, got {JsonText.repr(value)}");
      return lowest;
   }

   private void check_tone(JsonObject voice, string kind)
   {
      check_numbers(voice, envelope_fields, AudioRules.TONE_ENVELOPE_MAX);
      check_number(voice, "sustain", 0, AudioRules.TONE_SUSTAIN_MAX);
      check_number(voice, "length", 0, AudioRules.MAX_TONE_LENGTH);
      check_number(voice, "pan_sweep", 0, byte.MaxValue);

      if (kind is "square_sweep" or "square")
      {
         check_number(voice, "duty", 0, AudioRules.MAX_DUTY);
      }

      if (kind == "square_sweep")
      {
         check_number(voice, "sweep", 0, byte.MaxValue);
      }

      if (kind == "wave")
      {
         check_reference(voice, "wave");
      }

      if (kind == "noise")
      {
         check_number(voice, "period", 0, AudioRules.MAX_NOISE_PERIOD);
      }
   }

   private void check_numbers(JsonObject voice, string[] names, long highest)
   {
      foreach (string name in names)
      {
         check_number(voice, name, 0, highest);
      }
   }

   // A field that names another entry is called as its kind of key.
   private void check_reference(JsonObject voice, string name)
   {
      if (voice.text(name) is not string key || !keys[name].Contains(key))
      {
         problems.Add($"{where}: '{name}' must name a {name}: key of the manifest, got {JsonText.repr(voice.get(name))}");
      }
   }

   private void check_compressed(JsonObject voice)
   {
      if (!voice.TryGetValue("compressed", out object? value))
      {
         return;
      }

      if (value is not bool says_so)
      {
         problems.Add($"{where}: 'compressed' must be true or false");
         return;
      }

      if (keys.compressed is null)
      {
         return;
      }

      bool is_compressed = voice.text("sample") is string sample && keys.compressed.Contains(sample);
      string shown = JsonText.repr(voice.get("sample"));

      if (is_compressed && !says_so)
      {
         problems.Add($"{where}: 'compressed' false over the DPCM sample {shown}: the reference driver would play its " +
                      "bytes as PCM, which the engine does not reproduce");
      }
      else if (says_so && !is_compressed && voice.get("reverse") is not true)
      {
         problems.Add($"{where}: 'compressed' true over the PCM sample {shown}: the reference driver would leave it " +
                      "silent (it mixes such a voice only reversed), which the engine does not reproduce");
      }
   }
}
