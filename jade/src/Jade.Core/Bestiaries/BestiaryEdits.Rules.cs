using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Bestiaries;

/// <summary>What a research task says.</summary>
/// <param name="event_name">What raises its counter.</param>
/// <param name="counter">Its counter.</param>
/// <param name="steps">The counter's values of its steps.</param>
/// <param name="points">Its points: a number, or one per step.</param>
/// <param name="move">The one move it counts; "": any.</param>
/// <param name="entries">The entries it is for; none: every entry.</param>
public sealed record TaskSettings(string? event_name = null, string? counter = null, JsonArray? steps = null,
                                  object? points = null, string? move = null, IReadOnlyList<string>? entries = null);

/// <content>Edits of the reveal's rules and the research.</content>
public static partial class BestiaryEdits
{
   private const string RULES = "rules";
   private const string PARAMS = "params";
   private const string WHEN = "when";
   private const string TASKS = "tasks";
   private const string LEVELS = "levels";

   /// <summary>Adds a reveal rule.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="shown">The parameters and functions it shows.</param>
   /// <param name="when">Its condition.</param>
   /// <param name="index">Its place, or null for the end.</param>
   /// <returns>Its place.</returns>
   public static int add_rule(this Bestiary bestiary, IReadOnlyList<string> shown, object when, int? index = null)
   {
      need_reveal(bestiary);
      JsonObject rule = new() { [PARAMS] = checked_subjects(bestiary, shown), [WHEN] = JsonValues.copy(when) };
      int at = 0;
      bestiary.change("Add reveal rule", _ => at = insert(list_of(bestiary, REVEAL, RULES), rule, index));
      return at;
   }

   /// <summary>Removes a reveal rule.</summary>
   public static void remove_rule(this Bestiary bestiary, int index)
   {
      check_rule(bestiary, index);
      bestiary.change("Remove reveal rule", _ => list_of(bestiary, REVEAL, RULES).RemoveAt(index));
   }

   /// <summary>Changes a reveal rule.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="index">The rule.</param>
   /// <param name="shown">What it shows, or null to keep that.</param>
   /// <param name="when">Its condition, or null to keep it.</param>
   public static void set_rule(this Bestiary bestiary, int index, IReadOnlyList<string>? shown = null,
                               object? when = null)
   {
      check_rule(bestiary, index);
      JsonArray? subjects = shown is null ? null : checked_subjects(bestiary, shown);
      bestiary.change("Reveal rule", _ =>
      {
         JsonObject rule = bestiary.reveal_rules[index];

         if (subjects is not null)
         {
            rule[PARAMS] = subjects;
         }

         if (when is not null)
         {
            rule[WHEN] = JsonValues.copy(when);
         }
      });
   }

   /// <summary>Moves a reveal rule up or down.</summary>
   /// <returns>Its place.</returns>
   public static int move_rule(this Bestiary bestiary, int index, int by)
   {
      check_rule(bestiary, index);
      return shift(bestiary, "Move reveal rule", REVEAL, RULES, index, by);
   }

   private static void need_reveal(Bestiary bestiary)
   {
      if (bestiary.function(REVEAL) is null)
      {
         throw new DocumentError("the bestiary declares no reveal function (`bestiary PROJECT function add reveal " +
                                 "--kind reveal`)");
      }
   }

   private static void check_rule(Bestiary bestiary, int index)
   {
      need_reveal(bestiary);
      int count = bestiary.reveal_rules.Count;

      if (index < 0 || index >= count)
      {
         throw new DocumentError($"no reveal rule {index + 1} (the reveal has {count})");
      }
   }

   private static JsonArray checked_subjects(Bestiary bestiary, IReadOnlyList<string> shown)
   {
      List<string> known = bestiary.subjects;

      if (shown.FirstOrDefault(name => !known.Contains(name)) is string unknown)
      {
         throw new DocumentError(
            $"no parameter or function {JsonText.repr(unknown)} (a rule shows: {known.listed("none")})");
      }

      return shown.Count > 0
         ? new JsonArray(shown)
         : throw new DocumentError("a rule shows at least one parameter or function");
   }

   /// <summary>Makes the reveal's rules and the research's tasks follow a renamed parameter or function.</summary>
   private static void rename_subject(JsonObject data, string old, string name)
   {
      foreach (JsonObject rule in rules(data))
      {
         if (rule.array(PARAMS) is JsonArray shown)
         {
            rule[PARAMS] = renamed(shown, old, name);
         }

         foreach (JsonObject condition in rule.array(WHEN)?.objects() ??
                                          (rule.child(WHEN) is JsonObject only ? [only] : []))
         {
            if (condition.text("param") == old)
            {
               condition["param"] = name;
            }

            if (condition.ContainsKey(RESEARCH_LEVEL) && condition.text("research") == old)
            {
               condition["research"] = name;
            }
         }
      }

      foreach (JsonObject task in BestiaryUses.tasks(data).Where(task => task.text("counter") == old))
      {
         task["counter"] = name;
      }
   }

