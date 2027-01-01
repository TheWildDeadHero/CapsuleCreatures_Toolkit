using Jade.Core.Audio.Playback;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Audio;
using Jade.Core.Compilers.Audio.Midi;
using Jade.Core.Documents;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Audio.Editors;

/// <summary>Converts a MIDI file, shows and plays the result, and adds it to the manifest.</summary>
public sealed class MidiPanel : AudioPanel
{
   private const string NO_ENTRY = "(no song table entry)";
   private const int USUAL_VOLUME = 127;
   private const string REPORT = "report";
   private const string COMMANDS = "commands";
   private const string TIMELINE = "timeline";
   private static readonly string[] clock_choices = ["24", "48"];

   private static readonly Tab[] tabs =
      [new(REPORT, "Report"), new(COMMANDS, "Commands"), new(TIMELINE, "Timeline")];

   private readonly NoteRoll roll = new();
   private string path = "";
   private string name = "";
   private string options = "";
   private string? written_for;
   private string? instruments;
   private int volume = USUAL_VOLUME;
   private int priority;
   private int? reverb;
   private int clocks;
   private bool is_exact;
   private bool is_compressed = true;
   private string form = Songs.FORMS[0];
   private string player = NO_ENTRY;
   private string sound_name = "";
   private bool replaces;
   private MidiSong? song;
   private SongView? view_of_song;
   private string report_text = "";
   private string shown_tab = REPORT;

   /// <summary>Makes the panel.</summary>
   public MidiPanel(AudioPage page) : base(page)
   {
      bar = new RenderBar("midi", preview) { tick = advance };
   }

   /// <inheritdoc/>
   public override string id => "audio_midi";

   /// <inheritdoc/>
   public override string title => "MIDI import";

   /// <summary>Renders and plays the converted song.</summary>
   public RenderBar bar { get; }

   /// <summary>What happened last.</summary>
   public string message { get; private set; } = "Choose a MIDI file and convert it";

   /// <inheritdoc/>
   protected override IEnumerable<Panel> inner_panels => [bar, roll];

   /// <inheritdoc/>
   public override void stop() => bar.stop();

   /// <inheritdoc/>
   public override void manifest_opened()
   {
      bar.forget();
      written_for = null;
   }

   /// <inheritdoc/>
   protected override Node content()
   {
      List<string> sets = AudioEntries.keys(document, "instruments");
      instruments = instruments is not null && sets.Contains(instruments) ? instruments : sets.FirstOrDefault();

      // The set can change with the manifest; what was typed stays otherwise.
      if (written_for is null || written_for != instruments)
      {
         write_options();
      }

      return new Column(
         new Row(new TextField("MIDI", path, text => change(() => path = text.Trim()))
                 {
                    placeholder = "a MIDI file (format 0 or 1)", weight = 1, live = true,
                 }, new Button("Browse...", () => attempt(browse))),
         new Row(new TextField("Name", name, text => change(() => name = text.Trim()))
                 {
                    placeholder = "song name", live = true,
                 },
                 Choice.of("Instruments", sets, instruments, chosen => option(() => instruments = chosen)),
                 number("Volume", volume, 0, byte.MaxValue, value => option(() => volume = value)),
                 number("Priority", priority, 0, AudioRules.MAX_PRIORITY, value => option(() => priority = value)),
                 new NumberField("Reverb", reverb, 0, AudioRules.MAX_REVERB, value => option(() => reverb = (int)value))
                 {
                    clear = () => option(() => reverb = null), placeholder = "none",
                 },
                 new Choice("Clocks per beat", clock_choices, clocks, index => option(() => clocks = index)))
         { wraps = true },
         new Row(new Check("Exact gate (-E)", is_exact, on => option(() => is_exact = on)),
                 new Check("Compress (patterns, running status)", is_compressed,
                           on => option(() => is_compressed = on))),
         new TextField("Options", options, text => change(() => options = text))
         {
            live = true, tip = "One conversion config line: -V volume, -G instrument set, -P priority, -R reverb, " +
                               "-X 48 clocks per beat, -E exact gate times, -N no compression",
         },
         new Row(Choice.of("Form", Songs.FORMS, form, chosen => change(() => form = chosen)) with
                 {
                    tip = "midi: the MIDI file and its options (the build converts it); compiled: the converted bytes",
                 },
                 Choice.of("Add to", [NO_ENTRY, .. players], player, chosen => change(() => player = chosen)),
                 new TextField("Sound", sound_name, text => change(() => sound_name = text.Trim()))
                 {
                    placeholder = "optional sound:NAME", live = true,
                 },
                 new Check("Replace a song of that name", replaces, on => change(() => replaces = on)))
         { wraps = true },
         new Row(new Button("Convert", () => _ = convert()) { tip = "Convert and report (nothing changes)" },
                 new Button("Import", import) { tip = "Add the song to the manifest" },
                 new Label(message) { key = "midi status", weight = 1 }),
         new Embedded(bar) { key = "bar" },
         new Tabs(tabs, shown_tab, tab => change(() => shown_tab = tab), shown_view()) { weight = 1 });
   }

