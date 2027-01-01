using System.Globalization;
using Jade.Core.Audio.Playback;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Audio.Editors;

/// <summary>Shows the songs, their tracks and commands, and plays them.</summary>
public sealed class SongPanel : AudioPanel
{
   private const double TRACKS_HEIGHT = 170;
   private const int MUTE_COLUMN = 4;
   private const string TIMELINE = "timeline";
   private const string COMMANDS = "commands";
   private const string TEMPO = "tempo";
   private const string STATE = "state";
   private const string OUTPUT = "output";
   private const int WAVE_PARTS = 800;
   private static readonly string[] file_fields = ["data", "asm", "midi"];

   private static readonly Tab[] tabs =
   [
      new(TIMELINE, "Timeline"), new(COMMANDS, "Commands"), new(TEMPO, "Tempo"), new(STATE, "Player state"),
      new(OUTPUT, "Output"),
   ];

   private readonly NoteRoll roll;
   private readonly ChannelLanes lanes;
   private readonly WavePicture wave = new() { empty_text = "Render to see the output" };
   private readonly HashSet<int> muted = [];
   private readonly HashSet<int> solo = [];
   private string filter = "";
   private string? chosen;
   private string? player;
   private (string key, int revision)? made_for;
   private SongView? song;
   private string? error;
   private string shown_tab = TIMELINE;
   private int command_track;
   private SoundRender? heard;
   private int frame = -1;

   /// <summary>Makes the panel.</summary>
   public SongPanel(AudioPage page) : base(page)
   {
      roll = new NoteRoll(pick_tick);
      lanes = new ChannelLanes(show_frame) { empty_text = "Render to see the player state over time" };
      bar = new RenderBar("song", render) { tick = advance };
   }

   /// <inheritdoc/>
   public override string id => "audio_songs";

   /// <inheritdoc/>
   public override string title => "Songs";

   /// <summary>Renders and plays the song.</summary>
   public RenderBar bar { get; }

   /// <summary>The chosen song, or null.</summary>
   public string? current
   {
      get
      {
         List<string> known = listed;
         return chosen is not null && known.Contains(chosen) ? chosen : known.FirstOrDefault();
      }
   }

   /// <summary>The tracks that are not heard.</summary>
   public IReadOnlyCollection<int> silent => SongView.silent_tracks(song?.tracks.Count ?? 0, solo, muted);

   /// <inheritdoc/>
   protected override IEnumerable<Panel> inner_panels => [bar, roll, lanes, wave];

   /// <inheritdoc/>
   public override void stop() => bar.stop();

   /// <inheritdoc/>
   public override void manifest_opened()
   {
      chosen = null;
      forget_song();
      bar.forget();
   }

   /// <summary>Shows a song.</summary>
   public void select(string key)
   {
      if (!listed.Contains(key))
      {
         filter = "";
      }

      chosen = key;
      refresh();
   }

   /// <inheritdoc/>
   protected override Node content()
   {
      string? key = current;
      read_song(key);
      return new Split(true,
         new Column(
            new TextField(null, filter, text =>
            {
               filter = text;
               refresh();
            }) { key = "filter", placeholder = "Filter songs", live = true },
            names("songs", listed, key, select),
            new Button("Export text form...", () => attempt(export))
            {
               tip = "Write the song's .cseq text form", enabled = song is not null,
            }) { width = LIST_WIDTH, weight = 1 },
         new Column(header(key), new Label(description(key)) { key = "info" },
                    new Scroll(track_table()) { height = TRACKS_HEIGHT }, new Embedded(bar) { key = "bar" },
                    new Tabs(tabs, shown_tab, tab =>
                    {
                       shown_tab = tab;
                       refresh();
                    }, shown_view()) { weight = 1 }) { weight = 4 });
   }

   private List<string> listed
   {
      get
      {
         string wanted = filter.Trim();
         return [.. AudioEntries.keys(document, "song")
                                .Where(k => k.Contains(wanted, StringComparison.OrdinalIgnoreCase))];
      }
   }

   private void forget_song()
   {
      made_for = null;
      song = null;
      player = null;
      muted.Clear();
      solo.Clear();
      show_heard(null);
      wave.show([]);
      command_track = 0;
   }

   private void read_song(string? key)
   {
      if (key is null)
      {
         forget_song();
         roll.show(null);
         return;
      }

      if (made_for == (key, document.revision))
      {
         return;
      }

      if (made_for?.key != key)
      {
         forget_song();
      }

      made_for = (key, document.revision);

      try
      {
         song = SongView.of(document, key);
         error = null;
      }
      catch (DocumentError e)
      {
         song = null;
         error = e.Message;
      }

      command_track = Math.Min(command_track, song?.tracks.Count ?? 0);
      roll.show(song);
      roll.mute(silent);
   }

