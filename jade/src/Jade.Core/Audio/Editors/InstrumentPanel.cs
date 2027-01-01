using Jade.Core.Audio.Playback;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Audio.Editors;

/// <summary>Edits the instrument sets: their voices, key splits, drum sets and banks.</summary>
public sealed class InstrumentPanel : AudioPanel
{
   private const string VOICE = "voice";
   private const string SPLIT = "split";
   private const string DRUMS = "drums";
   private const string BANKS = "banks";
   private const int USUAL_HELD = 30;
   private const int LONGEST_HELD = 600;
   private static readonly string[] kinds_without_envelope = ["none", "split", "drums"];

   private static readonly Tab[] tabs =
      [new(VOICE, "Voice"), new(SPLIT, "Key split"), new(DRUMS, "Drum set"), new(BANKS, "Bank windows")];

   private string? chosen_set;
   private int chosen_index;
   private int? window_offset;
   private string new_name = "";
   private bool shows_padding;
   private string new_kind = AudioRules.VOICE_KINDS[0];
   private string shown_tab = VOICE;
   private int held = USUAL_HELD;
   private int play_key = AudioRules.DEFAULT_KEY;
   private (int first, int last)? keys;
   private int entry_value;

   /// <summary>Makes the panel.</summary>
   public InstrumentPanel(AudioPage page) : base(page)
   {
      bar = new RenderBar("instrument", play_note)
      {
         action = "Play note", plays_at_once = true, extra = () => number(null, play_key, 0, SongFormat.MAX_KEY, key =>
         {
            play_key = key;
            bar!.refresh();
         }) with { key = "play key", tip = "The key that is played" },
      };
   }

   /// <inheritdoc/>
   public override string id => "audio_instruments";

   /// <inheritdoc/>
   public override string title => "Instruments";

   /// <summary>Renders and plays a note.</summary>
   public RenderBar bar { get; }

   /// <summary>The chosen instrument set, or null.</summary>
   public string? current_set
   {
      get
      {
         List<string> known = AudioEntries.keys(document, "instruments");
         return chosen_set is not null && known.Contains(chosen_set) ? chosen_set : known.FirstOrDefault();
      }
   }

   /// <inheritdoc/>
   protected override IEnumerable<Panel> inner_panels => [bar];

   /// <inheritdoc/>
   public override void stop() => bar.stop();

   /// <inheritdoc/>
   public override void manifest_opened()
   {
      bar.forget();
      select(null, 0);
   }

   /// <summary>Shows a voice of a set.</summary>
   public void select(string? set, int index)
   {
      chosen_set = set;
      chosen_index = index;
      window_offset = null;
      choose_keys(null);
      refresh();
   }

   /// <inheritdoc/>
   protected override Node content()
   {
      string? set = current_set;
      List<WindowVoice> window = [.. window_of(set).Where(w => w.voice is not null || shows_padding)];

      if (window.Count > 0 && window.All(w => w.index != chosen_index))
      {
         chosen_index = window[0].index;
      }

      WindowVoice? current = window.Find(w => w.index == chosen_index);
      return new Split(true, set_column(set), window_column(set, window),
                       new Tabs(tabs, shown_tab, show_tab, shown_tab switch
                       {
                          SPLIT => split_view(current?.voice),
                          DRUMS => drum_view(current?.voice),
                          BANKS => bank_view(set),
                          _ => voice_view(set, current),
                       }) { weight = 2 });
   }

   // A set can name a bank that is not there: the page's list of problems says so.
   private List<WindowVoice> window_of(string? set)
   {
      return set is null || missing_bank(set) is not null ? [] : [.. Instruments.window(document, set)];
   }

   private string? missing_bank(string set)
   {
      JsonObject entry = AudioEntries.entry(document, set);
      string bank = entry.text("bank") ?? "";
      return entry.ContainsKey("voices") || AudioEntries.keys(document, "bank").Contains(bank) ? null : bank;
   }

   private void show_tab(string tab)
   {
      shown_tab = tab;
      refresh();
   }

