using Jade.Core.Builds;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Builds;

/// <summary>Builds the open game and starts it: the build controls, the Build menu and the log.</summary>
/// <param name="settings">What is remembered for the user.</param>
/// <param name="project">Gives the open game, or null.</param>
/// <param name="save_all">Saves every document; false when one could not be saved.</param>
internal sealed class BuildPanel(UserSettings settings, Func<Document?> project, Func<bool> save_all) : Panel
{
   private const string BUILD = "Build";
   private const string START = "Start";
   private const string ALL_TARGETS = "all";

   /// <summary>What a game's choices are remembered as.</summary>
   private const string TYPE_CHOICE = "build_type";
   private const string TARGET_CHOICE = "build";

   private const string GAME_CHOICES = "build/game/";
   private const string EMULATORS = "build/emulator/";
   private const int LINES_KEPT = 20000;

   private static readonly TimeSpan look_interval = TimeSpan.FromMilliseconds(200);

   private readonly List<string> lines = [];
   private readonly Queue<BuildPlan> plans = [];
   private readonly Queue<BuildStep> steps = [];
   private readonly List<string> failed = [];
   private BuildPlan? plan;
   private BuildStep? step;
   private IRunningProgram? program;
   private IDisposable? looking;
   private bool starts_game;
   private bool is_game;
   private string state = "Nothing has been built yet";
   private int lines_added;

   public override string id => "build_log";

   public override string title => "Build log";

   /// <summary>Whether the log is shown.</summary>
   public bool is_shown { get; private set; }

   /// <summary>Whether a build or the game it started runs.</summary>
   public bool is_busy => program is not null;

   private bool can_build => project() is not null && (!is_busy || is_game);

   private BuildType type => BuildType.all.FirstOrDefault(known => known.id == recall(TYPE_CHOICE) as string) ??
                             BuildType.all[0];

   /// <summary>The targets the build type can be made for.</summary>
   private List<string> offered_targets
   {
      get
      {
         IEnumerable<string> known = BuildTarget.all.Select(target => target.id);
         return [.. type.takes_all_targets ? known.Append(ALL_TARGETS) : known];
      }
   }

   /// <summary>The target chosen last, or the first when this build type can't be made for it.</summary>
   private string target_choice
   {
      get
      {
         List<string> offered = offered_targets;
         return recall(TARGET_CHOICE) is string chosen && offered.Contains(chosen) ? chosen : offered[0];
      }
   }

   public override Node view()
   {
      string text = string.Join('\n', lines);
      return new Column(
         new Row(new Label(state) { weight = 1 }, new Button("Stop", stop_build) { enabled = is_busy },
                 new Button("Clear", () =>
                 {
                    lines.Clear();
                    refresh();
                 }),
                 new Button("Hide", () => show_log(false))),
         new CodeField(text, _ => { }, errors_of)
         {
            key = "log", weight = 1, read_only = true, goto_line = lines.Count, goto_request = lines_added,
         });
   }

   /// <summary>The build controls over the page: the build type, the target, Start and Stop, in this order.</summary>
   public Row buttons() => new(type_list(), target_list(), start_button(), stop_button()) { key = "build" };

   /// <summary>The same controls, for a view that places them itself.</summary>
   public BuildControls controls() => new(type_list(), target_list(), start_button(), stop_button());

   public Menu menu()
   {
      bool has_game = project() is not null;
      return new Menu(BUILD,
      [
         new MenuEntry(START, () => attempt(build)) { shortcut = "Ctrl+B", enabled = can_build },
         new MenuEntry(BuildType.test.title, () => attempt(build_and_test)) { shortcut = "F5", enabled = can_build },
         new MenuEntry("Stop", stop_build) { shortcut = "Shift+F5", enabled = is_busy },
         new MenuEntry(),
         new MenuEntry("Build type") { entries = type_entries(), enabled = has_game },
         new MenuEntry("Target") { entries = target_entries(), enabled = has_game },
         new MenuEntry("Emulators") { entries = emulator_entries() },
         new MenuEntry(),
         new MenuEntry("Show build log", () => show_log(!is_shown)) { ticked = is_shown },
      ]);
   }

   /// <summary>Ends the build, or the game it started.</summary>
   public void stop_build()
   {
      if (program is null)
      {
         return;
      }

      program.stop();
      add(program.new_lines().Select(line => line.text));
      end_program();
      add(is_game ? "stopped the game" : "stopped the build");

      if (!is_game)
      {
         failed.Add(plan?.target.title ?? BUILD);
      }

      plans.Clear();
      steps.Clear();
      finish();
   }

