using System.Text;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Audio;
using Jade.Core.Compilers.Audio.Midi;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Audio;

/// <summary>What a track of an imported song plays.</summary>
/// <param name="source">The MIDI track and channel, or null.</param>
/// <param name="steps">Its commands.</param>
/// <param name="notes">Its notes.</param>
/// <param name="end_tick">When it ends, or null.</param>
/// <param name="loop_tick">When it jumps back, or null.</param>
/// <param name="before_program">Notes before its first instrument.</param>
public sealed record TrackReport((int track, int channel)? source, int steps, int notes, long? end_tick,
                                 long? loop_tick,
                                 int before_program);

/// <summary>What an import made.</summary>
/// <param name="tracks">Its tracks.</param>
/// <param name="frames">The frame it ends on, or null when it loops.</param>
/// <param name="size">Its bytes.</param>
public sealed record MidiReport(IReadOnlyList<TrackReport> tracks, int? frames, int size)
{
   /// <summary>Reads a song.</summary>
   public static MidiReport of(MidiSong song)
   {
      List<SongWalk> walks = [.. song.song.tracks.Select(t => SongWalk.follow(song.song.data, t))];
      return new MidiReport([.. walks.Select((w, i) => track(w, i < song.sources.Count ? song.sources[i] : null))],
                            SongWalk.frames_to_end(walks), song.song.data.Length);
   }

   /// <summary>It in words, a line each.</summary>
   public List<string> lines()
   {
      string end = frames is null ? "loops (no end)" : $"ends after {frames} frames";
      List<string> made = [$"{tracks.Count} tracks, {size} bytes, {end}"];

      foreach ((int i, TrackReport track) in tracks.Index())
      {
         string source = track.source is (int number, int channel) ? $"MIDI track {number} channel {channel}" : "-";
         string stop = track.end_tick is null ? $"loops at tick {track.loop_tick}" : $"end tick {track.end_tick}";
         made.Add($"track {i}: {source}: {track.notes} notes, {track.steps} commands, {stop}");

         if (track.before_program > 0)
         {
            made.Add($"   {track.before_program} notes come before the track's first PROGRAM (a program change): they " +
                     "play the track's reset voice, a square with envelope 0/0/0/0 (near silent)");
         }
      }

      return made;
   }

   /// <summary>What every track of a song plays, a command a line.</summary>
   public static string listing(MidiSong song)
   {
      StringBuilder text = new();

      foreach ((int i, int start) in song.song.tracks.Index())
      {
         SongWalk walk = SongWalk.follow(song.song.data, start);
         text.Append($"track {i} (MIDI track {song.sources[i].track}, channel {song.sources[i].channel}):\n");

         foreach (SongStep step in walk.steps)
         {
            text.Append($"   {step.tick,6} @{step.at:D5} {SongView.step_text(step)}\n");
         }

         string end = walk.end_tick is null ? $"loops at {walk.loop_tick} to @{walk.loop_to}" : $"end {walk.end_tick}";
         text.Append($"   {end}\n");
      }

      return text.ToString();
   }

   private static TrackReport track(SongWalk walk, (int, int)? source)
   {
      int notes = walk.steps.Count(s => SongFormat.is_note(s.command));
      int early = walk.steps.TakeWhile(s => s.command != SongFormat.PROGRAM).Count(s => SongFormat.is_note(s.command));
      return new TrackReport(source, walk.steps.Count, notes, walk.end_tick, walk.loop_tick, early);
   }
}

/// <summary>What an import of a MIDI file adds.</summary>
public sealed record MidiImport
{
   /// <summary>The song's name.</summary>
   public required string name { get; init; }

   /// <summary>The options as a command line has them.</summary>
   public string options { get; init; } = "";

   /// <summary>Options as a manifest has them; they come after the text.</summary>
   public JsonObject fields { get; init; } = [];

   /// <summary>"midi" keeps the MIDI file, "compiled" the song made from it.</summary>
   public string form { get; init; } = Songs.FORMS[0];

   /// <summary>The player of a new sound, or null for none.</summary>
   public string? player { get; init; }

   /// <summary>The name of the new sound, or null.</summary>
   public string? sound { get; init; }

   /// <summary>Whether it may take the place of a song with that name.</summary>
   public bool replace { get; init; }
}

/// <summary>Songs: their bytes, importing MIDI files, changing fields.</summary>
public static class Songs
{
   /// <summary>How an imported song is kept.</summary>
   public static readonly IReadOnlyList<string> FORMS = ["midi", "compiled"];

   private const string KIND = "song";
   private const string FOLDER = "songs";
   private static readonly string[] fields = ["instruments", "priority", "reverb", "options"];

