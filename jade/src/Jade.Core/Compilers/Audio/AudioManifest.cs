using System.Text;
using Jade.Core.Compilers.Audio.Midi;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Audio;

/// <summary>A checked audio manifest with the bytes of its files.</summary>
public sealed class AudioManifest
{
   private readonly string folder;
   private readonly IReadOnlyDictionary<string, byte[]> unsaved;
   private readonly List<string> found = [];
   private readonly Dictionary<string, OrderedDictionary<string, JsonObject>> entries = [];
   private readonly HashSet<string> compressed = [];
   private readonly AudioKeys keys;

   private AudioManifest(JsonObject data, string folder, IReadOnlyDictionary<string, byte[]> unsaved)
   {
      this.data = data;
      this.folder = folder;
      this.unsaved = unsaved;
      keys = new AudioKeys { compressed = compressed };
   }

   /// <summary>The manifest.</summary>
   public JsonObject data { get; }

   /// <summary>What is wrong with it.</summary>
   public IReadOnlyList<string> problems => found;

   /// <summary>What was put right.</summary>
   public List<string> notes { get; } = [];

   /// <summary>The bytes of each sample.</summary>
   public Dictionary<string, byte[]> sample_bytes { get; } = [];

   /// <summary>Each song.</summary>
   public Dictionary<string, AssembledSong> songs { get; } = [];

   /// <summary>Checks a manifest and reads its files.</summary>
   /// <param name="value">The manifest.</param>
   /// <param name="folder">The folder its files are in.</param>
   /// <param name="unsaved">Files that are not written yet, by their manifest paths.</param>
   public static AudioManifest check(object? value, string folder, IReadOnlyDictionary<string, byte[]>? unsaved = null)
   {
      AudioManifest manifest = new(value as JsonObject ?? [], folder, unsaved ?? new Dictionary<string, byte[]>());

      if (manifest.data.text("schema") != AudioRules.SCHEMA)
      {
         manifest.found.Add($"schema must be '{AudioRules.SCHEMA}'");
         return manifest;
      }

      manifest.check_mixer();
      HashSet<string> players = manifest.check_players();
      manifest.index();
      manifest.check_sounds();
      manifest.check_voices();
      manifest.check_songs();
      manifest.check_clips();
      manifest.check_table(players);
      return manifest;
   }

   /// <summary>Reads a manifest's file.</summary>
   /// <exception cref="ManifestError">Something is wrong with it; the message has every problem.</exception>
   public static AudioManifest load(string path)
   {
      object? value = JsonText.parse(File.ReadAllText(path));
      AudioManifest manifest = check(value, Path.GetDirectoryName(Path.GetFullPath(path))!);
      return manifest.found.Count == 0
         ? manifest : throw new ManifestError($"{path}:\n  " + string.Join("\n  ", manifest.found));
   }

   private void check_mixer()
   {
      if (data.get("mixer", new JsonObject()) is not JsonObject mixer)
      {
         found.Add("mixer: an object is expected");
         return;
      }

      if (AudioRules.rate_index(mixer.get("rate", (long)AudioRules.DEFAULT_RATE)) < 0)
      {
         found.Add($"mixer: 'rate' must be one of ({string.Join(", ", AudioRules.RATES)})");
      }

      VoiceChecks checks = new("mixer", keys, found);
      checks.check_number(mixer, "channels", 1, AudioRules.MAX_CHANNELS, AudioRules.DEFAULT_CHANNELS);
      checks.check_number(mixer, "master_volume", 0, AudioRules.MAX_MASTER_VOLUME, AudioRules.DEFAULT_MASTER_VOLUME);
      checks.check_number(mixer, "dac_bits", AudioRules.MIN_DAC_BITS, AudioRules.MAX_DAC_BITS,
                          AudioRules.DEFAULT_DAC_BITS);

      if (mixer.get("output", "stereo") is not ("stereo" or "mono"))
      {
         found.Add("mixer: 'output' must be stereo or mono");
      }
   }

