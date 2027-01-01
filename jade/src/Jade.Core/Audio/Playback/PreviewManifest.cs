using System.Security.Cryptography;
using System.Text;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Audio.Playback;

/// <summary>
/// A manifest that has only the sounds of a preview, unsaved changes included. Samples no sound can reach are left out,
/// so nothing else in the manifest is read. It is made from the document at once and can be played by another thread.
/// </summary>
public sealed class PreviewManifest
{
   private const string SONGS = "songs";
   private const string SAMPLES = "samples";
   private const string CLIPS = "clips";
   private const string SONG_SUFFIX = ".seq";
   private const int NAME_DIGITS = 12;
   private static readonly string[] outer_kinds = ["split", "drums"];

   private readonly Document document;
   private readonly string folder;
   private readonly Dictionary<string, string> by_song = [];
   private readonly JsonArray songs = [];
   private readonly HashSet<string> kept = [];

   private PreviewManifest(Document document, IReadOnlyList<PreviewSound> sounds, IReadOnlyList<JsonObject> instruments,
                           IReadOnlyList<JsonObject> clips)
   {
      this.document = document;
      folder = document.folder;
      this.sounds = sounds;
      JsonArray table = new(sounds.Select(s => new JsonObject { ["song"] = add_song(s), ["player"] = s.player }));
      keep_samples(instruments, clips);
      data = manifest(table, instruments, clips);
      // The document may change before it is played.
      this.document = null!;
   }

   /// <summary>The sounds.</summary>
   public IReadOnlyList<PreviewSound> sounds { get; }

   /// <summary>The manifest.</summary>
   public JsonObject data { get; }

   /// <summary>Its songs and the samples that are not saved yet, by the names it has for them.</summary>
   public Dictionary<string, byte[]> files { get; } = [];

   /// <summary>Makes the manifest of a preview.</summary>
   /// <param name="document">The manifest the sounds are from.</param>
   /// <param name="sounds">The sounds; they get the numbers 0, 1 and so on.</param>
   /// <param name="instruments">Instrument sets the document does not have.</param>
   /// <exception cref="DocumentError">A song can't be made.</exception>
   public static PreviewManifest of(Document document, IReadOnlyList<PreviewSound> sounds,
                                    params IReadOnlyList<JsonObject> instruments)
   {
      return new PreviewManifest(document, sounds, instruments, []);
   }

   /// <summary>Makes the manifest of one clip, which gets the number 0.</summary>
   /// <param name="document">The manifest the clip is from.</param>
   /// <param name="number">The clip's number there.</param>
   /// <exception cref="DocumentError">There is no such clip.</exception>
   public static PreviewManifest of_clip(Document document, int number)
   {
      List<JsonObject> clips = [.. AudioEntries.entries(document, CLIPS)];
      return number >= 0 && number < clips.Count
         ? new PreviewManifest(document, [], [], [clips[number],
              .. clips.Where(clip => clip != clips[number] && clip.text("key") == clips[number].text("reverse_of"))])
         : throw new DocumentError($"clip {number}: the manifest has {clips.Count}");
   }

   /// <summary>Checks it as the build does and makes it ready to play.</summary>
   /// <exception cref="DocumentError">The build would not take it.</exception>
   internal SoundBank bank() => new(AudioManifest.check(data, folder, files));

   private JsonObject manifest(JsonArray table, IReadOnlyList<JsonObject> instruments,
                               IReadOnlyList<JsonObject> clips)
   {
      return JsonValues.copy_object(new JsonObject
      {
         ["schema"] = AudioRules.SCHEMA,
         ["mixer"] = document.data.get("mixer", EmptyDocuments.of(AudioRules.SCHEMA).get("mixer")),
         ["players"] = section("players"), ["song_table"] = table, [SAMPLES] = samples(), ["waves"] = section("waves"),
         ["keymaps"] = section("keymaps"),
         ["voice_banks"] = new JsonArray(section("voice_banks").Select(pruned)),
         ["instrument_sets"] = new JsonArray(section("instrument_sets").Concat(instruments).Select(pruned)),
         [SONGS] = songs, [CLIPS] = new JsonArray(clips),
      });
   }