   /// <summary>The bytes of a song, whatever it is made from.</summary>
   /// <exception cref="DocumentError">It can't be made.</exception>
   public static AssembledSong code(Document document, string key)
   {
      JsonObject alone = new() { ["schema"] = AudioRules.SCHEMA };
      alone["songs"] = new JsonArray([AudioEntries.entry(document, key)]);
      AudioManifest made = AudioManifest.check(alone, document.folder, document.pending_files);

      if (made.songs.TryGetValue(key, out AssembledSong? song))
      {
         return song;
      }

      string problems = string.Join("; ", made.problems.Where(p => p.Contains(key)));
      throw new DocumentError(problems.Length > 0 ? problems : $"{key}: cannot be loaded");
   }

   /// <summary>Reads options.</summary>
   /// <param name="text">As a command line has them.</param>
   /// <param name="fields">As a manifest has them, or null.</param>
   /// <exception cref="DocumentError">One is wrong.</exception>
   public static MidiOptions options(string text = "", JsonObject? fields = null)
   {
      JsonObject entry = fields is null ? [] : JsonValues.copy_object(fields);
      entry["options"] = text;

      try
      {
         return MidiOptions.of(entry);
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }
   }

   /// <summary>Makes a song of a MIDI file.</summary>
   /// <exception cref="DocumentError">The file or an option is wrong.</exception>
   public static MidiSong convert_midi(byte[] data, MidiOptions options, string name = KIND)
   {
      try
      {
         return MidiSong.convert(data, options, name);
      }
      catch (ManifestError e)
      {
         throw new DocumentError($"MIDI: {e.Message}");
      }
   }

   /// <summary>Imports a MIDI file.</summary>
   /// <param name="document">The manifest.</param>
   /// <param name="path">The file.</param>
   /// <param name="import">What it adds.</param>
   /// <returns>The song's entry and the number of its new sound, or null.</returns>
   public static (JsonObject entry, int? sound) import_midi(Document document, string path, MidiImport import)
   {
      if (!FORMS.Contains(import.form))
      {
         throw new DocumentError($"form must be one of {string.Join(", ", FORMS)}");
      }

      string key = AudioEntries.full_key(import.name, KIND);
      JsonObject? old = import.replace && AudioEntries.keys(document, KIND).Contains(key)
         ? AudioEntries.entry(document, key) : null;

      if (old is null)
      {
         _ = AudioEntries.new_key(document, key, KIND);
      }

      byte[] source = read(path);
      MidiSong song = convert_midi(source, options(import.options, import.fields), key[(KIND.Length + 1)..]);
      bool keeps_midi = import.form == FORMS[0];
      string relative = old?.text(keeps_midi ? "midi" : "data") ??
                        AudioEntries.unique_file(document, FOLDER, Samples.file_stem(key), keeps_midi ? ".mid"
                                                 : ".seq");
      JsonObject entry = keeps_midi ? midi_entry(key, relative, song.options) : song.entry(relative, key);
      int? number = import.player is null ? null : check_player(document, import.player);
      AudioEntries.edit_with_file(document, $"Import {Path.GetFileName(path)} as {key}", relative,
                                  keeps_midi ? source : song.song.data, data =>
      {
         Samples.put(data.array_or_new("songs"), key, old is not null, entry);

         if (import.player is not null)
         {
            data.array_or_new("song_table").Add(SoundTable.row(key, import.player, import.sound));
         }
      });
      return (entry, number);
   }

   /// <summary>Sets a field of a song's header.</summary>
   public static void set_field(Document document, string key, string name, object? value)
   {
      if (!fields.Contains(name))
      {
         throw new DocumentError(
            $"{name}: a song's header fields are instruments, priority, reverb (options: MIDI songs)");
      }

      _ = AudioEntries.entry(document, key);
      AudioEntries.edit(document, $"{name} of {key}", _ =>
      {
         JsonObject song = AudioEntries.entry(document, key);

         if (value is null && name == "options")
         {
            song.Remove(name);
         }
         else
         {
            song[name] = value;
         }
      });
   }

   private static byte[] read(string path)
   {
      try
      {
         return File.ReadAllBytes(path);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         throw new DocumentError($"{path}: {FileProblems.reason(e, path)}");
      }
   }

   private static JsonObject midi_entry(string key, string relative, MidiOptions options)
   {
      return new JsonObject
      {
         ["key"] = key, ["instruments"] = options.instruments, ["priority"] = (long)options.priority,
         ["reverb"] = (long?)options.reverb, ["midi"] = relative, ["options"] = options.text(),
      };
   }

   private static int check_player(Document document, string player)
   {
      return SoundTable.players(document).Any(p => p.text("name") == player)
         ? document.data.array("song_table")?.Count ?? 0
         : throw new DocumentError($"no player {JsonText.repr(player)}");
   }
}
