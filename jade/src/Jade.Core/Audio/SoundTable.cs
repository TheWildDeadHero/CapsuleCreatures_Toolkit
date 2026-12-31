using Jade.Core.Compilers;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Audio;

/// <summary>A sound of the table.</summary>
/// <param name="number">Its number.</param>
/// <param name="song">Its song, or null for silence.</param>
/// <param name="player">The player it plays on.</param>
/// <param name="player_index">The player's number, or -1.</param>
/// <param name="name">Its name, or null.</param>
/// <param name="priority">Its song's priority.</param>
/// <param name="start_check">Whether its player refuses a song of a lower priority.</param>
public sealed record SoundRow(int number, string? song, string player, int player_index, string? name, long priority,
                              bool start_check);

/// <summary>The sounds a game plays by number, the players and the mixer.</summary>
public static class SoundTable
{
   private const string TABLE = "song_table";
   private const string PLAYERS = "players";
   private const string NAME_KIND = "sound";
   private static readonly string[] mixer_fields = ["rate", "channels", "master_volume", "dac_bits", "output"];

   /// <summary>The players.</summary>
   public static List<JsonObject> players(Document document) => [.. AudioEntries.entries(document, PLAYERS)];

   /// <summary>The sounds.</summary>
   public static List<SoundRow> sounds(Document document)
   {
      List<JsonObject> players = SoundTable.players(document);
      Dictionary<string, long> priorities = [];

      foreach (JsonObject song in AudioEntries.entries(document, "songs"))
      {
         priorities[song.text("key") ?? ""] = song.integer("priority", 0);
      }

      return [.. (document.data.array(TABLE) ?? []).Select((value, i) =>
      {
         JsonObject entry = value as JsonObject ?? [];
         string? song = entry.text("song");
         int player = players.FindIndex(p => p.get("name") is string name && name == entry.text("player"));
         return new SoundRow(i, song, PythonValues.text_of(entry.get("player")), player, entry.text("name"),
                             priorities.GetValueOrDefault(song ?? ""),
                             player >= 0 && PythonValues.is_true(players[player].get("start_check")));
      })];
   }

   /// <summary>The number of a sound given by number, name or song.</summary>
   /// <exception cref="DocumentError">There is none.</exception>
   public static int find(Document document, string text)
   {
      List<SoundRow> rows = sounds(document);

      if (text.Length > 0 && text.All(char.IsAsciiDigit))
      {
         return int.TryParse(text, out int number) && number < rows.Count
            ? number : throw new DocumentError($"sound {System.Numerics.BigInteger.Parse(text)}: the table has {rows.Count} entries");
      }

      SoundRow? found = rows.Find(r => r.name == text) ?? rows.Find(r => r.song == text);
      return found?.number ?? throw new DocumentError($"no sound {JsonText.repr(text)} in the song table");
   }

   /// <summary>Gives a sound another song, or none.</summary>
   public static void set_song(Document document, int number, string? song)
   {
      change(document, number, entry => entry["song"] = song);
   }

   /// <summary>Gives a sound another player.</summary>
   public static void set_player_of(Document document, int number, string player)
   {
      change(document, number, entry => entry["player"] = player);
   }

   /// <summary>Gives a sound another name, or none.</summary>
   public static void set_name(Document document, int number, string? name)
   {
      change(document, number, entry => put_name(entry, name));
   }

   /// <summary>Gives a sound another song, player and name at once.</summary>
   public static void set(Document document, int number, string? song, string player, string? name)
   {
      change(document, number, entry =>
      {
         entry["song"] = song;
         entry["player"] = player;
         put_name(entry, name);
      });
   }

   /// <summary>Adds a sound.</summary>
   /// <returns>Its number.</returns>
   public static int add(Document document, string? song, string player, string? name = null)
   {
      int number = document.data.array(TABLE)?.Count ?? 0;
      AudioEntries.edit(document, $"Add sound {number}",
                        data => data.array_or_new(TABLE).Add(row(song, player, name)));
      return number;
   }

