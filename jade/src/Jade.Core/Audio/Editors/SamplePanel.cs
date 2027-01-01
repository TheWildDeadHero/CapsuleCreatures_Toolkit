using System.Globalization;
using Jade.Core.Audio.Playback;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Audio.Editors;

/// <summary>Shows the samples, plays them and imports sound files.</summary>
public sealed class SamplePanel : AudioPanel
{
   private const double PITCH_SCALE = 1024;
   private const int SHOWN_USERS = 4;
   private const int FARTHEST_LOOKAHEAD = 8;
   private const double WIDEST_TUNE = 1200;

   private readonly WavePicture wave = new();
   private string? chosen;
   private (string key, int revision)? drawn_for;
   private int play_key = AudioRules.DEFAULT_KEY;
   private string wav_path = "";
   private string name = "";
   private string format = ConvertedSample.PLAIN;
   private int lookahead = 1;
   private bool pads = true;
   private int loop_start;
   private bool uses_loop;
   private int length = 1;
   private bool uses_length;
   private int key = AudioRules.DEFAULT_KEY;
   private bool uses_key;
   private double tune;
   private bool uses_tune;
   private bool replaces;

   /// <summary>Makes the panel.</summary>
   public SamplePanel(AudioPage page) : base(page)
   {
      bar = new RenderBar("sample", play) { action = "Render note" };
   }

   /// <inheritdoc/>
   public override string id => "audio_samples";

   /// <inheritdoc/>
   public override string title => "Samples";

   /// <summary>Renders and plays the sample.</summary>
   public RenderBar bar { get; }

   /// <summary>What the import said last.</summary>
   public string message { get; private set; } = "Convert to preview the sample before it is added";

   /// <summary>The chosen sample, or null.</summary>
   public string? current
   {
      get
      {
         List<string> known = AudioEntries.keys(document, "sample");
         return chosen is not null && known.Contains(chosen) ? chosen : known.FirstOrDefault();
      }
   }

   /// <inheritdoc/>
   protected override IEnumerable<Panel> inner_panels => [bar, wave];

   /// <inheritdoc/>
   public override void stop() => bar.stop();

   /// <inheritdoc/>
   public override void manifest_opened()
   {
      bar.forget();
      drawn_for = null;
   }

   /// <summary>Shows a sample.</summary>
   public void select(string sample)
   {
      chosen = sample;
      drawn_for = null;
      refresh();
   }

   /// <inheritdoc/>
   protected override Node content()
   {
      string? sample = current;
      JsonObject entry = sample is null ? [] : AudioEntries.entry(document, sample);
      draw(sample, entry);
      return new Split(true,
         new Column(new Label("Samples", TextStyle.Heading),
                    names("samples", AudioEntries.keys(document, "sample"), sample, select))
         { width = LIST_WIDTH, weight = 1 },
         new Column(new Label(description(sample, entry)) { key = "info" }, fields(sample, entry),
                    new Embedded(wave) { key = "wave", weight = 1 }, new Embedded(bar) { key = "bar" },
                    new Group("Import a WAV", import_form())) { weight = 4 });
   }

   private Row fields(string? sample, JsonObject entry)
   {
      bool has_sample = sample is not null;
      void set(string field, object value)
      {
         put(entry.get(field), value, () => Samples.set_field(document, sample!, field, value));
      }

      return new Row(
         number("Pitch", entry.integer("pitch", 0), 0, int.MaxValue, value => set("pitch", (long)value)) with
         {
            tip = "The playback rate in Hz x 1024 at key 60 (the base key)", enabled = has_sample,
         },
         new Check("Loop", PythonValues.is_true(entry.get("loop")), on => set("loop", on)) { enabled = has_sample },
         number("Loop start", entry.integer("loop_start", 0), 0, int.MaxValue,
                value => set("loop_start", (long)value)) with { enabled = has_sample },
         number("Length", Math.Max(entry.integer("length", 1), 1), 1, int.MaxValue,
                value => set("length", (long)value)) with { key = "length", enabled = has_sample },
         number("Play key", play_key, 0, SongFormat.MAX_KEY, value => change(() => play_key = value)) with
         {
            tip = "The key Play plays (60: the sample's own rate)",
         }) { wraps = true };
   }

   private string description(string? sample, JsonObject entry)
   {
      if (sample is null)
      {
         return "No sample";
      }

      List<string> users = AudioEntries.references(document, sample);
      string file = entry.text("data") ?? "";
      string imported = document.pending_files.ContainsKey(file) ? " (imported, saved with the manifest)" : "";
      string shown = users.Count > 0 ? $" ({string.Join(", ", users.Take(SHOWN_USERS))}...)" : "";
      return $"{sample}: {entry.text("format") ?? ConvertedSample.PLAIN}, {rate(entry.integer("pitch", 0))}, " +
             $"{PythonValues.text_of(entry.get("length"))} samples, data {file}{imported}; used by {users.Count} voices" +
             shown;
   }

   private static string rate(double pitch)
   {
      return string.Create(CultureInfo.InvariantCulture,
                           $"{pitch / PITCH_SCALE:F1} Hz at key {AudioRules.DEFAULT_KEY}");
   }