   private JsonArray section(string name) => document.data.array(name) ?? [];

   // The preview's key of a song; the same song with the same silent tracks is kept once.
   private string? add_song(PreviewSound sound)
   {
      if (sound.song is null)
      {
         return null;
      }

      string tag = $"{string.Join(',', sound.muted.Order())} {sound.song}";

      if (by_song.TryGetValue(tag, out string? known))
      {
         return known;
      }

      JsonObject source = sound.code is null
         ? AudioEntries.entry(document, sound.song)
         : new JsonObject { ["instruments"] = sound.instruments, ["priority"] = sound.priority };
      AssembledSong song = SongView.mute(sound.code ?? Songs.code(document, sound.song), sound.muted);
      string name = $"preview_{by_song.Count}";
      string file = $"{SONGS}/{name}{SONG_SUFFIX}";
      files[file] = song.data;
      songs.Add(new JsonObject
      {
         ["key"] = $"song:{name}", ["instruments"] = source.get("instruments"),
         ["priority"] = source.get("priority", 0L), ["reverb"] = source.get("reverb"), ["data"] = file,
         ["tracks"] = new JsonArray(song.tracks.Select(at => (object?)(long)at)),
      });
      return by_song[tag] = $"song:{name}";
   }

   private void keep_samples(IReadOnlyList<JsonObject> instruments, IReadOnlyList<JsonObject> clips)
   {
      HashSet<string?> own = [.. instruments.Select(set => set.text("key"))];
      Stack<string?> left = new(songs.objects().Select(s => s.text("instruments")).Where(key => !own.Contains(key)));
      HashSet<string> known = [.. AudioEntries.keys(document, "instruments")];
      HashSet<string> seen = [];

      foreach (JsonObject voice in instruments.SelectMany(set => (set.array("voices") ?? []).objects()))
      {
         keep(voice, left);
      }

      foreach (JsonObject clip in clips)
      {
         keep(clip.child("voice"), left);
      }

      while (left.TryPop(out string? key))
      {
         if (key is null || !known.Contains(key) || !seen.Add(key))
         {
            continue;
         }

         foreach (WindowVoice place in Instruments.window(document, key, Instruments.WINDOW_READ))
         {
            keep(place.voice, left);
         }
      }
   }

   private void keep(JsonObject? voice, Stack<string?> sets)
   {
      if (outer_kinds.Contains(voice?.text("kind")))
      {
         sets.Push(voice!.text("instruments"));
      }
      else if (voice?.text("kind") == "sample" && voice.text("sample") is { Length: > 0 } sample)
      {
         kept.Add(sample);
      }
   }

   private object? pruned(object? entry)
   {
      if (entry is not JsonObject holder || holder.array("voices") is not JsonArray voices)
      {
         return entry;
      }

      JsonObject copy = JsonValues.copy_object(holder);
      copy["voices"] = new JsonArray(voices.Select(
         v => v is JsonObject voice && voice.text("kind") == "sample" && !kept.Contains(voice.text("sample") ?? "")
            ? new JsonObject { ["kind"] = "none" } : v));
      return copy;
   }

   private JsonArray samples()
   {
      return new JsonArray(section(SAMPLES).objects().Where(e => kept.Contains(e.text("key") ?? "")).Select(entry =>
      {
         JsonObject copy = JsonValues.copy_object(entry);

         if (entry.text("data") is string file)
         {
            copy["data"] = sample_path(file);
         }

         return copy;
      }));
   }

   // A sample stays in its file; one that is not saved yet is kept in memory.
   private string sample_path(string file)
   {
      if (!document.pending_files.TryGetValue(file, out byte[]? bytes))
      {
         return PathText.unified(PathText.real(Path.Combine(document.folder, file)));
      }

      string digest = Convert.ToHexStringLower(SHA1.HashData(Encoding.UTF8.GetBytes(file)))[..NAME_DIGITS];
      string name = $"{SAMPLES}/{digest}_{Path.GetFileName(file)}";
      files[name] = bytes;
      return name;
   }
}