   /// <summary>Starts the chosen build type for the chosen target.</summary>
   public Task build()
   {
      string chosen = target_choice;
      return start(type, BuildTarget.all.Where(target => chosen == ALL_TARGETS || target.id == chosen).ToList());
   }

   /// <summary>Chooses Build and test, and starts it.</summary>
   public Task build_and_test()
   {
      remember(TYPE_CHOICE, BuildType.test.id);
      return build();
   }

   // -- controls --------------------------------------------------------------------------------------------------

   private Choice type_list()
   {
      return new Choice(null, BuildType.all.Select(known => known.title).ToList(), BuildType.all.ToList().IndexOf(type),
                        i => remember(TYPE_CHOICE, BuildType.all[i].id))
      {
         key = "build_type", tip = type.tip, enabled = project() is not null,
      };
   }

   private Choice target_list()
   {
      List<string> offered = offered_targets;
      return new Choice(null, offered.Select(title_of).ToList(), offered.IndexOf(target_choice),
                        i => remember(TARGET_CHOICE, offered[i]))
      {
         key = "build_target", tip = "What the game is built for", enabled = project() is not null,
      };
   }

   private Button start_button()
   {
      return new Button(START, () => attempt(build))
      {
         enabled = can_build, tip = $"{type.tip} for {title_of(target_choice)} (Ctrl+B)",
      };
   }

   private Button stop_button()
   {
      return new Button("Stop", stop_build)
      {
         enabled = is_busy, key = "stop_build", tip = "Stop the build, or the game it started (Shift+F5)",
      };
   }

   // -- choices ---------------------------------------------------------------------------------------------------

   private List<MenuEntry> type_entries()
   {
      return BuildType.all.Select(known => new MenuEntry(known.title, () => remember(TYPE_CHOICE, known.id))
      {
         ticked = known == type, tip = known.tip,
      }).ToList();
   }

   private List<MenuEntry> target_entries()
   {
      return offered_targets.Select(target => new MenuEntry(title_of(target), () => remember(TARGET_CHOICE, target))
      {
         ticked = target == target_choice,
      }).ToList();
   }

   private List<MenuEntry> emulator_entries()
   {
      return BuildTarget.all.Where(target => !target.is_native).Select(target => new MenuEntry(
         $"Choose {target.title} emulator...", () => attempt(() => choose_emulator(target)))).ToList();
   }

   private static string title_of(string target)
   {
      return BuildTarget.all.FirstOrDefault(known => known.id == target)?.title ?? "All targets";
   }

   private object? recall(string name) => project() is Document game ? settings.get(key_of(game, name)) : null;

   private void remember(string name, object value)
   {
      if (project() is Document game)
      {
         settings.set(key_of(game, name), value);
         refresh();
      }
   }

   private static string key_of(Document game, string name) => $"{GAME_CHOICES}{game.path}/{name}";

   private string? emulator_of(BuildTarget target) => settings.get(EMULATORS + target.id) as string;

   private async Task choose_emulator(BuildTarget target)
   {
      string used = emulator_of(target) ?? "the first one found on this computer";
      int? picked = await host.ask_choice("Choose emulator", $"Emulator in use: {used}",
                                          ["Choose program...", "Look for one"]);

      if (picked == 1)
      {
         settings.set(EMULATORS + target.id, null);
      }
      else if (picked == 0 && await host.open_file(new FileQuestion("Choose emulator", ".exe", "*")) is string program)
      {
         settings.set(EMULATORS + target.id, program);
      }
   }

   // -- building --------------------------------------------------------------------------------------------------

   private async Task start(BuildType wanted_type, IReadOnlyList<BuildTarget> targets)
   {
      string action = wanted_type.title;

      if (project() is not Document game)
      {
         await host.tell(action, "Open a game first.");
         return;
      }

      if (is_busy && !is_game)
      {
         return;
      }

      // The new build replaces the running game's files.
      stop_build();

      if (!save_all())
      {
         await host.tell(action, "A page could not be saved, so nothing was built.");
         return;
      }

      List<BuildPlan> wanted = targets.Select(target => BuildPlan.of(game, target, wanted_type.is_debug)).ToList();
      show_log(true);
      add($"==== {action}: {wanted[0].name} for {string.Join(", ", wanted.Select(plan => plan.target.title))}");

      if (wanted.All(plan => plan.problems.Count > 0))
      {
         wanted.ForEach(report_missing);
         state = "Not built: something is missing";
         refresh();
         await host.tell(action, "This computer is missing what the build needs:\n\n" +
            string.Join('\n', wanted.SelectMany(
                            plan => plan.problems.Select(problem => $"{plan.target.title}: {problem}"))));
         return;
      }

      starts_game = wanted_type.runs;
      failed.Clear();
      plans.Clear();
      wanted.ForEach(plans.Enqueue);
      next_plan();
   }

