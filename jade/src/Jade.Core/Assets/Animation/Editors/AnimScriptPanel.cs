using System.Numerics;
using Jade.Core.Assets.Editors;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Animation;
using Jade.Core.Documents;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Animation.Editors;

/// <summary>Shows a bank of animation scripts and runs a script frame by frame.</summary>
public sealed class AnimScriptPanel : AssetPanel
{
   private const int MOST_FRAMES = 10000;
   private const int LEFT_WEIGHT = 2;
   private const int MIDDLE_WEIGHT = 5;
   private const int RIGHT_WEIGHT = 3;
   private const int FRAMES_COLUMN = 2;
   private const string NEXT_MARK = "\u25b6 ";
   private const string RAN_COLOR = "#ffeca0";

   private static readonly TableColumn[] listing_columns =
      [new("Label"), new("Address"), new("Command"), new("Operands"), new("Lane")];

   private static readonly TableColumn[] life_columns =
   [
      new("Symbol"), new("Kind"), new("Frames", CellKind.Text), new("From argument", CellKind.Text),
      new("Offset", CellKind.Text),
   ];

   private readonly Dictionary<string, AnimLifetime> lifetimes = [];
   private readonly FrameBar bar;
   private bool is_started;
   private string? path;
   private AnimBank? bank;
   private List<AnimCommand> commands = [];
   private List<string> problems = [];
   private int script;
   private int default_life = AnimLifetime.DEFAULT;
   private int sound_frames;
   private int most_frames = AnimRunOptions.DEFAULT_FRAMES;
   private AnimRun? run;
   private AnimTimeline? timeline;

   /// <summary>Makes the panel.</summary>
   public AnimScriptPanel(AssetsPage page) : base(page)
   {
      bar = new FrameBar(this, refresh);
   }

   /// <inheritdoc/>
   public override string id => "anim_script";

   /// <inheritdoc/>
   public override string title => "Anim scripts";

   /// <inheritdoc/>
   public override void stop() => bar.stop();

   /// <summary>Opens a bank or the text of one.</summary>
   /// <returns>Whether it could be read.</returns>
   public bool open_bank(string file)
   {
      try
      {
         AnimBank read = AnimScripts.load(file);
         commands = read.commands();
         (path, bank, problems, script) = (file, read, read.problems(), 0);
      }
      catch (ManifestError e)
      {
         say($"Open bank: {e.Message}");
         return false;
      }

      lifetimes.Clear();
      start();
      return true;
   }

   /// <inheritdoc/>
   public override void documents_changed()
   {
      if (!is_started && page.session is not null)
      {
         is_started = true;
         open_sample(false);
      }

      refresh();
   }

   /// <inheritdoc/>
   protected override Node content()
   {
      return new Split(true, bank_view(), middle_view(), state_view());
   }

   // -- the view ----------------------------------------------------------------------------------------------------

   private Column bank_view()
   {
      List<ListEntry> scripts = (bank?.scripts ?? []).Select((s, i) => new ListEntry(
         $"{i}", $"{(s.name.Length > 0 ? s.name : "(unnamed)")}  @{AnimScripts.address_text((uint)s.address)}")).ToList();
      return new Column(
         new Label(path is null ? "No bank" : Path.GetFileName(path)) { key = "bank", tip = path },
         new Row(
            new Button("Open bank...", () => attempt(ask_bank)) { tip = "A .canim text or a bank file" },
            new Button("Sample", () => open_sample(true))
            {
               tip = "The engine sandbox's script (apps/sandbox_anim/data/shapes.canim: simple shapes)",
            }) { wraps = true },
         new EntryList(scripts, bank is null ? null : $"{script}", chosen =>
         {
            script = int.Parse(chosen);
            start();
         }) { key = "scripts", weight = 1 },
         new Label(bank is null ? "" : problems.Count > 0 ? string.Join('\n', problems)
                      : "The engine's check finds no problem.", style_of(problems.Count > 0)) { key = "problems" })
      {
         weight = LEFT_WEIGHT,
      };
   }

   private Column middle_view()
   {
      AnimState? state = run?.states[bar.frame];
      HashSet<int> ran = state?.ran.ToHashSet() ?? [];
      ILookup<int, string> names = (bank?.scripts ?? []).ToLookup(s => s.address, s => s.name);
      int next = state is { is_active: true } ? commands.FindIndex(c => c.address == state.pc) : -1;
      List<IReadOnlyList<TableCell>> rows = commands.Select((command, i) =>
      {
         string[] texts =
         [
            (i == next ? NEXT_MARK : "") + string.Join(", ", names[command.address]),
            AnimScripts.address_text(command.address), command.name, AnimScripts.text_of(bank!, command),
            AnimScripts.lane_of(command),
         ];
         return (IReadOnlyList<TableCell>)texts.Select(text => new TableCell(text)
         {
            background = ran.Contains(command.address) ? RAN_COLOR : null,
         }).ToList();
      }).ToList();
      return new Column(
         bar.view(),
         new Split(false, new Table(listing_columns, rows) { key = "listing", weight = 1, selected_row = next },
                   timeline is null ? new Label("") { weight = 1 }
                      : new Scroll(timeline.view(bar.frame, bar.go_to)) { weight = 1 }) { weight = 1 })
      {
         weight = MIDDLE_WEIGHT,
      };
   }

