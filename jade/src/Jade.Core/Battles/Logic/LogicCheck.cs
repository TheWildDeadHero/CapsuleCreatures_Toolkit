using System.Runtime.CompilerServices;
using Jade.Core.Compilers.Effects;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Logic;

/// <summary>What a handler needs of the effect machine.</summary>
/// <param name="index">Its place among the owner's members.</param>
/// <param name="stack">Places of the stack.</param>
/// <param name="events">The most events between two pauses.</param>
/// <param name="events_limit">How many it may make.</param>
/// <param name="draws">Whether it draws random numbers.</param>
/// <param name="yields">Whether it pauses.</param>
/// <param name="asks">Whether it asks the player.</param>
/// <param name="locals">Locals, with those of the subs it calls.</param>
internal sealed record HandlerBudget(int index, int stack, int events, int events_limit, bool draws, bool yields,
                                     bool asks, int locals);

/// <summary>Checks all effect logic of a battle.</summary>
internal static class LogicCheck
{
   private const string HANDLERS = "handlers";
   private static readonly ConditionalWeakTable<BattleProject, Checked> kept = [];

   /// <summary>What is wrong with the logic, in the order of its sources.</summary>
   public static IReadOnlyList<LogicProblem> problems(BattleProject project) => check(project).problems;

   /// <summary>What the handlers of an owner need, or null while the logic has mistakes.</summary>
   public static List<HandlerBudget>? budgets(BattleProject project, string owner)
   {
      if (check(project).compiler is not EffectCompiler compiler || compiler.errors.Count > 0)
      {
         return null;
      }

      (LogicSource source, int at) = LogicOwners.find(project, owner);
      Dictionary<object, EffectProgram> programs = new(ReferenceEqualityComparer.Instance);
      compiler.programs.ForEach(one => programs[one.node] = one);
      List<HandlerBudget> budgets = [];

      foreach ((int i, JsonObject handler) in source.owners[at].node.objects(HANDLERS).Index())
      {
         if (handler.ContainsKey("point"))
         {
            budgets.Add(new HandlerBudget(i, 0, 0, EffectLimits.HOOK_EVENTS, false, false, false, 0));
         }
         else if (programs.TryGetValue(handler, out EffectProgram? program))
         {
            budgets.Add(budget_of(i, program));
         }
      }

      return budgets;
   }

   /// <summary>The values an expression of an owner can have, or null when they aren't known.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="tree">The owner's syntax tree.</param>
   /// <param name="path">Where the expression is.</param>
   /// <param name="text">Another expression to look at in its place, or null.</param>
   public static Bounds? range(BattleProject project, JsonObject tree, NodePath path, string? text = null)
   {
      const int HANDLER_PATH = 2;

      if (path.count <= HANDLER_PATH || path.steps[0] is not HANDLERS)
      {
         return null;
      }

      try
      {
         JsonObject handler = (JsonObject)LogicTree.node_at(tree, path.first(HANDLER_PATH))!;
         object? expression = text is null ? LogicTree.node_at(tree, path) : LogicParts.expression(text);
         object holder = LogicTree.node_at(tree, path.parent)!;
         return EffectCompiler.range_in(LogicNames.catalog(project), handler, expression, holder);
      }
      catch (DocumentError)
      {
         return null;
      }
   }

   private static HandlerBudget budget_of(int index, EffectProgram program)
   {
      return new HandlerBudget(index, program.stack, program.events,
                               program.may_yield ? EffectLimits.STEP_EVENTS : EffectLimits.HOOK_EVENTS,
                               (program.flags & EffectProgram.DRAWS) != 0, (program.flags & EffectProgram.YIELDS) != 0,
                               (program.flags & EffectProgram.ASKS) != 0, program.locals);
   }

   private static Checked check(BattleProject project)
   {
      string now = project.revisions;

      if (!kept.TryGetValue(project, out Checked? found) || found.revisions != now)
      {
         found = check_all(project, now);
         kept.AddOrUpdate(project, found);
      }

      return found;
   }

   private static Checked check_all(BattleProject project, string revisions)
   {
      List<LogicProblem> unread = project.effects.Select(one => LogicSource.problem_of(one.Key, one.Value))
         .OfType<LogicProblem>().ToList();

      if (unread.Count > 0)
      {
         return new Checked(revisions, null, unread);
      }

      List<LogicSource> sources = LogicSource.all(project);
      Dictionary<object, (int line, int column)> places = new(ReferenceEqualityComparer.Instance);
      List<(int first, string file)> starts = [];
      int first = 0;

      foreach (LogicSource source in sources)
      {
         starts.Add((first, source.file));

         foreach ((object node, (int line, int column)) in source.positions)
         {
            places[node] = (line + first, column);
         }

         first += source.text.Count(letter => letter == '\n') + 1;
      }

      EffectCompiler compiler = EffectCompiler.compile(sources.SelectMany(one => one.owners).Select(one => one.node),
                                                       LogicNames.catalog(project), "", places);
      List<string> order = sources.Select(one => one.file).ToList();
      List<LogicProblem> all = owner_problems(project, sources);
      all.AddRange(compiler.diagnostics.Select(one => placed(one, starts)));
      return new Checked(revisions, compiler, all.OrderBy(one => order.IndexOf(one.file) is >= 0 and int at ? at
                                                                    : order.Count)
                                                 .ThenBy(one => one.line).ThenBy(one => one.column).ToList());
   }

   private static List<LogicProblem> owner_problems(BattleProject project, List<LogicSource> sources)
   {
      List<LogicProblem> problems = [];
      Dictionary<(string kind, string name), string> seen = [];

      foreach (LogicSource source in sources)
      {
         foreach (OwnerSpan span in source.owners.Select(one => one.span))
         {
            string name = JsonText.repr(span.name);

            if (seen.TryGetValue((span.kind, span.name), out string? other))
            {
               problems.Add(problem(source, span, $"{span.kind} {name} has logic twice (also in {other})"));
            }

            seen[(span.kind, span.name)] = source.file;

            if (span.kind != EffectHooks.GLOBAL && !LogicOwners.entry_names(project, span.kind).Contains(span.name))
            {
               problems.Add(problem(source, span, $"logic of an unknown {span.kind} {name} (not in the battle " +
                                                  $"manifest's {LogicOwners.list_of(span.kind)})"));
            }
         }
      }

      return problems;
   }

   private static LogicProblem problem(LogicSource source, OwnerSpan span, string message)
   {
      return new LogicProblem(source.file, span.line, 1, true, message);
   }

   private static LogicProblem placed(EffectDiagnostic one, List<(int first, string file)> starts)
   {
      (int first, string file) = starts.FindLast(start => one.line > start.first);
      return new LogicProblem(file ?? "", one.line - first, one.column, one.is_error, one.message);
   }

   private sealed record Checked(string revisions, EffectCompiler? compiler, IReadOnlyList<LogicProblem> problems);
}