   private Node shown_view()
   {
      return shown_tab switch
      {
         COMMANDS => report("commands", song is null ? "" : MidiReport.listing(song)),
         TIMELINE => new Embedded(roll) { key = "roll", weight = 1 },
         _ => report("report", report_text),
      };
   }

   private void change(Action set)
   {
      set();
      refresh();
   }

   private void option(Action set)
   {
      set();
      write_options();
      refresh();
   }

   private void write_options()
   {
      written_for = instruments;
      List<string> words = [$"-V{volume:D3}"];

      if (instruments is not null)
      {
         words.Add($"-G{instruments[(instruments.IndexOf(':') + 1)..]}");
      }

      words.Add($"-P{priority}");

      if (reverb is not null)
      {
         words.Add($"-R{reverb}");
      }

      words.AddRange(new[] { (clocks == 1, "-X"), (is_exact, "-E"), (!is_compressed, "-N") }
                     .Where(o => o.Item1).Select(o => o.Item2));
      options = string.Join(' ', words);
   }

   private async Task browse()
   {
      if (await host.open_file(new FileQuestion("Import a MIDI file", ".mid", ".midi")) is string found)
      {
         path = found;
         name = name.Length > 0 ? name : Path.GetFileNameWithoutExtension(found);
      }
   }

   private bool convert()
   {
      if (path.Length == 0)
      {
         tell("Choose a MIDI file first");
         return false;
      }

      try
      {
         byte[] data = File.ReadAllBytes(path);
         MidiOptions chosen = Songs.options(options);
         song = Songs.convert_midi(data, chosen, name.Length > 0 ? name : Path.GetFileNameWithoutExtension(path));
         view_of_song = SongView.of(song.song);
         List<string> lines = MidiReport.of(song).lines();
         report_text = string.Join('\n', [.. lines, "", $"options: {chosen.text()}"]);
         roll.show(view_of_song);
         tell(lines[0]);
         return true;
      }
      catch (Exception e) when (e is DocumentError or ManifestError or IOException or UnauthorizedAccessException)
      {
         song = null;
         view_of_song = null;
         report_text = e.Message;
         roll.show(null);
         tell(e.Message);
         return false;
      }
   }

   private void tell(string text)
   {
      message = text;
      refresh();
   }

   private void preview()
   {
      if (song is null && !convert())
      {
         return;
      }

      MidiSong converted = song!;

      if (!AudioEntries.keys(document, "instruments").Contains(converted.options.instruments))
      {
         bar.tell($"{converted.options.instruments} is not in the manifest: choose its instrument set");
         return;
      }

      try
      {
         string used = players.Contains(player) ? player : players.FirstOrDefault() ?? "";
         PreviewSound sound = new($"song:{converted.name}", used)
         {
            code = converted.song, instruments = converted.options.instruments,
            priority = (long)converted.options.priority,
         };
         PreviewManifest made = PreviewManifest.of(document, [sound]);
         RenderOptions chosen = bar.options;
         bar.start(sound.song!, () => Listening.play(made, chosen));
      }
      catch (DocumentError e)
      {
         bar.tell(e.Message);
      }
   }

   private void advance(double seconds)
   {
      int frame = seconds < 0 || bar.last is null ? 0
         : bar.last.frame_at(seconds) - (SongView.FIRST_RENDER_FRAME - 1);
      roll.mark(frame >= 1 && view_of_song is not null ? view_of_song.tick_at(frame) : -1);
   }

   private void import()
   {
      if (path.Length == 0 || name.Length == 0)
      {
         tell("Choose a MIDI file and a name first");
         return;
      }

      attempt(() =>
      {
         string? target = player == NO_ENTRY ? null : player;
         (_, int? number) = Songs.import_midi(document, path, new MidiImport
         {
            name = name, options = options, form = form, player = target,
            sound = sound_name.Length > 0 ? sound_name : null, replace = replaces,
         });
         message = $"Added {AudioEntries.full_key(name, "song")} ({form} form)" +
                   (number is null ? "" : $" as sound {number} on {target}");
      });
   }
}
