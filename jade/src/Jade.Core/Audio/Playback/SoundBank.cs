using Jade.Core.Compilers;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Audio.Playback;

/// <summary>What a voice plays; the numbers are the engine's.</summary>
internal enum VoiceKind
{
   None,
   Sample,
   SquareSweep,
   Square,
   Wave,
   Noise,
   Split,
   Drums,
}

/// <summary>A sample ready to play.</summary>
/// <param name="levels">Its levels, with the one that follows the last (playback looks one ahead).</param>
/// <param name="length">Its levels without that one.</param>
/// <param name="loop_start">Where its loop starts.</param>
/// <param name="is_looped">Whether it loops.</param>
/// <param name="is_compressed">Whether it is stored compressed.</param>
/// <param name="pitch">Its pitch, as the manifest has it.</param>
internal sealed record PlayedSample(sbyte[] levels, int length, int loop_start, bool is_looped, bool is_compressed,
                                    long pitch)
{
   private const int LENGTH_TOP_SHIFT = 24;

   /// <summary>
   /// A level. Backwards playback also reads the byte before the first one, which is the top byte of the length.
   /// </summary>
   public int at(int position) => position >= 0 ? levels[position] : unchecked((sbyte)(length >> LENGTH_TOP_SHIFT));
}

/// <summary>A voice ready to play.</summary>
internal sealed record PlayedVoice
{
   /// <summary>No voice.</summary>
   public static readonly PlayedVoice NONE = new();

   public VoiceKind kind { get; init; }
   public bool is_fixed_rate { get; init; }
   public bool is_reversed { get; init; }
   public bool has_even_pitch { get; init; }
   public int key { get; init; }
   public int length { get; init; }

   /// <summary>The sweep of the first square channel, or the panning of a drum.</summary>
   public int pan_sweep { get; init; }

   /// <summary>The duty of a square, or the period of the noise.</summary>
   public int shape { get; init; }

   public int attack { get; init; }
   public int decay { get; init; }
   public int sustain { get; init; }
   public int release { get; init; }
   public PlayedSample? sample { get; init; }
   public byte[] wave { get; init; } = [];

   /// <summary>The set that a split or drum voice picks from.</summary>
   public string set { get; init; } = "";

   /// <summary>The voice of that set for each key, of a split voice.</summary>
   public IReadOnlyList<int> keymap { get; init; } = [];

   public bool is_tone => kind is >= VoiceKind.SquareSweep and <= VoiceKind.Noise;
   public bool is_choice => kind is VoiceKind.Split or VoiceKind.Drums;
}

/// <summary>A song ready to play.</summary>
/// <param name="data">Its commands.</param>
/// <param name="tracks">Where its tracks start.</param>
/// <param name="priority">Its priority.</param>
/// <param name="reverb">The reverb it sets, or null.</param>
/// <param name="program">Gives the voice of a program.</param>
internal sealed record PlayedSong(byte[] data, IReadOnlyList<int> tracks, int priority, int? reverb,
                                  Func<int, PlayedVoice> program);

/// <summary>A manifest without problems, made ready to play.</summary>
internal sealed class SoundBank
{
   private const int DEFAULT_KEY = AudioRules.DEFAULT_KEY;
   private const int LEVELS_MAX = 1 << 27;
   private const string STEREO = "stereo";

   private readonly Dictionary<string, JsonObject> entries = [];
   private readonly Dictionary<string, PlayedSample> samples = [];
   private readonly Dictionary<string, byte[]> waves = [];
   private readonly Dictionary<(string set, int index), PlayedVoice> voices = [];
   private readonly Dictionary<string, byte[]> sample_bytes;

   /// <summary>Makes a manifest ready.</summary>
   /// <param name="checked_manifest">The manifest with its files.</param>
   /// <exception cref="DocumentError">The build would not take it.</exception>
   public SoundBank(AudioManifest checked_manifest)
   {
      if (checked_manifest.problems.Count > 0)
      {
         throw new DocumentError(string.Join('\n', checked_manifest.problems));
      }

      JsonObject manifest = checked_manifest.data;
      sample_bytes = checked_manifest.sample_bytes;

      foreach ((string section, _) in AudioRules.SECTIONS)
      {
         foreach (JsonObject entry in objects(manifest, section))
         {
            entries[entry.text("key")!] = entry;
         }
      }

      JsonObject mixer = manifest.child("mixer") ?? [];
      rate_index = AudioRules.rate_index(mixer.get("rate", (long)AudioRules.DEFAULT_RATE));
      channels = whole(mixer, "channels", AudioRules.DEFAULT_CHANNELS);
      master_volume = whole(mixer, "master_volume", AudioRules.DEFAULT_MASTER_VOLUME);
      is_stereo = (mixer.text("output") ?? STEREO) == STEREO;
      players = objects(manifest, "players")
               .Select(player => (whole(player, "tracks", 1), player.get("start_check") is true)).ToList();
      List<string?> names = objects(manifest, "players").Select(player => player.text("name")).ToList();
      Dictionary<string, PlayedSong> songs = checked_manifest.songs.ToDictionary(pair => pair.Key,
                                                                      pair => song(pair.Key, pair.Value));
      PlayedSong empty = new([], [], 0, null, _ => PlayedVoice.NONE);
      sounds = objects(manifest, "song_table").Select(row => (
         row.text("song") is { Length: > 0 } key ? songs[key] : empty, names.IndexOf(row.text("player")))).ToList();
      clips = objects(manifest, "clips").Select(clip).ToList();
   }

   /// <summary>Which of the rates the mixer runs at.</summary>
   public int rate_index { get; }

   /// <summary>The channels for samples.</summary>
   public int channels { get; }