   private Column state_view()
   {
      return new Column(
         new Column(state_lines().Select(line => (Node?)new Label($"{line.title}: {line.text}") { key = line.title })
                                 .ToList()),
         new Label("How long visuals live (the game's code decides):"),
         new Table(life_columns, visual_symbols().Select(life_row).ToList()) { key = "lifetimes", weight = 1,
                                                                              commit = set_life },
         setting("Default lifetime", default_life, 1, "Frames a visual lives when its row says nothing",
                 value => default_life = value),
         setting("Sound plays (frames)", sound_frames, 0, "The game's sound_busy hook: frames a sound plays",
                 value => sound_frames = value),
         setting("Frame limit", most_frames, 1, "Frames run at most", value => most_frames = value))
      {
         weight = RIGHT_WEIGHT,
      };
   }

   private IEnumerable<(string title, string text)> state_lines()
   {
      const string NOTHING = "-";
      AnimState? state = run?.states[bar.frame];
      string list(IEnumerable<string>? texts, string none)
      {
         return texts is null ? NOTHING : string.Join(", ", texts) is { Length: > 0 } text ? text : none;
      }

      return
      [
         ("Mode", state is null ? NOTHING : !state.is_active ? "stopped" : state.is_waiting ? "wait mode" : "run mode"),
         ("Next command", state is null ? NOTHING : AnimScripts.address_text((uint)state.pc)),
         ("Frames to wait", state is null ? NOTHING : $"{state.frames_to_wait}"),
         ("Visuals / sound tasks", state is null ? NOTHING : $"{state.visuals} / {state.sounds}"),
         ("Arguments", list(state?.args.Select(a => $"{a}"), NOTHING)),
         ("Call stack", list(state?.stack.Select(a => AnimScripts.address_text(a)), "empty")),
         ("Alive", list(run?.alive_at(bar.frame).Select(v => v.name), "none")),
         ("Error", state is null ? NOTHING : state.error.Length > 0 ? state.error : "none"),
      ];
   }

   private NumberField setting(string label, int value, int lowest, string tip, Action<int> set)
   {
      return new NumberField(label, value, lowest, MOST_FRAMES, number =>
      {
         set((int)number);
         start();
      }) { tip = tip };
   }

   private List<AnimSymbol> visual_symbols()
   {
      return (bank?.symbols ?? []).Where(symbol => symbol.kind < AnimScripts.VISUAL_KINDS.Count).ToList();
   }

   private IReadOnlyList<TableCell> life_row(AnimSymbol symbol)
   {
      AnimLifetime? life = lifetimes.GetValueOrDefault(symbol.name);
      return
      [
         symbol.name, AnimScripts.VISUAL_KINDS[symbol.kind], life is { from_arg: null } ? $"{life.frames}" : "",
         $"{life?.from_arg}", life is not null && life.offset != 0 ? $"{life.offset}" : "",
      ];
   }

   // -- the bank ----------------------------------------------------------------------------------------------------

   private async Task ask_bank()
   {
      if (await host.open_file(new FileQuestion("Open animation bank", ".canim", ".canm", ".bin")) is string file)
      {
         open_bank(file);
      }
   }

   private void open_sample(bool is_asked)
   {
      string sample;

      try
      {
         sample = AnimScripts.sample;
      }
      catch (DocumentError e)
      {
         // Without the engine the panel waits for a bank.
         if (is_asked)
         {
            say($"Open bank: {e.Message}");
         }

         return;
      }

      if (open_bank(sample))
      {
         foreach ((string name, AnimLifetime life) in AnimScripts.SAMPLE_LIFETIMES)
         {
            lifetimes[name] = life;
         }

         start();
      }
   }

   private void set_life(int row, int column, string text)
   {
      AnimSymbol symbol = visual_symbols()[row];
      List<string> cells = life_row(symbol).Select(cell => cell.text).ToList();
      cells[column] = text;

      try
      {
         int?[] values = cells[FRAMES_COLUMN..].Select(
            cell => string.IsNullOrWhiteSpace(cell) ? (int?)null : small(PythonValues.whole(cell))).ToArray();
         set_lifetime(symbol.name, values[0], values[1], values[^1]);
      }
      catch (ManifestError e)
      {
         refresh();
         say($"Lifetime of {symbol.name}: {e.Message}");
      }
   }

   private void set_lifetime(string name, int? frames, int? argument, int? offset)
   {
      if (argument is < 0 or >= AnimBank.MAX_ARGUMENTS)
      {
         throw new ManifestError($"argument {argument} is outside 0 to {AnimBank.MAX_ARGUMENTS - 1}");
      }

      if (frames is null && argument is null)
      {
         lifetimes.Remove(name);
      }
      else
      {
         lifetimes[name] = new AnimLifetime(frames is null or 0 ? AnimLifetime.DEFAULT : frames.Value, argument,
                                            offset ?? 0);
      }

      start();
   }

   private static int small(BigInteger value) =>
      (int)BigInteger.Min(BigInteger.Max(value, short.MinValue), MOST_FRAMES);

   // -- the run -----------------------------------------------------------------------------------------------------

   /// <summary>Runs the script again, from its first frame.</summary>
   private void start()
   {
      if (bank is null)
      {
         refresh();
         return;
      }

      run = AnimRun.of(bank, script, new AnimRunOptions
      {
         lifetimes = lifetimes, default_lifetime = new AnimLifetime(default_life), sound_frames = sound_frames,
         most_frames = most_frames,
      });
      timeline = new AnimTimeline(run);
      AnimState last = run.states[^1];
      string name = bank.scripts.Count > 0 ? bank.scripts[script].name : "script";
      bar.set_range(0, run.states.Count - 1);
      bar.go_to(0);
      refresh();
      say(last.error.Length == 0 ? $"{name} ends on frame {last.frame}"
             : $"{name} stops on frame {last.frame}: {last.error}");
   }
}