   private void draw(string? sample, JsonObject entry)
   {
      if (sample is null)
      {
         wave.show([]);
         return;
      }

      if (drawn_for == (sample, document.revision))
      {
         return;
      }

      drawn_for = (sample, document.revision);

      try
      {
         wave.show(Samples.levels(document, sample),
                   loop_start: PythonValues.is_true(entry.get("loop")) ? (int)entry.integer("loop_start", 0) : null);
      }
      catch (DocumentError e)
      {
         wave.empty_text = e.Message;
         wave.show([]);
      }
   }

   private void play()
   {
      if (current is not string sample)
      {
         return;
      }

      JsonObject voice = new()
      {
         ["kind"] = "sample", ["sample"] = sample, ["key"] = (long)AudioRules.DEFAULT_KEY,
         ["attack"] = (long)byte.MaxValue, ["decay"] = 0L, ["sustain"] = (long)byte.MaxValue, ["release"] = 0L,
      };

      try
      {
         (PreviewSound sound, JsonObject own) = PreviewSound.of_note(document, voice, play_key,
                                                                              PreviewSound.NOTE_TICKS);
         PreviewManifest preview = PreviewManifest.of(document, [sound], own);
         RenderOptions options = bar.options;
         bar.start(sample, () => Listening.play(preview, options));
      }
      catch (DocumentError e)
      {
         bar.tell(e.Message);
      }
   }

   // -- the import ---------------------------------------------------------------------------------------------

   private Column import_form()
   {
      return new Column(
         new Row(new TextField("WAV", wav_path, text => change(() => wav_path = text.Trim()))
                 {
                    placeholder = "a WAV file (PCM 8/16/24/32-bit or float, mono)", live = true, weight = 1,
                 }, new Button("Browse...", () => attempt(browse))),
         new Row(new TextField("Name", name, text => change(() => name = text.Trim()))
                 {
                    placeholder = "sample name", live = true,
                 },
                 Choice.of("Format", AudioRules.SAMPLE_FORMATS, format, value => change(() => format = value)),
                 number("Lookahead", lookahead, 1, FARTHEST_LOOKAHEAD, value => change(() => lookahead = value)),
                 new Check("Whole DPCM blocks", pads, on => change(() => pads = on)),
                 new Check("Replace a sample of that name", replaces, on => change(() => replaces = on)))
         { wraps = true },
         new Row(new Check("Loop from", uses_loop, on => change(() => uses_loop = on)),
                 number(null, loop_start, 0, int.MaxValue, value => change(() => loop_start = value)) with
                 {
                    key = "import loop",
                 },
                 new Check("Length", uses_length, on => change(() => uses_length = on)) { key = "use length" },
                 number(null, length, 1, int.MaxValue, value => change(() => length = value)) with
                 {
                    key = "import length",
                 },
                 new Check("Base key", uses_key, on => change(() => uses_key = on)),
                 number(null, key, 0, SongFormat.MAX_KEY, value => change(() => key = value)) with
                 {
                    key = "import key",
                 },
                 new Check("Tune", uses_tune, on => change(() => uses_tune = on)),
                 new NumberField(null, tune, -WIDEST_TUNE, WIDEST_TUNE, value => change(() => tune = value))
                 {
                    key = "import tune", decimals = 1, tip = "Cents: hundredths of a key",
                 }) { wraps = true },
         new Row(new Button("Convert", convert) { tip = "Convert the WAV and show it (nothing changes)" },
                 new Button("Import", import) { tip = "Add the sample to the manifest" },
                 new Label(message) { key = "import status", weight = 1 }));
   }

   private void change(Action set)
   {
      set();
      refresh();
   }

   private void tell(string text)
   {
      message = text;
      refresh();
   }

   private async Task browse()
   {
      if (await host.open_file(new FileQuestion("Import a WAV", ".wav")) is string found)
      {
         wav_path = found;
         name = name.Length > 0 ? name : Path.GetFileNameWithoutExtension(found);
      }
   }

   private WavOptions options
   {
      get
      {
         return new WavOptions
         {
            format = format, lookahead = lookahead, pad = pads, loop_start = uses_loop ? loop_start : null,
            length = uses_length ? length : null, key = uses_key ? key : null, tune_cents = uses_tune ? tune : null,
         };
      }
   }

   private void convert()
   {
      if (wav_path.Length == 0)
      {
         tell("Choose a WAV first");
         return;
      }

      try
      {
         ConvertedSample made = Samples.convert_wav(wav_path, options);
         wave.show(Samples.levels(made), loop_start: made.loop ? (int)made.loop_start : null);
         tell($"{made.format}, {rate(made.pitch)}, {made.length} samples, {made.data.Length} data bytes, " +
              (made.loop ? $"loop from {made.loop_start}" : "one-shot"));
      }
      catch (Exception e) when (e is DocumentError or ManifestError or IOException or UnauthorizedAccessException)
      {
         tell(e.Message);
      }
   }

   private void import()
   {
      if (wav_path.Length == 0 || name.Length == 0)
      {
         tell("Choose a WAV and a name first");
         return;
      }

      attempt(() =>
      {
         Samples.import_wav(document, wav_path, name, options, replaces);
         string added = AudioEntries.full_key(name, "sample");
         select(added);
         message = $"Added {added} (its data is written when the manifest is saved)";
      });
   }
}
