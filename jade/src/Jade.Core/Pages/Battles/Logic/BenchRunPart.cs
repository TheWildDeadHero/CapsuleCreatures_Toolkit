using Jade.Core.Battles;
using Jade.Core.Battles.Bench;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>Runs bench scenarios and shows what happened.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class BenchRunPart(BenchPanel panel)
{
   private const int MOST_ROWS = 1000;
   private const string DRAWN = "#f6e39a";
   private const string GENERATOR_TIP = "default: the engine's generator; others: the ones the reference repo " +
                                        "declares (compat/generators.json)";

   private static readonly TimeSpan news_interval = TimeSpan.FromMilliseconds(200);
   private static readonly TimeSpan save_pause = TimeSpan.FromMilliseconds(250);

   private static readonly (string label, string[] kinds)[] filters =
   [
      ("Transcript", [BenchRun.LINE]), ("RNG", [BenchRun.DRAW]), ("VM", [BenchRun.STEP]), ("Events", [BenchRun.EVENT]),
      ("Other", [BenchRun.REQUEST, BenchRun.TRAPPED, BenchRun.NOTE, BenchRun.STOP, BenchRun.ERROR]),
   ];

   private readonly HashSet<string> shown = ["Transcript", "RNG", "VM", "Other"];
   private IReadOnlyList<string>? missing;
   private BenchRunner? runner;
   private BenchRun? last;
   private string progress = "Not run yet.";
   private string words = "";
   private bool runs_on_save;
   private bool shows_check;
   private int unsaved;

   /// <summary>The random generator to build with.</summary>
   public string generator { get; set; } = ScenarioWords.DEFAULT_GENERATOR;

   /// <summary>Finds what is missing to build the bench; a test sets another one.</summary>
   public Func<IReadOnlyList<string>> look_for_tools { get; set; } = Toolchain.missing;

   /// <summary>Builds and runs; a test sets another one.</summary>
   public Func<BenchRunner, BenchJob, BenchRun> work { get; set; } = (runner, job) => runner.run(job);

   /// <summary>Forgets the last run and stops the one that goes on: another battle is open.</summary>
   public void forget()
   {
      runner?.cancel();
      last = null;
      progress = "Not run yet.";
      unsaved = 0;
   }

   /// <summary>Runs the scenario after a save when the user wants that.</summary>
   public void follow_saves()
   {
      int now = panel.page.project?.edited_documents.Count(one => one.dirty) ?? 0;
      bool is_saved = now < unsaved;
      unsaved = now;

      if (is_saved && runs_on_save && runner is null)
      {
         IDisposable? timer = null;
         timer = panel.host.repeat(save_pause, () =>
         {
            // Once, when everything that is saved together is on the disk.
            timer?.Dispose();

            if (runs_on_save && runner is null)
            {
               run(false);
            }
         });
      }
   }

   /// <summary>What is missing to build the bench, or null.</summary>
   public Row? banner()
   {
      missing ??= look_for_tools();
      return missing.Count == 0 ? null : new Row(
         new Label(Toolchain.advice(missing), TextStyle.Warning) { weight = 1, key = "missing tools" },
         new Button("Check again", check_tools) { tip = "Look for CMake and a compiler" });
   }

   /// <summary>The controls, what happened and how it compares to what is expected.</summary>
   public Column node(BattleProject battle, Document? scenario)
   {
      bool can_run = scenario is not null && runner is null && missing is { Count: 0 };
      return new Column(
         new Row(generator_choice(),
                 new Button("Run", () => run(false))
                 { enabled = can_run, primary = true, tip = "Build the bench from the saved battle data and run" },
                 new Button("Cancel", () => runner?.cancel())
                 { enabled = runner is not null, tip = "Stop the build or the run" },
                 new Check("Run on save", runs_on_save, is_on => runs_on_save = is_on)) { wraps = true },
         new Label(progress, last is { is_ok: false } ? TextStyle.Error : TextStyle.Normal)
         { selectable = true, key = "progress" },
         new Row([.. filters.Select(filter => new Check(filter.label, shown.Contains(filter.label), is_on =>
         {
            _ = is_on ? shown.Add(filter.label) : shown.Remove(filter.label);
            panel.refresh();
         })), new TextField(null, words, text =>
         {
            words = text;
            panel.refresh();
         }) { placeholder = "filter: owner, hook or text", live = true, key = "filter" }]) { wraps = true },
         events_node(battle),
         new Row(new Button("Save as expected", () => save_expected(scenario!))
                 {
                    enabled = scenario is not null && last is { is_ok: true } && runner is null,
                    tip = "Save the scenario and its transcript as a regression test (NAME.expected.txt)",
                 },
                 new Button("Check", () => run(true))
                 {
                    enabled = can_run && ScenarioEdits.expected_path(scenario!) is not null,
                    tip = "Run and compare the transcript with the expected one",
                 }),
         check_node(scenario));
   }

   private Choice generator_choice()
   {
      List<string> names = [ScenarioWords.DEFAULT_GENERATOR];
      string tip = GENERATOR_TIP;

      try
      {
         names = [.. Generators.all().Keys];
      }
      catch (DocumentError error)
      {
         tip = $"Only the engine's generator: {error.Message}";
      }

      return Fields.choice("Generator", names, generator, name =>
      {
         generator = name;
         panel.refresh();
      }) with { tip = tip };
   }

   private void check_tools()
   {
      missing = look_for_tools();
      panel.refresh();
   }

   private void run(bool is_check)
   {
      panel.start(async () =>
      {
         if (panel.scenario is not Document scenario || runner is not null)
         {
            return;
         }

         BattleProject battle = panel.project;
         string[] traces = [.. ScenarioWords.TRACES.Where(name => name != ScenarioWords.EVENTS
                                                          || shown.Contains("Events") ||
                                                          ScenarioWords.traces(scenario.data).Contains(name))];
         BenchJob job = BenchJob.of(battle, scenario.data, generator, traces);

         if (battle.documents.Any(one => one.dirty))
         {
            panel.report("The bench runs the battle data as saved: save to include the unsaved edits.");
         }

         using BenchRunner now = new();
         runner = now;
         progress = "starting...";
         shows_check = false;
         panel.refresh();
         using IDisposable timer = panel.host.repeat(news_interval, () => tell_news(now, battle));

         try
         {
            BenchRun made = await panel.host.background(() => work(now, job));
            take(made, battle, is_check);
         }
         catch (CancelledError)
         {
            progress = "Cancelled.";
         }
         catch (Exception error) when (error is DocumentError or IOException or UnauthorizedAccessException)
         {
            progress = $"Failed: {error.Message}";
         }
         finally
         {
            runner = null;
         }
      });
   }

   private void tell_news(BenchRunner now, BattleProject battle)
   {
      if (panel.page.project != battle)
      {
         now.cancel();
      }
      else if (now.news() is string news)
      {
         progress = news;
         panel.refresh();
      }
   }

   private void take(BenchRun made, BattleProject battle, bool is_check)
   {
      if (panel.page.project != battle)
      {
         return;
      }

      last = made;
      shows_check = is_check;
      progress = made.errors is { Count: > 0 } errors ? string.Join("; ", errors)
         : $"Ran with the {made.generator} generator: {made.of(BenchRun.LINE).Count()} transcript lines, " +
           $"{made.of(BenchRun.DRAW).Count()} draws, {made.of(BenchRun.STEP).Count()} VM steps.";
   }

   private Node events_node(BattleProject battle)
   {
      string[] kinds = [.. filters.Where(filter => shown.Contains(filter.label)).SelectMany(filter => filter.kinds)];
      string wanted = words.Trim();
      List<BenchEvent> all = last?.events(kinds)
         .Where(one => one.text.Contains(wanted, StringComparison.OrdinalIgnoreCase)).ToList() ?? [];
      return new Column(
         new Table([new TableColumn("#"), new TableColumn("Turn"), new TableColumn("Draws"), new TableColumn("Kind"),
                    new TableColumn("What happened")],
                   all.Take(MOST_ROWS).Select(one => cells(battle, one)).ToList())
         {
            key = "events", weight = 1, activate = (row, _) => open_trace(battle, last!.records[all[row].index]),
         },
         all.Count <= MOST_ROWS ? null : Fields.note($"{all.Count - MOST_ROWS} more; filter to see them.")) { weight =
                                                                                                             1 };
   }

   private IReadOnlyList<TableCell> cells(BattleProject battle, BenchEvent one)
   {
      TracePosition? from = BenchRun.position(last!.records[one.index]);
      string? tip = from is null ? null
         : from.file.Length > 0 ? "Activate to open the source line in Logic > Effects"
         : from.template.Length > 0 ? $"Code of the {from.template} template (no source line): activate to open the " +
                                      "owner in Logic > Effects" : null;
      return
      [
         $"{one.index}", $"{one.turn}", new TableCell(one.draws > 0 ? $"{one.draws}" : "")
         {
            background = one.draws > 0 ? DRAWN : null,
            tip = one.draws > 0 ? $"{one.draws} random draw(s) before this line" : null,
         },
         one.kind, new TableCell(one.text) { tip = tip, style = style_of(one.kind) },
      ];
   }

   private static TextStyle style_of(string kind) => kind switch
   {
      BenchRun.ERROR => TextStyle.Error,
      BenchRun.NOTE => TextStyle.Warning,
      BenchRun.EVENT or BenchRun.STEP or BenchRun.DRAW => TextStyle.Muted,
      _ => TextStyle.Normal,
   };

   private void open_trace(BattleProject battle, JsonObject record)
   {
      if (BenchRun.position(record) is not { owner.Length: > 0 } from)
      {
         return;
      }

      panel.page.open_logic(from.owner);

      if (battle.effects.ContainsKey(from.file))
      {
         panel.page.panel_of<EffectsPanel>().open_text(from.file, from.line);
         return;
      }

      string what = from.template.Length > 0 ? $"the {from.template} template"
         : from.file.Length > 0 ? from.file : "generated code";
      panel.report($"{from.owner} {from.hook} pc {from.step}: {what} (no source line to show)");
   }

   private void save_expected(Document scenario)
   {
      panel.start(() =>
      {
         string made = ScenarioEdits.save_expected(scenario, last!.transcript);
         panel.done($"Saved {Path.GetFileName(scenario.path)} and {Path.GetFileName(made)}");
         return Task.CompletedTask;
      });
   }

   private Label? check_node(Document? scenario)
   {
      if (scenario is null || last is null)
      {
         return null;
      }

      if (ScenarioEdits.expected_path(scenario) is not string path)
      {
         return shows_check ? new Label("No expected transcript yet: Save as expected makes one.") : null;
      }

      string name = Path.GetFileName(path);
      string? wrong = !File.Exists(path) ? $"The expected transcript {name} is missing."
         : ScenarioEdits.difference(File.ReadAllText(path).ReplaceLineEndings("\n"), last.transcript,
                                    name) is string found
            ? $"FAIL: {found}" : null;
      return new Label(wrong ?? $"PASS: the transcript matches {name}",
                       wrong is null ? TextStyle.Normal : TextStyle.Error)
      {
         selectable = true, key = "check",
      };
   }
}