   // -- the sets ------------------------------------------------------------------------------------------------

   private Column set_column(string? set)
   {
      JsonObject entry = set is null ? [] : AudioEntries.entry(document, set);
      string? bank = entry.ContainsKey("voices") ? null : entry.text("bank");
      long offset = entry.integer("offset", 0);
      string info = set is null ? "No instrument set"
         : missing_bank(set) is string missing ? $"no {missing} in the manifest"
         : bank is null ? $"{entry.array("voices")?.Count ?? 0} voices of its own"
         : $"Window of {bank} ({AudioEntries.entry(document, bank).array("voices")?.Count ?? 0} voices)";
      return new Column(
         new Label("Instrument sets", TextStyle.Heading),
         names("sets", AudioEntries.keys(document, "instruments"), set, name => select(name, chosen_index)),
         new Label(info) { key = "set info" },
         number("Window at", window_offset ?? (bank is null ? 0 : offset), 0, ushort.MaxValue, value =>
         {
            window_offset = value;
            put(offset, (long)value, () => Instruments.set_window_offset(document, set!, value));
         }) with { enabled = bank is not null, tip = "The window's first voice in its bank" },
         new TextField(null, new_name, text => new_name = text.Trim())
         {
            key = "new name", placeholder = "new name", live = true,
         },
         new Button("Add set (own voices)", () => add_set(null, 0)),
         new Button("Add window of this bank", () => add_window(bank, (int)(window_offset ?? offset)))
         {
            tip = "A new set reading the selected set's bank from the offset above",
         },
         new Button("Add bank", add_bank)) { width = LIST_WIDTH, weight = 1 };
   }

   private void add_window(string? bank, int offset)
   {
      bank ??= AudioEntries.keys(document, "bank").FirstOrDefault();

      if (bank is null && new_name.Length > 0)
      {
         say("There is no bank: add one first");
         return;
      }

      add_set(bank, offset);
   }

   private void add_set(string? bank, int offset)
   {
      if (new_name.Length == 0)
      {
         say("Type the new set's name first");
         return;
      }

      attempt(() =>
      {
         string key = Instruments.add_set(document, new_name, bank, offset);
         new_name = "";
         select(key, 0);
      });
   }

   private void add_bank()
   {
      if (new_name.Length == 0)
      {
         say("Type the new bank's name first");
         return;
      }

      attempt(() =>
      {
         Instruments.add_bank(document, new_name);
         new_name = "";
      });
   }

   // -- the voices of a set -------------------------------------------------------------------------------------

   private Column window_column(string? set, List<WindowVoice> window)
   {
      List<IReadOnlyList<TableCell>> rows = [.. window.Select(place =>
      {
         IEnumerable<string> shared = place.position < 0 ? []
            : Instruments.sets_reading(document, place.container, place.position).Where(k => k != set);
         string summary = VoiceFields.summary(place.voice);
         return (IReadOnlyList<TableCell>)
         [
            $"{place.index}", place.voice is null ? "-" : place.voice.text("kind") ?? "?",
            new TableCell(summary) { tip = summary }, string.Join(", ", shared),
         ];
      })];
      return new Column(
         new Scroll(new Table([new("Program"), new("Kind"), new("Voice"), new("Also in")], rows)
         {
            key = "window", selected_row = window.FindIndex(w => w.index == chosen_index),
            select = (row, _) =>
            {
               if (row >= 0 && row < window.Count && window[row].index != chosen_index)
               {
                  select(set, window[row].index);
               }
            },
         }) { weight = 1 },
         new Check("Show entries past the bank (none voices)", shows_padding, on =>
         {
            shows_padding = on;
            refresh();
         }),
         new Row(new Button("Append voice", append_voice)
                 {
                    tip = "Append a voice of this kind to the set's voices or its bank", enabled = set is not null,
                 },
                 Choice.of(null, AudioRules.VOICE_KINDS, new_kind, kind =>
                 {
                    new_kind = kind;
                    refresh();
                 }) with { key = "new kind" })) { weight = 2 };
   }