   /// <summary>Takes a parameter or function out of the rules that show it; one that shows nothing else goes.</summary>
   private static void drop_subject(JsonObject data, string name)
   {
      foreach (JsonObject reveal in functions_of(data, REVEAL))
      {
         reveal.array(RULES)?.RemoveAll(part => part is JsonObject rule && rule.array(PARAMS) is JsonArray shown &&
                                                shown.RemoveAll(name.Equals) > 0 && shown.Count == 0);
      }
   }

   private static IEnumerable<JsonObject> functions_of(JsonObject data, string kind)
   {
      return data.array(FUNCTIONS)?.objects().Where(function => function.text("kind") == kind) ?? [];
   }

   private static IEnumerable<JsonObject> rules(JsonObject data)
   {
      return functions_of(data, REVEAL).SelectMany(reveal => reveal.array(RULES)?.objects() ?? []);
   }

   // -- research --------------------------------------------------------------------------------------------------

   /// <summary>Adds a research task.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="task">Its name.</param>
   /// <param name="settings">What it says.</param>
   /// <param name="index">Its place, or null for the end.</param>
   /// <returns>Its place.</returns>
   public static int add_task(this Bestiary bestiary, string? task, TaskSettings settings, int? index = null)
   {
      need_research(bestiary);
      string name = clean(task, "task");
      refuse_taken(Bestiary.names(bestiary.research_tasks), name, "a research task");
      JsonObject made = new() { [NAME] = name };
      apply(made, settings);
      int at = 0;
      bestiary.change($"Add research task {name}",
                      _ => at = insert(list_of(bestiary, RESEARCH, TASKS), made, index));
      return at;
   }

   /// <summary>Removes a research task.</summary>
   public static void remove_task(this Bestiary bestiary, string name)
   {
      need_research(bestiary);
      bestiary.task(name);
      bestiary.change($"Remove research task {name}", _ => remove(list_of(bestiary, RESEARCH, TASKS), NAME, name));
   }

   /// <summary>Changes a research task.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="name">The task.</param>
   /// <param name="new_name">Its new name, or null to keep it.</param>
   /// <param name="settings">What changes; null parts stay.</param>
   public static void set_task(this Bestiary bestiary, string name, string? new_name, TaskSettings settings)
   {
      bestiary.task(name);
      string wanted = new_name is null ? name : clean(new_name, "task");

      if (wanted != name)
      {
         refuse_taken(Bestiary.names(bestiary.research_tasks), wanted, "a research task");
      }

      bestiary.change($"Research task {name}", _ =>
      {
         JsonObject task = bestiary.task(name);
         task[NAME] = wanted;
         apply(task, settings);
      });
   }

   /// <summary>Moves a research task up or down.</summary>
   /// <returns>Its place.</returns>
   public static int move_task(this Bestiary bestiary, string name, int by)
   {
      need_research(bestiary);
      bestiary.task(name);
      return shift(bestiary, $"Move research task {name}", RESEARCH, TASKS,
                   Bestiary.names(bestiary.research_tasks).IndexOf(name), by);
   }

   /// <summary>Sets the points each research level needs.</summary>
   public static void set_levels(this Bestiary bestiary, JsonArray levels)
   {
      need_research(bestiary);
      bestiary.change("Research levels", _ => bestiary.function(RESEARCH)![LEVELS] = JsonValues.copy(levels));
   }

   private static void need_research(Bestiary bestiary)
   {
      if (bestiary.function(RESEARCH) is null)
      {
         throw new DocumentError("the bestiary declares no research function (`bestiary PROJECT function add " +
                                 "research --kind research`)");
      }
   }

   private static void apply(JsonObject task, TaskSettings settings)
   {
      (string key, object? value)[] given =
      [
         ("event", settings.event_name), ("counter", settings.counter), ("steps", settings.steps),
         ("points", settings.points), ("move", settings.move),
         ("entries", settings.entries is null ? null : new JsonArray(settings.entries)),
      ];

      foreach ((string key, object? value) in given)
      {
         if (key is "move" or "entries" && value is not null && !Rules.is_set(value))
         {
            task.Remove(key);
         }
         else if (value is not null)
         {
            task[key] = JsonValues.copy(value);
         }
      }
   }
}