   private Row header(string? key)
   {
      JsonObject entry = key is null ? [] : AudioEntries.entry(document, key);
      long priority = entry.integer("priority", 0);
      void set(string name, object? value)
      {
         put(entry.get(name), value, () => Songs.set_field(document, key!, name, value));
      }

      return new Row(
         Choice.of("Instruments", AudioEntries.keys(document, "instruments"), entry.text("instruments"),
                   name => set("instruments", name)) with { enabled = key is not null },
         number("Priority", priority, 0, AudioRules.MAX_PRIORITY, value => set("priority", (long)value)) with
         {
            enabled = key is not null,
         },
         new NumberField("Reverb", entry.get("reverb") as long?, 0, AudioRules.MAX_REVERB,
                         value => set("reverb", (long)value))
         {
            clear = () => set("reverb", null), placeholder = "leave as it is", enabled = key is not null,
         },
         Choice.of("Play on", players, player_of(key), name =>
         {
            player = name;
            refresh();
         }) with { tip = "The player the preview plays the song on (its track count and order)" }) { wraps = true };
   }

   private string? player_of(string? key)
   {
      return player is not null && players.Contains(player) ? player
         : key is null || players.Count == 0 ? null : PreviewSound.of_song(document, key).player;
   }

   private string description(string? key)
   {
      if (song is null)
      {
         return error ?? "No song";
      }

      JsonObject entry = AudioEntries.entry(document, key!);
      string form = file_fields.FirstOrDefault(entry.ContainsKey) ?? "?";
      string end = song.end_frame is int last
         ? string.Create(CultureInfo.InvariantCulture, $"ends on frame {last} ({SongView.seconds(last):F2} s)")
         : "loops (plays until stopped)";
      return $"{song.tracks.Count} tracks, {song.song.data.Length} bytes ({form} form), {song.length} ticks, {end}; " +
             $"{song.tempo.Count} tempo changes";
   }

   private Table track_table()
   {
      TableColumn[] columns =
      [
         new("Track"), new("Notes"), new("Programs"), new("End"), new("Mute", CellKind.Check),
         new("Solo", CellKind.Check),
      ];
      return new Table(columns, [.. (song?.tracks ?? []).Select(track => (IReadOnlyList<TableCell>)
      [
         new TableCell($"Track {track.index}") { background = hex(AudioColors.faint(AudioColors.of_track(track.index),
                                                                                    TRACK_STRENGTH)) },
         $"{track.notes.Count}", track.programs.Count > 0 ? string.Join(", ", track.programs) : "-", end_of(track),
         checked_cell(muted.Contains(track.index)), checked_cell(solo.Contains(track.index)),
      ])])
      {
         key = "tracks", commit = (row, column, text) =>
         {
            HashSet<int> tracks = column == MUTE_COLUMN ? muted : solo;
            _ = text == "true" ? tracks.Add(row) : tracks.Remove(row);
            roll.mute(silent);
            refresh();

            if (bar.last is not null)
            {
               say("Render again to hear the change");
            }
         },
      };
   }

   private const int TRACK_STRENGTH = 150;

   private static string hex((byte r, byte g, byte b) color) => $"#{color.r:x2}{color.g:x2}{color.b:x2}";

   private static TableCell checked_cell(bool on) => new(on ? "true" : "false");

   private static string end_of(TrackView track)
   {
      return track.error ?? (track.end_tick is long end ? $"end {end}"
         : track.loop_tick is long loop ? $"loops at {loop}" : "runs on");
   }

   private Node shown_view()
   {
      return shown_tab switch
      {
         COMMANDS => command_view(),
         TEMPO => new Scroll(tempo_table()) { weight = 1 },
         STATE => state_view(),
         OUTPUT => new Embedded(wave) { key = "wave", weight = 1 },
         _ => new Embedded(roll) { key = "roll", weight = 1 },
      };
   }

   private Column command_view()
   {
      List<string> choices = ["All tracks (text form)",
                              .. (song?.tracks ?? []).Select(t => $"Track {t.index} (commands with ticks)")];
      string text = song is null ? ""
         : command_track == 0 ? SongDecoder.disassemble(song.song.data, song.song.tracks)
         : string.Join('\n', song.listing(command_track - 1));
      return new Column(new Choice(null, choices, command_track, index =>
      {
         command_track = index;
         refresh();
      }) { key = "command track" }, report("commands", text)) { weight = 1 };
   }