   private void append_voice()
   {
      attempt(() =>
      {
         JsonObject entry = AudioEntries.entry(document, current_set!);
         string container = entry.ContainsKey("voices") ? current_set! : entry.text("bank") ?? "";
         Instruments.append_voice(document, container, VoiceFields.create(document, new_kind));
      });
   }

   // -- the voice -----------------------------------------------------------------------------------------------

   private Scroll voice_view(string? set, WindowVoice? place)
   {
      if (set is null || place?.voice is not JsonObject voice)
      {
         return new Scroll(new Column(
            new Label(place is null ? "No voice selected" : "No voice: past the bank's end (a none voice)")
            {
               key = "voice info",
            }, new Embedded(bar) { key = "bar" }));
      }

      int index = place.index;
      string sharing = string.Join(", ", Instruments.sets_reading(document, place.container, place.position));
      List<Node?> fields = [.. VoiceFields.of(voice.text("kind") ?? "").Select(f => field(set, index, voice, f))];
      bool has_envelope = !kinds_without_envelope.Contains(voice.text("kind"));
      (List<int> levels, int highest) = has_envelope ? Envelopes.of(voice, held) : ([], 1);
      return new Scroll(new Column(
      [
         new Label($"Program {index} of {set}: {place.container} voice {place.position}; a change reaches {sharing}")
         {
            key = "voice info",
         },
         Choice.of("Kind", AudioRules.VOICE_KINDS, voice.text("kind"), kind => put(
            voice.text("kind"), kind,
            () => Instruments.set_voice(document, set, index, VoiceFields.create(document, kind, voice)))),
         .. fields, new Label("Envelope (level per frame; dashed: the note's end)"),
         AudioPictures.envelope(levels, highest, held),
         number("Frames held", held, 1, LONGEST_HELD, value =>
         {
            held = value;
            refresh();
         }), new Embedded(bar) { key = "bar" },
      ]));
   }

   private Node field(string set, int index, JsonObject voice, VoiceField wanted)
   {
      object? now = voice.get(wanted.name);
      string label = wanted.name.Replace('_', ' ');
      void commit(object? value)
      {
         put(now, value, () => Instruments.set_voice_field(document, set, index, wanted.name, value));
      }

      if (wanted.is_switch)
      {
         return new Check(label, PythonValues.is_true(now), on => commit(on));
      }

      if (wanted.names is string kind)
      {
         return Choice.of(label, AudioEntries.keys(document, kind), now as string, commit);
      }

      bool is_key = wanted.name == "key";
      return number(label, voice.integer(wanted.name, is_key ? AudioRules.DEFAULT_KEY : 0), 0, wanted.highest,
                    value => commit((long)value)) with
      {
         tip = is_key ? "The voice's base key (sampled: the key playing the sample at its rate; drums: the key the " +
                        "drum plays at)" : null,
      };
   }

   private void play_note()
   {
      if (current_set is not string set || Instruments.voice(document, set, chosen_index) is not JsonObject voice ||
          voice.text("kind") == "none")
      {
         bar.tell("Select a voice that plays");
         return;
      }

      try
      {
         (PreviewSound sound, JsonObject own) = PreviewSound.of_note(document, voice, play_key, held);
         PreviewManifest preview = PreviewManifest.of(document, [sound], own);
         RenderOptions options = bar.options;
         bar.start(sound.song!, () => Listening.play(preview, options));
      }
      catch (DocumentError e)
      {
         bar.tell(e.Message);
      }
   }

   // -- key splits ---------------------------------------------------------------------------------------------