   private HashSet<string> check_players()
   {
      HashSet<string> names = [];
      long total = AudioRules.CLIP_TRACKS;

      if (data.get("players", new JsonArray()) is not JsonArray players || players.Count > AudioRules.MAX_PLAYERS)
      {
         found.Add($"players: at most {AudioRules.MAX_PLAYERS}");
         return names;
      }

      foreach ((int i, object? value) in players.Index())
      {
         string where = $"players[{i}]";

         if (value is not JsonObject player || player.text("name") is not string name)
         {
            found.Add($"{where}: needs a 'name'");
            continue;
         }

         names.Add(name);
         total += new VoiceChecks(where, keys, found).check_number(player, "tracks", 1, SongAssembler.MAX_TRACKS, null);

         if (player.get("start_check", false) is not bool)
         {
            found.Add($"{where}: 'start_check' must be true or false");
         }
      }

      if (total > AudioRules.MAX_ALL_TRACKS)
      {
         found.Add($"players: {total} tracks with the clip players' {AudioRules.CLIP_TRACKS} (at most " +
                   $"{AudioRules.MAX_ALL_TRACKS})");
      }

      return names;
   }

   private void index()
   {
      foreach ((string section, string kind) in AudioRules.SECTIONS)
      {
         OrderedDictionary<string, JsonObject> keyed = [];
         entries[kind] = keyed;

         foreach ((int i, object? value) in listed(section).Index())
         {
            string where = $"{section}[{i}]";

            if (value is not JsonObject entry || entry.text("key") is not string key)
            {
               found.Add($"{where}: an object with a 'key' is expected");
               continue;
            }

            if (!key.StartsWith($"{kind}:", StringComparison.Ordinal))
            {
               found.Add($"{where}: key {JsonText.repr(key)} must start with '{kind}:'");
            }

            if (keyed.ContainsKey(key))
            {
               found.Add($"{where}: key {JsonText.repr(key)} given twice");
            }

            keyed[key] = entry;
         }

         keys[kind].UnionWith(keyed.Keys);
      }

      compressed.UnionWith(entries["sample"].Where(e => e.Value.text("format") == ConvertedSample.COMPRESSED)
                                            .Select(e => e.Key));
   }

   // A text or an object is no list, yet it has parts: each is wrong.
   private JsonArray listed(string section)
   {
      switch (data.get(section, new JsonArray()))
      {
         case JsonArray list:
            return list;

         case string text:
            return JsonArray.repeat(null, text.Length);

         case JsonObject parts:
            return JsonArray.repeat(null, parts.Count);

         default:
            found.Add($"{section}: a list is expected");
            return [];
      }
   }

   private void check_sounds()
   {
      foreach ((string key, JsonObject sample) in entries["sample"])
      {
         sample_bytes[key] = load_sample(sample, $"samples {key}");
      }

      foreach ((string key, JsonObject wave) in entries["wave"])
      {
         if (wave.text("data") is not { Length: AudioRules.WAVE_DIGITS } digits || !digits.All(char.IsAsciiHexDigit))
         {
            found.Add($"waves {key}: 'data' must be {AudioRules.WAVE_DIGITS} hex nibbles");
         }
      }

      foreach ((string key, JsonObject map) in entries["keymap"])
      {
         if (map.get("entries") is not JsonArray { Count: AudioRules.KEYS } values || !values.All(is_byte))
         {
            found.Add($"keymaps {key}: 'entries' must be {AudioRules.KEYS} integers 0-{byte.MaxValue}");
         }
      }
   }

   private static bool is_byte(object? value) => AudioRules.whole(value) is { } n && n >= 0 && n <= byte.MaxValue;

