using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Compilers.Bestiaries;

/// <summary>A step of a research task.</summary>
/// <param name="least">The counter's least value.</param>
/// <param name="points">The points it gives.</param>
public sealed record ResearchStep(long least, long points);

/// <summary>Something a player does to research an entry.</summary>
/// <param name="name">Its name.</param>
/// <param name="event_name">What raises its counter.</param>
/// <param name="move">The move's number, or null for any.</param>
/// <param name="counter">The counter's number.</param>
/// <param name="counter_name">The counter's name.</param>
/// <param name="steps">Its steps.</param>
/// <param name="entries">The entries it belongs to, by position, or null for every entry.</param>
public sealed record ResearchTask(string name, string event_name, int? move, int counter, string counter_name,
                                  IReadOnlyList<ResearchStep> steps, IReadOnlyList<int>? entries)
{
   /// <summary>How many steps an entry has reached.</summary>
   /// <param name="entry">The entry's position.</param>
   /// <param name="counters">The counters by parameter number.</param>
   public int reached(int entry, IReadOnlyDictionary<int, long> counters)
   {
      return is_for(entry) ? steps.TakeWhile(step => counters.GetValueOrDefault(counter) >= step.least).Count() : 0;
   }

   /// <summary>Whether it belongs to an entry.</summary>
   public bool is_for(int entry) => entries?.Contains(entry) != false;
}

/// <summary>The research of a bestiary.</summary>
/// <param name="name">The function's name.</param>
/// <param name="tasks">Its tasks.</param>
/// <param name="levels">The points each level needs.</param>
public sealed record BestiaryResearch(string name, IReadOnlyList<ResearchTask> tasks, IReadOnlyList<long> levels)
{
   private const int MAX_TASKS = 254;
   private const int MAX_STEPS = 255;
   private const int MAX_POINTS = 0xFFFF;
   private const int MAX_LEVELS = 255;
   private const long MAX_LEVEL_POINTS = 0xFFFFFFFF;

   /// <summary>The points of an entry.</summary>
   public long points(int entry, IReadOnlyDictionary<int, long> counters)
   {
      return tasks.Sum(task => task.steps.Take(task.reached(entry, counters)).Sum(step => step.points));
   }

   /// <summary>The level some points reach.</summary>
   public int level(long points) => levels.Count(need => points >= need);

   /// <summary>Reads the research function.</summary>
   /// <param name="function">The function.</param>
   /// <param name="parameters">The bestiary's parameters.</param>
   /// <param name="entries">Its entries.</param>
   /// <param name="moves">The moves of the battle data, or null when the game names none.</param>
   /// <param name="where">The file.</param>
   internal static BestiaryResearch read(BestiaryFunction function, IReadOnlyList<BestiaryParameter> parameters,
                                         IReadOnlyList<BestiaryEntry> entries, IReadOnlyList<string>? moves,
                                         string where)
   {
      string at = $"{where}: function {JsonText.repr(function.name)}";

      if ((function.source.get("tasks") ?? new JsonArray()) is not JsonArray { Count: <= MAX_TASKS } listed)
      {
         throw new ManifestError($"{at}: tasks lists up to {MAX_TASKS} tasks, each {{\"name\", \"event\", " +
                                 "\"counter\", \"steps\", \"points\"}");
      }

      HashSet<string> taken = [];
      Dictionary<string, int> numbers = entries.Index().ToDictionary(e => e.Item.key, e => e.Index);
      List<ResearchTask> tasks = [];

      foreach ((int i, object? value) in listed.Index())
      {
         JsonObject task = check_keys(value, "task", $"{at} tasks[{i}]");
         string name = name_of(task, "name", $"{at} tasks[{i}]", taken);
         tasks.Add(read_task(task, name, parameters, numbers, moves, $"{at} task {JsonText.repr(name)}"));
      }

      check_counters(tasks, entries, at);

      if (tasks.Sum(task => task.steps.Count) > MAX_RECORDS ||
          tasks.Sum(task => task.entries?.Count ?? 0) > MAX_RECORDS)
      {
         throw new ManifestError($"{at}: too many steps or task entries (at most {MAX_RECORDS} of each)");
      }

      return new BestiaryResearch(function.name, tasks, read_levels(function.source.get("levels"), at));
   }