   private Table tempo_table()
   {
      string text(double value) => value.ToString("F2", CultureInfo.InvariantCulture);
      return new Table([new("Tick"), new("Frame"), new("Seconds"), new("Track"), new("TEMPO")],
                       [.. (song?.tempo ?? []).Select(change => (IReadOnlyList<TableCell>)
      [
         $"{change.tick}", $"{song!.frame_of(change.tick)}", text(SongView.seconds(song.frame_of(change.tick))),
         $"{change.track}", $"{change.tempo}",
      ])]) { key = "tempo" };
   }

   private Split state_view()
   {
      SoundFrame? now = frame >= 0 ? heard?.frames.ElementAtOrDefault(frame) : null;
      List<ChannelState> channels = [.. (now?.channels ?? []).Where(c => c.track != 0)];
      string label = now is null ? "Click a frame"
         : $"Frame {now.frame}: {channels.Count(c => c.is_on)} channels sounding, " +
           $"{heard!.tracks_running(frame)} tracks running";
      return new Split(false, new Embedded(lanes) { key = "lanes", weight = 2 },
                       new Column(new Label(label) { key = "frame" },
                                  new Scroll(channel_table(channels)) { weight = 1 }) { weight = 1 }) { weight = 1 };
   }

   private Table channel_table(IEnumerable<ChannelState> channels)
   {
      List<string> names = players;
      TableColumn[] columns =
      [
         new("Channel"), new("Player"), new("Track"), new("Key"), new("Velocity"), new("Priority"), new("Envelope"),
         new("Status"),
      ];
      return new Table(columns, [.. channels.Select(channel =>
      {
         (int owner, int track) = heard!.owners[channel.track - 1];
         string name = owner < names.Count ? names[owner] : "clip";
         return (IReadOnlyList<TableCell>)
         [
            $"{channel.index}", name, $"{track}", SongFormat.key_name(channel.key), $"{channel.velocity}",
            $"{channel.priority}", $"{channel.level}",
            $"{(channel.is_on ? "on" : "idle")} (0x{channel.status:x2})",
         ];
      })]) { key = "channels" };
   }

   private async Task export()
   {
      if (song is not SongView view || current is not string key)
      {
         return;
      }

      FileQuestion question = new("Export text form", ".cseq") { name = key[(key.IndexOf(':') + 1)..] + ".cseq" };

      if (await host.save_file(question) is string path)
      {
         File.WriteAllText(path, SongDecoder.disassemble(view.song.data, view.song.tracks));
         say($"Wrote {path}");
      }
   }

   private void render()
   {
      if (current is not string key)
      {
         return;
      }

      try
      {
         PreviewManifest preview = PreviewManifest.of(
            document, [PreviewSound.of_song(document, key, player_of(key), silent)]);
         RenderOptions options = bar.options;
         bar.start(key, () => Listening.play(preview, options), made =>
         {
            // Another song may be shown by now.
            if (current == key)
            {
               show_render(made);
            }
         });
      }
      catch (DocumentError e)
      {
         bar.tell(e.Message);
      }
   }

   private void show_render(SoundRender done)
   {
      wave.show([.. done.peaks(WAVE_PARTS).SelectMany(p => (int[])[p.low, p.high])], short.MaxValue);
      show_heard(done);
      refresh();
   }

   private void show_heard(SoundRender? given)
   {
      heard = given;
      frame = -1;
      lanes.show(given, given is null ? 0 : Math.Max(0, players.IndexOf(player_of(current) ?? "")));
   }

   private void advance(double seconds)
   {
      if (seconds < 0 || heard is null || song is null)
      {
         roll.mark(-1);
         wave.mark(-1);
         return;
      }

      int now = heard.frame_at(seconds);
      int song_frame = now - (SongView.FIRST_RENDER_FRAME - 1);
      roll.mark(song_frame >= 1 ? song.tick_at(song_frame) : -1);
      wave.mark(seconds / heard.seconds);
      lanes.mark(now - 1);
   }

   private void pick_tick(int tick)
   {
      roll.mark(tick);

      if (song is not null && heard is not null)
      {
         show_frame(Math.Min(song.frame_of(tick) + SongView.FIRST_RENDER_FRAME - 2, heard.frames.Count - 1));
      }
   }

   private void show_frame(int position)
   {
      frame = position;
      lanes.mark(position);
      refresh();
   }
}