   private void report_missing(BuildPlan missing)
   {
      add(missing.problems.Select(problem => $"error: {missing.target.title}: missing {problem}"));
   }

   private void next_plan()
   {
      while (plans.TryDequeue(out plan))
      {
         if (plan.problems.Count == 0)
         {
            steps.Clear();

            foreach (BuildStep wanted in plan.steps)
            {
               steps.Enqueue(wanted);
            }

            next_step();
            return;
         }

         report_missing(plan);
         failed.Add(plan.target.title);
      }

      finish();
   }

   private void next_step()
   {
      if (steps.TryDequeue(out BuildStep? next))
      {
         run(next, false);
         return;
      }

      add($"built {plan!.name} for {plan.target.title}: {plan.output() ?? plan.folder}");

      if (starts_game)
      {
         start_game();
      }
      else
      {
         next_plan();
      }
   }

   private void start_game()
   {
      BuildTarget target = plan!.target;
      GameStarter? starter = emulator_of(target) is string chosen
         ? BuildTools.starter_of(chosen)
         : BuildTools.starter(target);

      if (starter is not null && plan.output() is not null)
      {
         run(plan.start(starter), true);
         return;
      }

      string problem = starter is null
         ? BuildTools.emulator_advice(target)
         : $"the build made no {BuildPlan.PROGRAM_PREFIX}{plan.name}{target.endings[0]} to start";
      string hint = target.is_native ? ""
         : $"\n\nThe Build menu has Choose {target.title} emulator... under Emulators.";
      add($"error: {problem}");
      failed.Add(target.title);
      _ = host.tell(BuildType.test.title, $"Built, but not started: {problem}.{hint}");
      next_plan();
   }

   private void run(BuildStep wanted, bool game)
   {
      add([$"== {wanted.title}", $"$ {CommandText.join(wanted.command)}"]);
      state = wanted.title + "...";
      step = wanted;
      is_game = game;

      try
      {
         program = Programs.start(wanted.command, wanted.folder, wanted.environment);
         looking = host.repeat(look_interval, look);
         refresh();
      }
      catch (DocumentError e)
      {
         fail(e.Message);
      }
   }

   /// <summary>Takes what the program printed, and goes on when it has ended.</summary>
   private void look()
   {
      if (program is null)
      {
         return;
      }

      int? code = program.exit_code;
      bool has_news = add(program.new_lines().Select(line => line.text));

      if (code is null)
      {
         if (has_news)
         {
            refresh();
         }

         return;
      }

      end_program();

      if (is_game)
      {
         add($"the game ended (exit status {code})");
         next_plan();
      }
      else if (code == 0)
      {
         next_step();
      }
      else
      {
         fail($"exit status {code}");
      }
   }

   private void end_program()
   {
      looking?.Dispose();
      looking = null;
      program?.Dispose();
      program = null;
   }

   private void fail(string why)
   {
      add($"error: {step!.title.ToLowerInvariant()} failed ({why})");
      failed.Add(plan!.target.title);
      next_plan();
   }

   private void finish()
   {
      plan = null;
      state = failed.Count == 0 ? "Done" : "Failed: " + string.Join(", ", failed);
      add($"==== {state}");
      refresh();
      say($"{BUILD}: {(failed.Count == 0 ? "done" : state)}");
   }

   // -- the log ---------------------------------------------------------------------------------------------------

   /// <summary>Shows or hides the log.</summary>
   public void show_log(bool on)
   {
      is_shown = on;
      refresh();
   }

   private void add(string line) => add([line]);

   private bool add(IEnumerable<string> more)
   {
      int before = lines_added;

      foreach (string line in more)
      {
         lines.Add(line);
         lines_added++;
      }

      lines.RemoveRange(0, Math.Max(0, lines.Count - LINES_KEPT));
      return lines_added > before;
   }

   private static List<TextSpan> errors_of(string text)
   {
      List<TextSpan> found = [];
      int start = 0;

      foreach (string line in text.Split('\n'))
      {
         if (line.Contains("error:", StringComparison.Ordinal))
         {
            found.Add(new TextSpan(start, line.Length, SpanKind.Error));
         }

         start += line.Length + 1;
      }

      return found;
   }
}
