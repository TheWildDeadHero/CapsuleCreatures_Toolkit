using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Audio;

/// <summary>A field of a kind of voice.</summary>
/// <param name="name">Its name.</param>
/// <param name="highest">Its largest number, 0 for one that is no number.</param>
/// <param name="names">The kind of key it names, or null.</param>
public sealed record VoiceField(string name, int highest, string? names = null)
{
   /// <summary>Whether it is on or off.</summary>
   public bool is_switch => highest == 0 && names is null;
}

/// <summary>The kinds of voices: their fields, how a new one starts and what a list says about one.</summary>
public static class VoiceFields
{
   private const string KEY = "key";
   private static readonly VoiceField even_pitch = new("even_pitch", 0);
   private static readonly VoiceField pan_sweep = new("pan_sweep", byte.MaxValue);
   private static readonly VoiceField length = new("length", AudioRules.MAX_TONE_LENGTH);
   private static readonly VoiceField key = new(KEY, SongFormat.MAX_KEY);
   private static readonly VoiceField duty = new("duty", AudioRules.MAX_DUTY);
   private static readonly VoiceField instruments = new("instruments", 0, "instruments");
   private static readonly VoiceField[] tone_envelope = envelope(AudioRules.TONE_ENVELOPE_MAX,
                                                                 AudioRules.TONE_SUSTAIN_MAX);

   private static readonly Dictionary<string, VoiceField[]> fields = new()
   {
      ["none"] = [],
      ["sample"] =
      [
         new("sample", 0, "sample"), key, new("fixed_rate", 0), new("reverse", 0),
         .. envelope(byte.MaxValue, byte.MaxValue), pan_sweep,
      ],
      ["square_sweep"] = [duty, new("sweep", byte.MaxValue), length, key, even_pitch, .. tone_envelope],
      ["square"] = [duty, length, key, even_pitch, .. tone_envelope, pan_sweep],
      ["wave"] = [new("wave", 0, "wave"), length, key, even_pitch, .. tone_envelope, pan_sweep],
      ["noise"] = [new("period", AudioRules.MAX_NOISE_PERIOD), length, key, even_pitch, .. tone_envelope, pan_sweep],
      ["split"] = [instruments, new("keymap", 0, "keymap")],
      ["drums"] = [instruments],
   };

   private static readonly Dictionary<string, string> new_voices = new()
   {
      ["none"] = """{"kind": "none"}""",
      ["sample"] = """
         {"kind": "sample", "sample": null, "key": 60, "attack": 255, "decay": 0, "sustain": 255, "release": 0}
         """,
      ["square_sweep"] = """
         {"kind": "square_sweep", "duty": 2, "sweep": 0, "length": 0, "key": 60, "attack": 0, "decay": 0, "sustain": 15,
          "release": 0}
         """,
      ["square"] = """
         {"kind": "square", "duty": 2, "length": 0, "key": 60, "attack": 0, "decay": 0, "sustain": 15, "release": 0}
         """,
      ["wave"] = """
         {"kind": "wave", "wave": null, "length": 0, "key": 60, "attack": 0, "decay": 0, "sustain": 15, "release": 0}
         """,
      ["noise"] = """
         {"kind": "noise", "period": 0, "length": 0, "key": 60, "attack": 0, "decay": 0, "sustain": 15, "release": 0}
         """,
      ["split"] = """{"kind": "split", "instruments": null, "keymap": null}""",
      ["drums"] = """{"kind": "drums", "instruments": null}""",
   };

   /// <summary>The fields of a kind.</summary>
   public static IReadOnlyList<VoiceField> of(string kind) => fields.GetValueOrDefault(kind, []);

   /// <summary>A new voice of a kind; what fits is taken from another voice.</summary>
   /// <param name="document">The manifest.</param>
   /// <param name="kind">The kind.</param>
   /// <param name="like">The voice it replaces, or null.</param>
   public static JsonObject create(Document document, string kind, JsonObject? like = null)
   {
      if (!new_voices.TryGetValue(kind, out string? text))
      {
         throw new DocumentError($"voice kind must be one of {string.Join(", ", AudioRules.VOICE_KINDS)}");
      }

      JsonObject voice = (JsonObject)JsonText.parse(text)!;

      foreach (VoiceField field in fields[kind].Where(f => f.names is not null))
      {
         List<string> known = AudioEntries.keys(document, field.names!);
         voice[field.name] = like?.text(field.name) is string kept && known.Contains(kept)
            ? kept : known.Order(Text.PythonText.order).FirstOrDefault();
      }

      foreach (VoiceField field in fields[kind].Where(f => f.highest > 0))
      {
         if (like?.get(field.name) is long number && number >= 0 && number <= field.highest)
         {
            voice[field.name] = number;
         }
      }

      return voice;
   }

   /// <summary>A voice in a line.</summary>
   public static string summary(JsonObject? voice)
   {
      if (voice is null)
      {
         return "(past the bank: none)";
      }

      string kind = shown(voice, "kind", "?");
      string base_key = $"key {shown(voice, KEY, "60")}";
      string envelope = "ADSR " + string.Join("/", ((string[])["attack", "decay", "sustain", "release"])
                                                      .Select(n => shown(voice, n, "0")));
      string flags = string.Concat(((string[])["fixed_rate", "reverse"])
                                      .Where(f => Compilers.PythonValues.is_true(voice.get(f))).Select(f => $" {f}"));
      return kind switch
      {
         "sample" => $"sample {shown(voice, "sample")} {base_key} {envelope}{flags}",
         "square_sweep" => $"{kind} duty {shown(voice, "duty", "0")} sweep {shown(voice, "sweep", "0")} {base_key} " +
                           envelope,
         "square" => $"{kind} duty {shown(voice, "duty", "0")} {base_key} {envelope}",
         "wave" => $"wave {shown(voice, "wave")} {base_key} {envelope}",
         "noise" => $"noise period {shown(voice, "period", "0")} {base_key} {envelope}",
         "split" => $"split {shown(voice, "instruments")} by {shown(voice, "keymap")}",
         "drums" => $"drums {shown(voice, "instruments")}",
         _ => kind,
      };
   }

   private static string shown(JsonObject voice, string name, string missing = "None")
   {
      return voice.ContainsKey(name) ? Compilers.PythonValues.text_of(voice.get(name)) : missing;
   }

   private static VoiceField[] envelope(int highest, int highest_sustain)
   {
      return [new("attack", highest), new("decay", highest), new("sustain", highest_sustain), new("release", highest)];
   }
}
