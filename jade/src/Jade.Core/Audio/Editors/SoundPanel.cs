using Jade.Core.Audio.Playback;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Audio.Editors;

/// <summary>Edits the table of sounds, the players and the mixer, and plays sounds, clips and two sounds at once.
/// </summary>
public sealed class SoundPanel : AudioPanel
{
   private const string TABLE = "table";
   private const string PAIR = "pair";
   private const string CLIPS = "clips";
   private const string EMPTY_SONG = "(none: the empty song)";
   private const int NAME_COLUMN = 0;
   private const int TRACKS_COLUMN = 1;
   private const int CHECK_COLUMN = 2;
   private const int LONGEST_DELAY = 600;
   private const int MOST_FRAMES = 3600;
   private static readonly string[] outputs = ["stereo", "mono"];

   private static readonly Tab[] tabs =
      [new(TABLE, "Song table and players"), new(PAIR, "Two sounds at once"), new(CLIPS, "Clips")];

   private readonly ChannelLanes chart = new() { empty_text = "Preview two sounds" };
   private readonly Dictionary<string, int> clip_values = ClipField.ALL.ToDictionary(f => f.name, f => f.usual);
   private string shown_tab = TABLE;
   private int chosen;
   private (int number, int revision)? entry_of;
   private string? song;
   private string player = "";
   private string name = "";
   private bool plays_saved;
   private string new_player = "";
   private int clip;
   private int first;
   private int second;
   private int delay = 1;
   private int frames = SoundPair.DEFAULT_FRAMES;
   private string outcome = "";

   /// <summary>Makes the panel.</summary>
   public SoundPanel(AudioPage page) : base(page)
   {
      bar = new RenderBar("sound", play_sound)
      {
         action = "Play sound", plays_at_once = true, extra = () => new Check("Whole saved table", plays_saved, on =>
         {
            plays_saved = on;
            bar!.refresh();
         })
         {
            tip = "Play from the table as saved and as the game's build compiles it (every number), instead of the " +
                  "editor's current data",
         },
      };
      clip_bar = new RenderBar("clip", play_clip) { action = "Play clip", plays_at_once = true };
      pair_bar = new RenderBar("sounds", play_pair) { action = "Preview", has_options = false };
   }

   /// <inheritdoc/>
   public override string id => "audio_sounds";

   /// <inheritdoc/>
   public override string title => "Sound effects";

   /// <summary>Renders and plays a sound.</summary>
   public RenderBar bar { get; }

   /// <summary>Renders and plays a clip.</summary>
   public RenderBar clip_bar { get; }

   /// <summary>Renders and plays two sounds.</summary>
   public RenderBar pair_bar { get; }

   /// <inheritdoc/>
   protected override IEnumerable<Panel> inner_panels => [bar, clip_bar, pair_bar, chart];

   /// <inheritdoc/>
   public override void stop()
   {
      foreach (RenderBar own in (RenderBar[])[bar, clip_bar, pair_bar])
      {
         own.stop();
      }
   }

   /// <inheritdoc/>
   public override void manifest_opened()
   {
      bar.forget();
      clip_bar.forget();
      pair_bar.forget();
      chart.show((SoundPair?)null);
      outcome = "";
      entry_of = null;
      select(0);
   }

   /// <summary>Shows a sound.</summary>
   public void select(int number)
   {
      chosen = number;
      first = number;
      refresh();
   }

   /// <inheritdoc/>
   protected override Node content()
   {
      return new Tabs(tabs, shown_tab, tab => change(() =>
      {
         stop();
         shown_tab = tab;
      }), shown_tab switch
      {
         PAIR => pair_view(),
         CLIPS => clip_view(),
         _ => table_view(),
      });
   }

   private void change(Action set)
   {
      set();
      refresh();
   }

   // -- the table ----------------------------------------------------------------------------------------------