   private void check_voices()
   {
      foreach ((string key, JsonObject bank) in entries["bank"])
      {
         if (bank.array("voices") is JsonArray voices)
         {
            check_voices(voices, $"voice_banks {key}");
         }
         else
         {
            found.Add($"voice_banks {key}: 'voices' must be a list");
         }
      }

      foreach ((string key, JsonObject set) in entries["instruments"])
      {
         string where = $"instrument_sets {key}";

         if (set.TryGetValue("voices", out object? own))
         {
            if (own is JsonArray { Count: <= AudioRules.SET_VOICES } voices)
            {
               check_voices(voices, where);
            }
            else
            {
               found.Add($"{where}: 'voices' must be a list of at most {AudioRules.SET_VOICES}");
            }
         }
         else if (set.text("bank") is string bank && keys["bank"].Contains(bank))
         {
            new VoiceChecks(where, keys, found).check_number(set, "offset", 0, ushort.MaxValue);
         }
         else
         {
            found.Add($"{where}: needs 'voices', or a 'bank' and an 'offset'");
         }
      }
   }

   private void check_voices(JsonArray voices, string where)
   {
      foreach ((int i, object? voice) in voices.Index())
      {
         new VoiceChecks($"{where} voices[{i}]", keys, found).check(voice);
      }
   }

   private void check_songs()
   {
      foreach ((string key, JsonObject entry) in entries["song"])
      {
         string where = $"songs {key}";
         VoiceChecks checks = new(where, keys, found);

         if (entry.text("instruments") is not string set || !keys["instruments"].Contains(set))
         {
            found.Add($"{where}: 'instruments' must name an instruments: key");
         }

         checks.check_number(entry, "priority", 0, AudioRules.MAX_PRIORITY);

         if (entry.get("reverb") is not null)
         {
            checks.check_number(entry, "reverb", 0, AudioRules.MAX_REVERB, null);
         }

         if (load_song(entry, where) is AssembledSong song)
         {
            found.AddRange(SongDecoder.check(song, where));
            songs[key] = song;
         }
      }
   }

   private void check_clips()
   {
      foreach ((string key, JsonObject clip) in entries["clip"])
      {
         if (clip.TryGetValue("reverse_of", out object? other))
         {
            if (other is not string name || !entries["clip"].TryGetValue(name, out JsonObject? target) ||
                !target.ContainsKey("voice"))
            {
               found.Add($"clips {key}: 'reverse_of' must name a clip with a 'voice'");
            }

            continue;
         }

         object? voice = clip.get("voice");
         new VoiceChecks($"clips {key} voice", keys, found).check(voice);

         if (voice is JsonObject made && made.text("kind") != "sample")
         {
            found.Add($"clips {key}: a clip's voice is a sample voice");
         }
      }
   }

   private void check_table(HashSet<string> players)
   {
      if (data.get("song_table", new JsonArray()) is not JsonArray table || table.Count > ushort.MaxValue)
      {
         found.Add($"song_table: a list of at most {ushort.MaxValue} entries");
         return;
      }

      foreach ((int i, object? value) in table.Index())
      {
         string where = $"song_table[{i}]";

         if (value is not JsonObject entry)
         {
            found.Add($"{where}: an object is expected");
            continue;
         }

         if (entry.get("song") is object song && !(song is string key && keys["song"].Contains(key)))
         {
            found.Add($"{where}: 'song' must name a song: key or be null");
         }

         if (entry.text("player") is not string player || !players.Contains(player))
         {
            found.Add($"{where}: 'player' must name a player");
         }

         if (entry.TryGetValue("name", out object? name) && !(name is string text && text.Contains(':')))
         {
            found.Add($"{where}: 'name' is an Asset Key 'kind:NAME'");
         }
      }
   }