   private static ResearchTask read_task(JsonObject task, string name, IReadOnlyList<BestiaryParameter> parameters,
                                         Dictionary<string, int> numbers, IReadOnlyList<string>? moves, string where)
   {
      if (task.get("event") is not string event_name || !task_events.Contains(event_name))
      {
         throw new ManifestError(
            $"{where}: event is one of {string.Join(", ", task_events)}, got {JsonText.repr(task.get("event"))}");
      }

      int number = parameters.ToList().FindIndex(p => p.is_counter && p.name.Equals(task.get("counter")));

      if (number < 0)
      {
         List<string> known = parameters.Where(p => p.is_counter).Select(p => p.name).ToList();
         throw new ManifestError(
            $"{where}: counter names a save number parameter of the entry (" +
            $"{(known.Count > 0 ? string.Join(", ", known) : "the manifest declares none")}), got " +
            JsonText.repr(task.get("counter")));
      }

      BestiaryParameter counter = parameters[number];
      int? move = task.get("move") is object given ? move_of(given, event_name, moves, where) : null;
      List<ResearchStep> steps = read_steps(task, counter, where);
      return new ResearchTask(name, event_name, move, number, counter.name, steps,
                              entries_of(task.get("entries"), numbers, where));
   }

   private static int move_of(object given, string event_name, IReadOnlyList<string>? moves, string where)
   {
      if (event_name != MOVE_USED)
      {
         throw new ManifestError($"{where}: move filters a {MOVE_USED} task only");
      }

      if (moves is null)
      {
         throw new ManifestError(
            $"{where}: move names a move of the battle manifest, but the project names none (\"battle\")");
      }

      int move = moves.position(given);
      return move >= 0 ? move : throw new ManifestError(
         $"{where}: unknown move {JsonText.repr(given)} (not in the battle manifest)");
   }

   private static List<ResearchStep> read_steps(JsonObject task, BestiaryParameter counter, string where)
   {
      if (task.get("steps") is not JsonArray { Count: >= 1 and <= MAX_STEPS } listed)
      {
         throw new ManifestError($"{where}: steps lists 1 to {MAX_STEPS} counter values, rising");
      }

      List<long> least = listed.Index().Select(step => integer(
         step.Item, 1, counter.highest,
         $"{where} steps[{step.Index}] (counter {JsonText.repr(counter.name)} reaches {counter.highest})")).ToList();

      if (!is_rising(least))
      {
         throw new ManifestError($"{where}: steps must rise (each above the one before)");
      }

      if (task.get("points") is not JsonArray given)
      {
         long points = integer(task.get("points"), 0, MAX_POINTS, $"{where} points");
         return least.Select(value => new ResearchStep(value, points)).ToList();
      }

      return given.Count == least.Count
         ? least.Zip(given.Index(), (value, points) => new ResearchStep(
            value, integer(points.Item, 0, MAX_POINTS, $"{where} points[{points.Index}]"))).ToList()
         : throw new ManifestError($"{where}: points is a number or one number per step ({least.Count})");
   }

   private static List<int>? entries_of(object? given, Dictionary<string, int> numbers, string where)
   {
      if (given is null)
      {
         return null;
      }

      if (given is not JsonArray { Count: > 0 } keys ||
          keys.Select(Rules.text_of).Distinct().Count() != keys.Count)
      {
         throw new ManifestError($"{where}: entries lists entry keys, each once (leave it out for every entry)");
      }

      return keys.Select(key => key is string name && numbers.TryGetValue(name, out int entry)
                            ? entry
                            : throw new ManifestError($"{where}: unknown entry {JsonText.repr(key)}"))
                 .Order().ToList();
   }

   /// <summary>Refuses two tasks of an entry that count with the same counter.</summary>
   private static void check_counters(List<ResearchTask> tasks, IReadOnlyList<BestiaryEntry> entries, string where)
   {
      foreach ((int i, ResearchTask task) in tasks.Index())
      {
         foreach (ResearchTask other in tasks.Skip(i + 1).Where(other => other.counter == task.counter))
         {
            int shared = entries.Index().Select(e => e.Index).Where(e => task.is_for(e) && other.is_for(e))
                                .FirstOrDefault(-1);

            if (shared >= 0)
            {
               throw new ManifestError(
                  $"{where}: tasks {JsonText.repr(task.name)} and {JsonText.repr(other.name)} share the counter " +
                  $"{JsonText.repr(task.counter_name)} on entry {JsonText.repr(entries[shared].key)}; give each task " +
                  "its own counter");
            }
         }
      }
   }

   private static List<long> read_levels(object? given, string where)
   {
      if ((given ?? new JsonArray()) is not JsonArray { Count: <= MAX_LEVELS } listed)
      {
         throw new ManifestError(
            $"{where}: levels lists the points of each research level (up to {MAX_LEVELS}), rising");
      }

      List<long> levels = listed.Index().Select(
         level => integer(level.Item, 1, MAX_LEVEL_POINTS, $"{where} levels[{level.Index}]")).ToList();
      return is_rising(levels) ? levels : throw new ManifestError(
         $"{where}: levels must rise (each needs more points than the one before)");
   }
}