   private Split table_view()
   {
      List<SoundRow> rows = SoundTable.sounds(document);
      chosen = Math.Clamp(chosen, 0, Math.Max(rows.Count - 1, 0));
      read_entry(rows);
      List<string> songs = [EMPTY_SONG, .. AudioEntries.keys(document, "song")];
      TableColumn[] columns =
         [new("Sound"), new("Song"), new("Player"), new("Name"), new("Priority"), new("Start check")];
      Column table = new(
         new Scroll(new Table(columns, [.. rows.Select(row => (IReadOnlyList<TableCell>)
         [
            $"{row.number}", row.song ?? "(none)", row.player, row.name ?? "", $"{row.priority}",
            row.start_check ? "yes" : "no",
         ])])
         {
            key = "sounds", selected_row = rows.Count > 0 ? chosen : -1, select = (row, _) =>
            {
               if (row >= 0 && row != chosen)
               {
                  select(row);
               }
            }, activate = (row, _) =>
            {
               select(row);
               play_sound();
            },
         }) { weight = 1 },
         new Row(Choice.of("Song", songs, song ?? EMPTY_SONG,
                           key => change(() => song = key == EMPTY_SONG ? null : key)),
                 Choice.of("Player", players, player, key => change(() => player = key)),
                 new TextField("Name", name, text => name = text.Trim())
                 {
                    placeholder = "optional sound:NAME", live = true,
                 },
                 new Button("Apply", apply) { tip = "Write the entry", enabled = rows.Count > 0 },
                 new Button("Add sound", add_sound) { tip = "Append an entry with this song and player" },
                 new Button("Remove last", () => attempt(() => SoundTable.remove(document, rows.Count - 1)))
                 {
                    enabled = rows.Count > 0,
                 }) { wraps = true },
         new Embedded(bar) { key = "bar" });
      return new Split(true,
         new Group("Song table (double-click a sound to play it on its player)", table) { weight = 2 },
         new Group("Players and mixer", player_view(rows)) { weight = 1 });
   }

   // The fields below the table keep what was typed until another sound or change comes.
   private void read_entry(List<SoundRow> rows)
   {
      if (rows.Count == 0)
      {
         player = players.Contains(player) ? player : players.FirstOrDefault() ?? "";
      }
      else if (entry_of != (chosen, document.revision))
      {
         (song, player, name) = (rows[chosen].song, rows[chosen].player, rows[chosen].name ?? "");
      }

      entry_of = (chosen, document.revision);
   }

   private void apply()
   {
      attempt(() => SoundTable.set(document, chosen, song, player, name.Length > 0 ? name : null));
   }

   private void add_sound()
   {
      attempt(() => select(SoundTable.add(document, song, player, name.Length > 0 ? name : null)));
   }

   private Column player_view(List<SoundRow> rows)
   {
      TableColumn[] columns =
      [
         new("Player", CellKind.Text), new("Tracks", CellKind.Text), new("Start check", CellKind.Check), new("Sounds"),
      ];
      return new Column(
         new Scroll(new Table(columns, [.. SoundTable.players(document).Select((p, i) => (IReadOnlyList<TableCell>)
         [
            PythonValues.text_of(p.get("name")), PythonValues.text_of(p.get("tracks")),
            PythonValues.is_true(p.get("start_check")) ? "true" : "false", $"{rows.Count(r => r.player_index == i)}",
         ])]) { key = "players", commit = change_player }) { weight = 1 },
         new Row(new TextField(null, new_player, text => new_player = text.Trim())
                 {
                    key = "new player", placeholder = "new player", live = true,
                 }, new Button("Add player", add_player)),
         new Label($"{SoundTable.track_total(document)} tracks of {AudioRules.MAX_ALL_TRACKS} with the clip players' " +
                   $"{AudioRules.CLIP_TRACKS}; players run in this order") { key = "track total" },
         mixer_view());
   }

   private void change_player(int row, int column, string text)
   {
      attempt(() =>
      {
         switch (column)
         {
            case NAME_COLUMN:
               SoundTable.set_player(document, row, name: text.Trim());
               break;

            case TRACKS_COLUMN when int.TryParse(text, out int tracks):
               SoundTable.set_player(document, row, tracks: tracks);
               break;

            case CHECK_COLUMN:
               SoundTable.set_player(document, row, start_check: text == "true");
               break;
         }
      });
   }

   private void add_player()
   {
      if (new_player.Length == 0)
      {
         say("Type the new player's name first");
         return;
      }

      attempt(() =>
      {
         SoundTable.add_player(document, new_player, 1, false);
         new_player = "";
      });
   }

   private Column mixer_view()
   {
      JsonObject mixer = document.data.child("mixer") ?? [];
      void set(string field, object value)
      {
         put(mixer.get(field), value, () => SoundTable.set_mixer(document, field, value));
      }

      return new Column(
         Choice.of("Rate (Hz)", [.. AudioRules.RATES.Select(r => $"{r}")],
                   $"{mixer.integer("rate", AudioRules.DEFAULT_RATE)}", rate => set("rate", long.Parse(rate))),
         number("Sampled channels", mixer.integer("channels", AudioRules.DEFAULT_CHANNELS), 1, AudioRules.MAX_CHANNELS,
                value => set("channels", (long)value)),
         number("Master volume", mixer.integer("master_volume", AudioRules.DEFAULT_MASTER_VOLUME), 0,
                AudioRules.MAX_MASTER_VOLUME, value => set("master_volume", (long)value)),
         Choice.of("Output at start", outputs, mixer.text("output") ?? outputs[0], value => set("output", value)));
   }

