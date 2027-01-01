using Jade.Core.Bestiaries;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>The research tasks, whose counters rise on events, and the levels their points reach.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class BestiaryResearchTab(BestiaryPanel panel) : BestiaryTab(panel, "research", "Research")
{
   private const string ANY_MOVE = "(any move)";
   private const string NEW_TASK = "task";
   private const long NEW_TASK_POINTS = 10;
   private const int FIRST_SUFFIX = 2;

   private static readonly TableColumn[] columns =
   [
      new("#"), new("Task"), new("Event"), new("Counter"), new("Steps"), new("Points"), new("Move"), new("Entries"),
   ];

   private readonly Draft<Typed> draft = new();
   private readonly Draft<string> levels_draft = new();
   private string? chosen;
   private string? entry;
   private string counters = "";
   private string levels = "";

   /// <inheritdoc/>
   public override Node view(Bestiary bestiary)
   {
      return panes(tasks(bestiary), new Scroll(new Column(task_form(bestiary), preview(bestiary))), 1);
   }

   private Column tasks(Bestiary bestiary)
   {
      List<JsonObject> tasks = bestiary.research_tasks;
      List<string> names = Bestiary.names(tasks);
      chosen = choice_of(chosen, names);
      bool has_research = bestiary.function(BestiaryFormat.RESEARCH) is not null;
      levels_draft.of("levels", bestiary.research_levels,
                      () => levels = BestiaryTexts.format_numbers(bestiary.research_levels));
      return new Column(
         new Label("Tasks (an event raises the entry's counter; each step reached gives its points)"),
         new Table(columns, [.. tasks.Select(row)])
         {
            key = "tasks", weight = 1, selected_row = chosen is null ? -1 : names.IndexOf(chosen),
            select = (row, _) =>
            {
               chosen = names.ElementAtOrDefault(row);
               panel.refresh();
            },
         },
         new Row(
         [
            new Button("Add task", () => add(bestiary)) { tip = "A task counting foes seen, on the first counter" },
            new Button("Remove", () => change_chosen("Remove task", "task", chosen, (b, name) => b.remove_task(name)))
            {
               key = "remove task", tip = "Its counter stays",
            },
            .. movers("task", by => change_chosen("Move task", "task", chosen, (b, name) => b.move_task(name, by))),
         ]),
         new TextField("Levels", levels, text => levels = text)
         {
            placeholder = "points of level 1, 2, ... rising (a, b, c)",
         },
         new Row(new Button("Apply levels", set_levels) { tip = "Store the points each level needs" }),
         has_research
            ? null
            : new Button("Add research function", () => panel.change(
                            "Add research function",
                               b => b.add_function(BestiaryFormat.RESEARCH, BestiaryFormat.RESEARCH)))
            {
               tip = "Tasks whose counters the engine raises on events, and research levels",
            });
   }

   private static IReadOnlyList<TableCell> row(JsonObject task, int index)
   {
      Typed typed = new(task);
      return
      [
         $"{index + 1}", typed.name, typed.event_name, typed.counter, typed.steps, typed.points,
         task.text("move") ?? "", typed.entries,
      ];
   }

   private Typed typed_of(Bestiary bestiary)
   {
      JsonObject? task = chosen is null ? null : bestiary.task(chosen);
      return draft.of(chosen, task, () => new Typed(task));
   }

   private Column task_form(Bestiary bestiary)
   {
      Typed typed = typed_of(bestiary);
      return new Column(
         new Label("The chosen task"),
         new TextField("Name", typed.name, text => typed.name = text) { key = "task name" },
         Choice.of("Event", BestiaryFormat.task_events, typed.event_name, text => typed.event_name = text),
         Choice.of("Counter", bestiary.counters, typed.counter, text => typed.counter = text),
         new TextField("Steps", typed.steps, text => typed.steps = text)
         {
            placeholder = "the counter's values, rising (a, b)",
         },
         new TextField("Points", typed.points, text => typed.points = text)
         {
            placeholder = "a number for every step, or one per step",
         },
         FormParts.named("Move", typed.move, [ANY_MOVE, .. bestiary.move_names()], text => typed.move = text),
         new TextField("Entries", typed.entries,
                       text => typed.entries = text) { placeholder = "every entry (or a, b)" },
         new Row(new Button("Apply", () => apply(bestiary)) { tip = "Store the task's settings" }));
   }

   private Column preview(Bestiary bestiary)
   {
      entry = choice_of(entry, bestiary.entry_keys);
      return new Column(
         Choice.of("Preview: entry", bestiary.entry_keys, entry, key =>
         {
            entry = key;
            panel.refresh();
         }),
         new TextField("Counters", counters, text =>
         {
            counters = text;
            panel.refresh();
         }) { placeholder = "COUNTER=N, ..." },
         new Label(preview_text(bestiary)) { key = "research preview" },
         bestiary.function(BestiaryFormat.RESEARCH) is not null
            ? null
            : new Label("The bestiary declares no research function (Add research function).", TextStyle.Muted)
            {
               key = "research note",
            });
   }

   private string preview_text(Bestiary bestiary)
   {
      if (entry is not string key)
      {
         return "";
      }

      try
      {
         if (bestiary.research_preview(key, BestiaryTexts.parse_counters(counters)) is not ResearchView research)
         {
            return $"Not computed: {bestiary.compile().error ?? "no research function"}";
         }

         IEnumerable<string> lines = research.tasks.Select(
            t => $"{t.task}: {t.counter} {t.value}, steps {t.reached} of {t.steps}, {t.points} points");
         return string.Join('\n', [.. lines.DefaultIfEmpty("No task is the entry's."),
                                   $"{research.points} points: level {research.level} of {research.levels}"]);
      }
      catch (DocumentError e)
      {
         return e.Message;
      }
   }

   private void apply(Bestiary bestiary)
   {
      Typed typed = typed_of(bestiary);

      if (change_chosen("Research task", "task", chosen,
                        (b, name) => b.set_task(name, given(typed.name), typed.settings)) &&
          typed.name.Trim() is { Length: > 0 } renamed)
      {
         chosen = renamed;
         panel.refresh();
      }
   }

   private void add(Bestiary bestiary)
   {
      if (bestiary.function(BestiaryFormat.RESEARCH) is null)
      {
         panel.tell("Add task: the bestiary declares no research function");
         return;
      }

      List<string?> used = bestiary.research_tasks.Select(task => task.text("counter")).ToList();

      if (bestiary.counters.Find(name => !used.Contains(name)) is not string counter)
      {
         panel.tell("Add task: every counter has a task (declare a save number parameter for it: Parameters tab)");
         return;
      }

      List<string> taken = Bestiary.names(bestiary.research_tasks);
      string name = !taken.Contains(NEW_TASK) ? NEW_TASK
                  : Enumerable.Range(FIRST_SUFFIX,
                                     taken.Count).Select(n => $"{NEW_TASK}{n}").First(n => !taken.Contains(n));

      if (panel.change("Add research task", b => b.add_task(name, new TaskSettings(
                          BestiaryFormat.task_events[^1], counter, new JsonArray([1L]), NEW_TASK_POINTS))))
      {
         chosen = name;
         panel.refresh();
      }
   }

   private void set_levels()
   {
      try
      {
         JsonArray points = BestiaryTexts.parse_numbers(levels, "levels");
         panel.change("Research levels", b => b.set_levels(points));
      }
      catch (DocumentError e)
      {
         panel.tell($"Research levels: {e.Message}");
      }
   }

   private static string? given(string text) => text.Trim() is { Length: > 0 } name ? name : null;

   /// <summary>A task's form as typed.</summary>
   private sealed class Typed(JsonObject? task)
   {
      /// <summary>Its name.</summary>
      public string name { get; set; } = task?.text("name") ?? "";

      /// <summary>What raises its counter.</summary>
      public string event_name { get; set; } = task?.text("event") ?? "";

      /// <summary>Its counter.</summary>
      public string counter { get; set; } = task?.text("counter") ?? "";

      /// <summary>The counter's values it asks for.</summary>
      public string steps { get; set; } = BestiaryTexts.format_numbers(task?.get("steps"));

      /// <summary>What each gives.</summary>
      public string points { get; set; } = BestiaryTexts.format_numbers(task?.get("points"));

      /// <summary>The move it counts.</summary>
      public string move { get; set; } = task?.text("move") ?? ANY_MOVE;

      /// <summary>The entries it is for.</summary>
      public string entries { get; set; } = string.Join(", ", task?.array("entries")?.OfType<string>() ?? []);

      /// <summary>The settings it says.</summary>
      public TaskSettings settings => new(
         given(event_name), given(counter), BestiaryTexts.parse_numbers(steps, "steps"),
            BestiaryTexts.parse_points(points),
         move is ANY_MOVE ? "" : move.Trim(), BestiaryTexts.split(entries));
   }
}