   /// <summary>Removes the last sound.</summary>
   /// <exception cref="DocumentError">It is not the last.</exception>
   public static void remove(Document document, int number)
   {
      if (number != (document.data.array(TABLE)?.Count ?? 0) - 1)
      {
         throw new DocumentError("only the last sound can be removed (the numbers of the others would change); set an " +
                                 "entry's song to none to empty it");
      }

      AudioEntries.edit(document, $"Remove sound {number}", data => data.array(TABLE)!.RemoveAt(number));
   }

   /// <summary>Changes a player; sounds follow a new name.</summary>
   /// <param name="document">The manifest.</param>
   /// <param name="index">The player's number.</param>
   /// <param name="name">Its new name, or null.</param>
   /// <param name="tracks">Its new tracks, or null.</param>
   /// <param name="start_check">Whether it refuses a song of a lower priority, or null.</param>
   public static void set_player(Document document, int index, string? name = null, int? tracks = null,
                                 bool? start_check = null)
   {
      List<JsonObject> players = SoundTable.players(document);

      if (index < 0 || index >= players.Count)
      {
         throw new DocumentError($"player {index}: there are {players.Count}");
      }

      string? old = players[index].text("name");

      if (name is not null && name != old)
      {
         refuse_taken(players, name);
      }

      AudioEntries.edit(document, $"Player {old ?? "None"}", data =>
      {
         JsonObject player = SoundTable.players(document)[index];

         if (name is not null && name != old)
         {
            player["name"] = name;

            foreach (JsonObject sound in (data.array(TABLE) ?? []).objects().Where(e => e.text("player") == old))
            {
               sound["player"] = name;
            }
         }

         if (tracks is not null)
         {
            player["tracks"] = (long)tracks;
         }

         if (start_check is not null)
         {
            player["start_check"] = start_check;
         }
      });
   }

   /// <summary>Adds a player.</summary>
   /// <returns>Its number.</returns>
   public static int add_player(Document document, string name, int tracks, bool start_check)
   {
      List<JsonObject> players = SoundTable.players(document);
      refuse_taken(players, name);
      AudioEntries.edit(document, $"Add player {name}", data => data.array_or_new(PLAYERS).Add(
         new JsonObject { ["name"] = name, ["tracks"] = (long)tracks, ["start_check"] = start_check }));
      return players.Count;
   }

   /// <summary>Tracks of all players, the clip players' included.</summary>
   public static long track_total(Document document)
   {
      return players(document).Sum(p => p.integer("tracks", 0)) + AudioRules.CLIP_TRACKS;
   }

   /// <summary>Changes a setting of the mixer.</summary>
   public static void set_mixer(Document document, string name, object? value)
   {
      if (!mixer_fields.Contains(name))
      {
         throw new DocumentError($"{name}: the mixer's settings are {string.Join(", ", mixer_fields)}");
      }

      AudioEntries.edit(document, $"Mixer {name}", data => data.child_or_new("mixer")[name] = value);
   }

   private static void put_name(JsonObject entry, string? name)
   {
      if (name is null)
      {
         entry.Remove("name");
      }
      else if (name.Length > 0)
      {
         entry["name"] = AudioEntries.full_key(name, NAME_KIND);
      }
   }

   /// <summary>An entry of the table.</summary>
   internal static JsonObject row(string? song, string player, string? name)
   {
      JsonObject made = new() { ["song"] = song, ["player"] = player };

      if (!string.IsNullOrEmpty(name))
      {
         made["name"] = AudioEntries.full_key(name, NAME_KIND);
      }

      return made;
   }

   private static void change(Document document, int number, Action<JsonObject> change)
   {
      int count = document.data.array(TABLE)?.Count ?? 0;

      if (number < 0 || number >= count)
      {
         throw new DocumentError($"sound {number}: the table has {count} entries");
      }

      AudioEntries.edit(document, $"Sound {number}", data => change((JsonObject)data.array(TABLE)![number]!));
   }

   private static void refuse_taken(List<JsonObject> players, string name)
   {
      if (players.Any(p => p.text("name") == name))
      {
         throw new DocumentError($"a player is called {JsonText.repr(name)} already");
      }
   }
}