   private void play_sound()
   {
      List<SoundRow> rows = SoundTable.sounds(document);

      if (chosen >= rows.Count)
      {
         return;
      }

      int number = chosen;
      RenderOptions options = bar.options;

      try
      {
         if (plays_saved)
         {
            string path = document.path;
            bar.start($"sound {number}", () => Listening.saved(path, number, options));
            return;
         }

         PreviewManifest preview = PreviewManifest.of(document, [PreviewSound.of_sound(document, number)]);
         bar.start($"sound {number}", () => Listening.play(preview, options));
      }
      catch (DocumentError e)
      {
         bar.tell(e.Message);
      }
   }

   // -- clips --------------------------------------------------------------------------------------------------

   private List<JsonObject> clips => [.. AudioEntries.entries(document, "clips")];

   private Column clip_view()
   {
      List<JsonObject> found = clips;
      clip = Math.Clamp(clip, 0, Math.Max(found.Count - 1, 0));
      ListEntry entry(JsonObject value, int i)
      {
         string how = value.ContainsKey("reverse_of") ? $"reverse of {value.text("reverse_of")}"
            : VoiceFields.summary(value.child("voice"));
         return new ListEntry($"{i}", $"{i}: {value.text("key")}  {how}");
      }

      return new Column(
         new Group("Clips", new Row(
            new EntryList([.. found.Select(entry)], found.Count > 0 ? $"{clip}" : null,
                          chosen_id => change(() => clip = int.Parse(chosen_id))) { key = "clips", weight = 1 },
            new Column([.. ClipField.ALL.Select(f => number(f.name, clip_values[f.name], f.lowest, f.highest,
                                                            value => change(() => clip_values[f.name] = value)))])))
         { weight = 1 }, new Embedded(clip_bar) { key = "clip bar" });
   }

   private void play_clip()
   {
      List<JsonObject> found = clips;

      if (clip < found.Count)
      {
         int number = clip;
         string key = found[number].text("key") ?? "";
         ClipOptions values = ClipField.options_of(clip_values);
         RenderOptions options = clip_bar.options;
         PreviewManifest preview = PreviewManifest.of_clip(document, number);
         clip_bar.start($"clip {number}",
                        () => Listening.clip(preview, $"clip {number} ({key})", values, options));
      }
   }

   // -- two sounds ---------------------------------------------------------------------------------------------

   private Group pair_view()
   {
      int last = Math.Max(SoundTable.sounds(document).Count - 1, 0);
      return new Group("Priority and channel stealing: two sounds at once", new Column(
         new Row(number("First sound", Math.Min(first, last), 0, last, value => change(() => first = value)),
                 number("then", Math.Min(second, last), 0, last, value => change(() => second = value)),
                 number("after (frames)", delay, 0, LONGEST_DELAY, value => change(() => delay = value)),
                 number("run (frames)", frames, 1, MOST_FRAMES, value => change(() => frames = value)))
         { wraps = true },
         new Embedded(pair_bar) { key = "pair bar" },
         new Split(false, new Embedded(chart) { key = "chart", weight = 2 }, report("outcome", outcome))
         { weight = 1 }));
   }

   private void play_pair()
   {
      int last = Math.Max(SoundTable.sounds(document).Count - 1, 0);

      try
      {
         (int first, int second) numbers = (Math.Min(first, last), Math.Min(second, last));
         (int after, int count) = (delay, frames);
         PreviewManifest preview = SoundPair.preview_of(document, numbers.first, numbers.second);
         SoundPair? heard = null;
         pair_bar.start("two sounds", () =>
         {
            heard = Listening.pair(preview, numbers, after, count);
            return heard.render;
         }, _ => show_pair(heard!));
      }
      catch (DocumentError e)
      {
         outcome = e.Message;
         refresh();
      }
   }

   private void show_pair(SoundPair preview)
   {
      chart.show(preview);
      List<SoundRow> rows = SoundTable.sounds(document);
      (string label, int number)[] sounds = [("first", preview.numbers.first), ("second", preview.numbers.second)];
      IEnumerable<string> head = sounds.Where(s => s.number < rows.Count).Select(s =>
      {
         SoundRow row = rows[s.number];
         return $"{s.label}: sound {s.number} = {row.song ?? "None"} on {row.player} (priority {row.priority})";
      });
      outcome = string.Join('\n', [.. head, "", .. preview.lines()]);
      pair_bar.tell($"{preview.thefts.Count} channels taken; the mix is ready to play");
      refresh();
   }
}
