using Jade.Core.Compilers;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Audio.Playback;

/// <summary>A sound of a preview: a song on a player.</summary>
/// <param name="song">The song's key, or null for the empty song.</param>
/// <param name="player">The player's name.</param>
public sealed record PreviewSound(string? song, string player)
{
   /// <summary>Ticks a note is held unless told otherwise.</summary>
   public const int NOTE_TICKS = 60;

   /// <summary>The instrument set a tried voice gets.</summary>
   public const string NOTE_SET = "instruments:studio_note_preview";

   private const int NOTE_VOLUME = 127;

   /// <summary>The tracks that are silent.</summary>
   public IReadOnlyCollection<int> muted { get; init; } = [];

   /// <summary>The song's bytes if it is none of the manifest's, or null.</summary>
   public AssembledSong? code { get; init; }

   /// <summary>The instrument set of such a song.</summary>
   public string? instruments { get; init; }

   /// <summary>The priority of such a song.</summary>
   public long priority { get; init; }

   /// <summary>What the preview plays, for a message.</summary>
   public string label
   {
      get
      {
         string silent = muted.Count > 0 ? $", tracks [{string.Join(", ", muted.Order())}] muted" : "";
         return $"{song ?? "the empty song"} on {player}{silent}";
      }
   }

   /// <summary>A song of the manifest on the player it is used with.</summary>
   /// <exception cref="DocumentError">There are no players.</exception>
   public static PreviewSound of_song(Document document, string key, string? player = null,
                                      IReadOnlyCollection<int>? muted = null)
   {
      return new PreviewSound(key, player ?? player_of(document, key)) { muted = muted ?? [] };
   }

   /// <summary>A sound of the table.</summary>
   /// <exception cref="DocumentError">There is no such sound.</exception>
   public static PreviewSound of_sound(Document document, int number)
   {
      List<SoundRow> rows = SoundTable.sounds(document);
      return number >= 0 && number < rows.Count
         ? new PreviewSound(rows[number].song, rows[number].player)
         : throw new DocumentError($"sound {number}: the table has {rows.Count} entries");
   }

   /// <summary>A note of a voice.</summary>
   /// <param name="document">The manifest.</param>
   /// <param name="voice">The voice.</param>
   /// <param name="key">The key that is played.</param>
   /// <param name="held">How many ticks it is held.</param>
   /// <param name="player">The player, or null for the first one.</param>
   /// <returns>The sound, and the instrument set it needs.</returns>
   /// <exception cref="DocumentError">There are no players, or the key is none.</exception>
   public static (PreviewSound sound, JsonObject instruments) of_note(Document document, JsonObject voice, int key,
                                                                    int held, string? player = null)
   {
      List<string> lines = ["TRACK", "PROGRAM 0", $"VOLUME {NOTE_VOLUME}", $"NOTE 0 {key} v{NOTE_VOLUME}"];

      for (int left = Math.Max(held, 1); left > 0;)
      {
         int step = SongFormat.LENGTHS.Last(length => length <= left);
         lines.Add($"WAIT {step}");
         left -= step;
      }

      AssembledSong song;

      try
      {
         song = SongAssembler.assemble(string.Join('\n', lines.Append("NOTE_OFF").Append("END")) + "\n",
                                       "note preview");
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }

      string name = player ?? first_player(document);
      string label = $"song:{voice.text("kind")}_note_{SongFormat.key_name(key)}";
      return (new PreviewSound(label, name) { code = song, instruments = NOTE_SET },
              new JsonObject { ["key"] = NOTE_SET, ["voices"] = new JsonArray([voice]) });
   }

   private static string player_of(Document document, string key)
   {
      return SoundTable.sounds(document).FirstOrDefault(s => s.song == key && s.player_index >= 0)?.player
         ?? first_player(document);
   }

   private static string first_player(Document document)
   {
      return SoundTable.players(document) is [JsonObject first, ..]
         ? PythonValues.text_of(first.get("name")) : throw new DocumentError("the manifest has no players");
   }
}