   /// <summary>The master volume.</summary>
   public int master_volume { get; }

   /// <summary>Whether the output is stereo.</summary>
   public bool is_stereo { get; }

   /// <summary>The players: their tracks, and whether they refuse lower priorities.</summary>
   public IReadOnlyList<(int tracks, bool has_start_check)> players { get; }

   /// <summary>The song table: each sound's song and player.</summary>
   public IReadOnlyList<(PlayedSong song, int player)> sounds { get; }

   /// <summary>The clips' voices.</summary>
   public IReadOnlyList<PlayedVoice> clips { get; }

   /// <summary>A voice of a set; places after its last voice are silent.</summary>
   public PlayedVoice voice_at(string set, int index)
   {
      if (!voices.TryGetValue((set, index), out PlayedVoice? voice))
      {
         JsonObject entry = entries[set];
         JsonArray list = entry.array("voices") ?? entries[entry.text("bank")!].array("voices")!;
         int place = whole(entry, "offset", 0) + index;
         voice = place < list.Count ? voice_of((JsonObject)list[place]!) : PlayedVoice.NONE;
         voices[(set, index)] = voice;
      }

      return voice;
   }

   private static IEnumerable<JsonObject> objects(JsonObject manifest, string section)
   {
      return manifest.array(section)?.OfType<JsonObject>() ?? [];
   }

   private static int whole(JsonObject entry, string field, int missing)
   {
      return (int)(AudioRules.whole(entry.get(field)) ?? missing);
   }

   private PlayedSong song(string key, AssembledSong bytes)
   {
      JsonObject entry = entries[key];
      string set = entry.text("instruments")!;
      return new PlayedSong(bytes.data, bytes.tracks, whole(entry, "priority", 0),
                            (int?)AudioRules.whole(entry.get("reverb")), program => voice_at(set, program));
   }

   private PlayedVoice clip(JsonObject entry)
   {
      return entry.text("reverse_of") is string other
         ? voice_of(entries[other].child("voice")!) with { is_reversed = true }
         : voice_of(entry.child("voice")!);
   }

   private PlayedVoice voice_of(JsonObject entry)
   {
      VoiceKind kind = (VoiceKind)AudioRules.VOICE_KINDS.Index().First(k => k.Item == entry.text("kind")).Index;

      if (kind == VoiceKind.None)
      {
         return PlayedVoice.NONE;
      }

      PlayedVoice voice = new()
      {
         kind = kind, key = whole(entry, "key", DEFAULT_KEY), length = whole(entry, "length", 0),
         pan_sweep = whole(entry, "pan_sweep", 0), attack = whole(entry, "attack", 0),
         decay = whole(entry, "decay", 0), sustain = whole(entry, "sustain", 0),
         release = whole(entry, "release", 0), has_even_pitch = PythonValues.is_true(entry.get("even_pitch")),
      };

      return kind switch
      {
         VoiceKind.Sample => voice with
         {
            sample = sample(entry.text("sample")!), length = 0, has_even_pitch = false,
            is_fixed_rate = PythonValues.is_true(entry.get("fixed_rate")),
            is_reversed = PythonValues.is_true(entry.get("reverse")),
         },
         VoiceKind.SquareSweep => voice with
         {
            shape = whole(entry, "duty", 0), pan_sweep = whole(entry, "sweep", voice.pan_sweep),
         },
         VoiceKind.Square => voice with { shape = whole(entry, "duty", 0) },
         VoiceKind.Wave => voice with { wave = wave(entry.text("wave")!) },
         VoiceKind.Noise => voice with { shape = whole(entry, "period", 0) },
         _ => new PlayedVoice
         {
            kind = kind, key = whole(entry, "key", 0), pan_sweep = voice.pan_sweep, set = entry.text("instruments")!,
            keymap = kind == VoiceKind.Split
               ? entries[entry.text("keymap")!].array("entries")!.Select(value => (int)AudioRules.whole(value)!)
                                                                 .ToList()
               : [],
         },
      };
   }

   private byte[] wave(string key)
   {
      // Voices with the same wave share it: the core loads a wave only when another one was there.
      if (!waves.TryGetValue(key, out byte[]? wave))
      {
         wave = Convert.FromHexString(entries[key].text("data")!.AsSpan(0, AudioRules.WAVE_DIGITS));
         waves[key] = wave;
      }

      return wave;
   }

   private PlayedSample sample(string key)
   {
      if (!samples.TryGetValue(key, out PlayedSample? sample))
      {
         JsonObject entry = entries[key];
         bool is_compressed = entry.text("format") == ConvertedSample.COMPRESSED;
         long stored = (long)(AudioRules.whole(entry.get("length")) ?? 0);

         if (stored > LEVELS_MAX)
         {
            throw new DocumentError($"{key}: {stored} levels are too many to play here");
         }

         int length = (int)stored;
         int needed = is_compressed ? (int)Dpcm.bytes_read(length) : length + 1;
         byte[] data = sample_bytes[key];

         // Playback reads up to one level too many; the build fills those with zeros.
         if (data.Length < needed)
         {
            Array.Resize(ref data, needed);
         }

         sbyte[] levels = is_compressed ? Dpcm.decode(data, length + 1).Select(level => (sbyte)level).ToArray()
                                        : data.Take(length + 1).Select(level => unchecked((sbyte)level)).ToArray();
         sample = new PlayedSample(levels, length,
                                   Math.Min(whole(entry, "loop_start", 0), length),
                                   PythonValues.is_true(entry.get("loop")), is_compressed,
                                   (long)(AudioRules.whole(entry.get("pitch")) ?? 0));
         samples[key] = sample;
      }

      return sample;
   }
}