   private AssembledSong? load_song(JsonObject entry, string where)
   {
      try
      {
         if (entry.ContainsKey("asm"))
         {
            return SongAssembler.assemble(Encoding.UTF8.GetString(read(entry, "asm")), $"{where} {entry.text("asm")}");
         }

         if (entry.ContainsKey("data"))
         {
            byte[] bytes = read(entry, "data");

            if (entry.array("tracks") is JsonArray tracks && tracks.All(t => AudioRules.whole(t) is not null))
            {
               return new AssembledSong(bytes, [.. tracks.Select(t => (int)(AudioRules.whole(t) ?? 0))]);
            }

            found.Add($"{where}: 'tracks' must list each track's start offset");
            return null;
         }
      }
      catch (Exception e) when (is_unreadable(e))
      {
         found.Add($"{where}: {FileProblems.reason(e, last_path)}");
         return null;
      }
      catch (ManifestError e)
      {
         found.Add(e.Message);
         return null;
      }

      if (entry.ContainsKey("midi"))
      {
         return load_midi(entry, where);
      }

      found.Add($"{where}: a song needs 'data' + 'tracks', 'asm' or 'midi'");
      return null;
   }

   private AssembledSong? load_midi(JsonObject entry, string where)
   {
      try
      {
         byte[] bytes = read(entry, "midi");
         return MidiSong.convert(bytes, MidiOptions.of(entry)).song;
      }
      catch (Exception e) when (is_unreadable(e))
      {
         found.Add($"{where}: {FileProblems.reason(e, last_path)}");
      }
      catch (ManifestError e)
      {
         found.Add($"{where} {entry.text("midi")}: {e.Message}");
      }

      return null;
   }

   private byte[] load_sample(JsonObject entry, string where)
   {
      string? format = entry.get("format", ConvertedSample.PLAIN) as string;

      if (format is null || !AudioRules.SAMPLE_FORMATS.Contains(format))
      {
         found.Add($"{where}: 'format' must be one of " +
                   $"({string.Join(", ", AudioRules.SAMPLE_FORMATS.Select(f => JsonText.repr(f)))})");
      }

      VoiceChecks checks = new(where, keys, found);
      checks.check_number(entry, "pitch", 0, uint.MaxValue, null);
      long length = checks.check_number(entry, "length", 1, uint.MaxValue, null);
      object? loop = entry.get("loop", false);

      if (loop is not bool)
      {
         found.Add($"{where}: 'loop' must be true or false");
      }

      long start = checks.check_number(entry, "loop_start", 0, uint.MaxValue);

      if (PythonValues.is_true(loop) && start >= length)
      {
         found.Add($"{where}: loop_start {start} must be below length {length}");
      }

      if (!entry.ContainsKey("data"))
      {
         found.Add($"{where}: 'data' names the sample's bytes ('wav' sources go through tools/audio/wav_sample.py)");
         return [];
      }

      byte[] bytes;

      try
      {
         bytes = read(entry, "data");
      }
      catch (Exception e) when (is_unreadable(e))
      {
         found.Add($"{where}: {FileProblems.reason(e, last_path)}");
         return [];
      }

      long needed = format == ConvertedSample.COMPRESSED ? Dpcm.bytes_read(length) : length + 1;

      if (bytes.Length >= needed)
      {
         return bytes;
      }

      if (needed > LARGEST_SAMPLE)
      {
         // More than any cartridge holds: the length is a mistake, and the zeros would fill the memory.
         found.Add($"{where}: 'length' {length} is more than a cartridge holds");
         return bytes;
      }

      notes.Add($"{where}: {bytes.Length} bytes, padded with zeros to {needed} (playback reads them)");
      Array.Resize(ref bytes, (int)needed);
      return bytes;
   }

   private const long LARGEST_SAMPLE = 32L * 1024 * 1024;
   private string last_path = "";

   private byte[] read(JsonObject entry, string field)
   {
      string relative = PythonValues.text_of(entry.get(field));
      last_path = Path.Combine(folder, relative);
      return unsaved.TryGetValue(relative, out byte[]? bytes) ? bytes : File.ReadAllBytes(last_path);
   }

   private static bool is_unreadable(Exception e) => e is IOException or UnauthorizedAccessException;
}