   private Node split_view(JsonObject? voice)
   {
      const string HELP = "Select a split voice (a key split: a keymap picks a voice of a set per key)";

      if (voice?.text("kind") != SPLIT || voice.text("keymap") is not string keymap ||
          !AudioEntries.keys(document, "keymap").Contains(keymap))
      {
         return new Label(HELP) { key = "split info" };
      }

      JsonArray entries = AudioEntries.entry(document, keymap).array("entries") ?? [];
      List<int> values = [.. entries.Select(v => (int)(AudioRules.whole(v) ?? 0))];
      List<(int first, int last, int value, JsonObject? voice)> runs = Instruments.split_targets(document, voice);
      string key_name(int key) => SongFormat.key_name(key);
      void choose(int first, int last)
      {
         choose_keys((first, last), values.ElementAtOrDefault(first));
         refresh();
      }

      string range = keys is (int a, int b) ? $"Keys {key_name(a)}-{key_name(b)} ({a}-{b})"
         : "Click a key; shift-click another for a range";
      return new Split(false,
         new Column(
            new Label($"{keymap} picks a voice of {voice.text("instruments")} per key; it plays at the note's key")
            {
               key = "split info",
            },
            new Scroll(AudioPictures.keys(values, keys, choose)),
            new Row(new Label(range) { key = "range", weight = 1 },
                    number("Entry", entry_value, 0, byte.MaxValue, value =>
                    {
                       entry_value = value;
                       refresh();
                    }),
                    new Button("Set keys", () => set_keys(keymap))
                    {
                       tip = "Give the selected keys this entry of the split's instrument set",
                    })) { weight = 1 },
         new Scroll(new Table([new("Keys"), new("Entry"), new("Plays")],
                              [.. runs.Select(run => (IReadOnlyList<TableCell>)
         [
            $"{key_name(run.first)}-{key_name(run.last)}", $"{run.value}", VoiceFields.summary(run.voice),
         ])])
         {
            key = "split", selected_row = runs.FindIndex(run => keys == (run.first, run.last)),
            select = (row, _) =>
            {
               if (row >= 0 && row < runs.Count && keys != (runs[row].first, runs[row].last))
               {
                  choose(runs[row].first, runs[row].last);
               }
            },
         }) { weight = 1 });
   }

   private void choose_keys((int first, int last)? chosen, int value = 0)
   {
      keys = chosen;
      entry_value = value;
   }

   private void set_keys(string keymap)
   {
      if (keys is (int first, int last))
      {
         attempt(() => Instruments.set_keymap_range(document, keymap, first, last, entry_value));
      }
      else
      {
         say("Select keys on the strip first");
      }
   }

   // -- drum sets and banks ------------------------------------------------------------------------------------

   private Node drum_view(JsonObject? voice)
   {
      if (voice?.text("kind") != DRUMS || voice.text("instruments") is not string set ||
          !AudioEntries.keys(document, "instruments").Contains(set))
      {
         return new Label("Select a drum set voice (each key plays its own voice of the set, at that voice's key and pan)")
         {
            key = "drum info",
         };
      }

      List<WindowVoice> drums = [.. Instruments.window(document, set)
                                               .Where(w => w.voice is not null && w.voice.text("kind") != "none")];
      return new Column(
         new Label($"{set}: {drums.Count} keys play a voice (double-click one to edit it)") { key = "drum info" },
         new Scroll(new Table([new("Key"), new("Name"), new("Voice")], [.. drums.Select(d => (IReadOnlyList<TableCell>)
         [
            $"{d.index}", SongFormat.key_name(d.index), VoiceFields.summary(d.voice),
         ])])
         {
            key = "drums", activate = (row, _) =>
            {
               shows_padding = true;
               shown_tab = VOICE;
               select(set, drums[row].index);
            },
         }) { weight = 1 });
   }

   private Split bank_view(string? set)
   {
      List<BankWindows> banks = Instruments.bank_windows(document);
      List<string> lines = [.. banks.SelectMany(bank => Instruments.overlaps(bank).Select(
         o => $"{bank.key}: {o.first} and {o.second} share {o.shared} voices (a program past one set's voices reads " +
              "the other's)"))];
      return new Split(false, new Scroll(AudioPictures.banks(banks, set)) { weight = 2 },
                       report("overlaps", lines.Count > 0 ? string.Join('\n', lines) : "No windows overlap"));
   }
}
