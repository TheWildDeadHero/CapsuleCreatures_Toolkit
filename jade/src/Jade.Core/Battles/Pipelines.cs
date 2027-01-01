using Jade.Core.Battles.Logic;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles;

/// <summary>A compiled step of a pipeline.</summary>
internal sealed record StepRow(int index, StepKind kind, string variable, string text, Bounds bounds, Bounds? analysed,
                               Bounds? range, bool clamp_active);

/// <summary>The ruleset's pipelines and the points where logic changes their values.</summary>
internal static class Pipelines
{
   public const string KEY = "pipelines";
   public const string POINTS = "points";
   public const string LET = "let";
   public const string POINT = "point";
   public const string ROLL = "roll";
   public const string EXPRESSION = "expr";
   public const string RANGE = "range";
   public const string ON = "on";
   public const string SPAN = "span";
   public const string HOLDER = "holder";
   public const string SOURCES = "sources";

   /// <summary>What the engine does with the point that changes a hit's type.</summary>
   public const string MOVE_TYPE_NOTE =
      "reserved name: the engine runs this point on a move's type before each hit's chart and same-type checks " +
      "(move.type then reads the hit's type); a value that names no type keeps the move's own. Its handlers are " +
      "typically the move's own (source move).";

   private const string DEFAULT = "engine default";
   private const string ADVICE = "a step is {\"let\", \"expr\", \"range\"}, {\"point\", \"on\"} or {\"roll\", " +
                                 "\"span\"}";

   /// <summary>The kinds of steps.</summary>
   public static readonly IReadOnlyList<string> STEP_KINDS = [LET, POINT, ROLL];

   private static readonly Dictionary<string, string[]> step_keys = new()
   {
      [LET] = [LET, EXPRESSION, RANGE], [POINT] = [POINT, ON], [ROLL] = [ROLL, SPAN],
   };

   /// <summary>The sources a point can have.</summary>
   public static IReadOnlyList<string> point_sources =>
      [.. PipelineContracts.POINT_SOURCES, .. PipelineContracts.HOLDER_SOURCES];

   public static IReadOnlyList<string> names => PipelineContracts.PIPELINES.Keys.ToList();

   /// <summary>Whether the ruleset leaves a pipeline to the engine.</summary>
   public static bool is_engine_default(Document ruleset, string name)
   {
      return PipelineContracts.OPTIONAL_PIPELINES.ContainsKey(name) &&
             ruleset.data.child(KEY)?.ContainsKey(name) != true;
   }

   public static string default_note(string name)
   {
      return name switch
      {
         "effect_odds" => $"{DEFAULT} (plain odds)",
         "ai_score" => $"{DEFAULT} (adds nothing)",
         _ => $"{DEFAULT} (the engine's steps)",
      };
   }

   /// <summary>The steps of a pipeline, or the engine's.</summary>
   public static JsonArray shown_steps(Document ruleset, string name)
   {
      check(name);
      return ruleset.data.child(KEY)?.array(name) ??
             JsonValues.copy(PipelineContracts.OPTIONAL_PIPELINES.get(name)) as JsonArray ?? [];
   }

   /// <summary>Leaves a pipeline to the engine again.</summary>
   public static void reset(Document ruleset, string name)
   {
      check(name);

      if (!PipelineContracts.OPTIONAL_PIPELINES.ContainsKey(name))
      {
         throw new DocumentError($"{name} has no engine default: every ruleset lists it");
      }

      ruleset.data.child(KEY)?.Remove(name);
   }

   /// <summary>What a step is.</summary>
   public static string kind_of(JsonObject step)
   {
      List<string> kinds = STEP_KINDS.Where(step.ContainsKey).ToList();
      return kinds.Count == 1 ? kinds[0] : throw new DocumentError(ADVICE);
   }

   public static string text_of(JsonObject step)
   {
      return kind_of(step) switch
      {
         POINT => $"point {step.text(POINT)} on {Checks.shown(step.get(ON))}",
         ROLL => $"roll {step.text(ROLL)} in [0, {Checks.shown(step.get(SPAN))})",
         _ => $"let {step.text(LET)} = {Checks.shown(step.get(EXPRESSION))}" +
              (step.array(RANGE) is [var low, var high] ? $" [{Checks.shown(low)}, {Checks.shown(high)}]" : ""),
      };
   }

   /// <summary>Makes a step.</summary>
   /// <param name="kind">Its kind.</param>
   /// <param name="variable">The variable it sets.</param>
   /// <param name="text">The expression, the point or the span.</param>
   /// <param name="range">The range of a computed variable, or null.</param>
   public static JsonObject made(string kind, string variable, string? text, JsonArray? range = null)
   {
      if (!STEP_KINDS.Contains(kind))
      {
         throw new DocumentError($"a step kind is one of {string.Join(", ", STEP_KINDS)}");
      }

      if (!Given.is_filled(variable) || !Given.is_filled(text))
      {
         throw new DocumentError($"a {kind} step needs a variable and " +
                                 kind switch { LET => "an expression", POINT => "a point", _ => "a span" });
      }

      variable = variable.Trim();
      text = text.Trim();

      if (kind != LET)
      {
         return kind == POINT ? new JsonObject { [POINT] = text, [ON] = variable }
            : new JsonObject { [ROLL] = variable, [SPAN] = text };
      }

      JsonObject step = new() { [LET] = variable, [EXPRESSION] = text };
      step.put(RANGE, range is null ? null : checked_range(range));
      return step;
   }

   public static int add_step(Document ruleset, string pipeline, JsonObject step, int? at = null)
   {
      kind_of(step);
      return steps(ruleset, pipeline).insert(JsonValues.copy(step), at);
   }

   public static void remove_step(Document ruleset, string pipeline, int index)
   {
      step_at(ruleset, pipeline, index);
      steps(ruleset, pipeline).RemoveAt(index);
   }

   public static bool move_step(Document ruleset, string pipeline, int index, int by)
   {
      return steps(ruleset, pipeline).move(step_at(ruleset, pipeline, index), by);
   }

   public static void set_step(Document ruleset, string pipeline, int index, string key, object? value)
   {
      JsonObject step = step_at(ruleset, pipeline, index);
      string kind = kind_of(step);

      if (!step_keys[kind].Contains(key))
      {
         throw new DocumentError(
            $"a {kind} step has {string.Join(", ", step_keys[kind])}, not {JsonText.repr(key)}");
      }

      if (key == RANGE)
      {
         step.put(RANGE, value is null ? null : checked_range(value));
         return;
      }

      step[key] = Given.is_filled(value as string) ? ((string)value).Trim()
         : throw new DocumentError($"{key}: a non-empty text");
   }

   public static List<string> point_names(Document ruleset) => ruleset.data.child(POINTS)?.Keys.ToList() ?? [];

   public static JsonObject point(Document ruleset, string name)
   {
      return ruleset.data.child(POINTS)?.child(name) ?? throw new DocumentError(
         $"no point {JsonText.repr(name)} (points: {Checks.listed(point_names(ruleset))})");
   }

   public static void add_point(Document ruleset, string name, string holder = "user",
                                IReadOnlyList<string>? sources = null, JsonArray? range = null)
   {
      if (!RulesetCompiler.is_rule_name(name))
      {
         throw new DocumentError($"a point name is a lower-case identifier (got {JsonText.repr(name)})");
      }

      if (point_names(ruleset).Contains(name))
      {
         throw new DocumentError($"there is already a point {JsonText.repr(name)}");
      }

      if (point_names(ruleset).Count >= RulesetLimits.MAX_POINTS)
      {
         throw new DocumentError($"at most {RulesetLimits.MAX_POINTS} points");
      }

      Bounds usual = PipelineContracts.POINT_VALUE_RANGE;
      ruleset.data.child_or_new(POINTS)[name] = new JsonObject
      {
         [HOLDER] = checked_holder(holder), [SOURCES] = checked_sources(sources ?? []),
         [RANGE] = checked_range(range ?? new JsonArray([usual.low, usual.high])),
      };
   }

   /// <summary>The steps and the entries that use a point.</summary>
   public static List<string> point_users(BattleProject project, string name)
   {
      List<string> found = [];

      foreach ((string pipeline, object? steps) in project.ruleset.data.child(KEY) ?? [])
      {
         found.AddRange((steps as JsonArray ?? []).Index()
                        .Where(one => one.Item is JsonObject step && step.text(POINT) == name && step.ContainsKey(ON))
                        .Select(one => $"pipeline {pipeline} step {one.Index}"));
      }

      Dictionary<(string kind, string name), List<string>> logic = LogicOwners.member_names(project);

      foreach ((string list, string kind) in LogicReferences.POINT_OWNERS)
      {
         foreach (JsonObject one in project.data_of(list).objects(list))
         {
            string owner = one.text(Given.NAME) ?? "";

            if (one.objects("handlers").Any(handler => handler.text(POINT) == name) ||
                logic.GetValueOrDefault((kind, owner))?.Contains(name) == true)
            {
               found.Add($"{kind} {owner}");
            }
         }
      }

      return found;
   }

   public static void remove_point(BattleProject project, string name)
   {
      point(project.ruleset, name);
      List<string> users = point_users(project, name);

      if (users.Count > 0)
      {
         throw new DocumentError(
            $"point {JsonText.repr(name)} is still used by: {string.Join(", ", users.Take(Given.SHOWN_USERS))}");
      }

      project.ruleset.data.child(POINTS)!.Remove(name);
   }

   public static void set_holder(Document ruleset, string name, string holder)
   {
      point(ruleset, name)[HOLDER] = checked_holder(holder);
   }

   public static void set_sources(Document ruleset, string name, IReadOnlyList<string> sources)
   {
      point(ruleset, name)[SOURCES] = checked_sources(sources);
   }

   public static void set_range(Document ruleset, string name, JsonArray range)
   {
      point(ruleset, name)[RANGE] = checked_range(range);
   }

   public static void add_source(Document ruleset, string name, string source)
   {
      set_sources(ruleset, name, [.. point(ruleset, name).texts(SOURCES), source]);
   }

   public static void remove_source(Document ruleset, string name, string source)
   {
      sources_with(ruleset, name, source).Remove(source);
   }

   public static bool move_source(Document ruleset, string name, string source, int by)
   {
      JsonArray list = sources_with(ruleset, name, source);
      int from = list.IndexOf(source);
      int to = from + by;

      if (to < 0 || to >= list.Count)
      {
         return false;
      }

      (list[from], list[to]) = (list[to], list[from]);
      return true;
   }

   /// <summary>The ruleset bound to its battle, or alone while the battle does not compile.</summary>
   public static (BoundRuleset? bound, bool is_own, string? problem) bound(BattleProject project)
   {
      (BattleInfo? battle, string? problem) = project.compile();

      if (battle is not null)
      {
         return (battle.pipelines, true, null);
      }

      string file = Path.GetFileName(project.ruleset.path);

      try
      {
         return (RulesetBinder.bind(RulesetCompiler.load(Manifests.strip(project.ruleset.data), file), null, file),
                 false, problem);
      }
      catch (ManifestError error)
      {
         return (null, false, error.Message);
      }
   }

   /// <summary>A pipeline's steps with the ranges they reach.</summary>
   public static (List<StepRow> rows, string? problem, bool is_own) report(BattleProject project, string name)
   {
      check(name);
      (BoundRuleset? ruleset, bool is_own, string? problem) = bound(project);
      return (ruleset?.pipelines[name].steps.Select((step, i) => new StepRow(
                 i, step.kind, step.variable, text_of(step), step.bounds,
                 step.kind == StepKind.Let ? step.analysed : null, step.range, step.clamp_active)).ToList() ?? [],
              problem, is_own);
   }

   public static string text_of(PipelineStep step)
   {
      return step.kind switch
      {
         StepKind.Point => $"point {step.point} on {step.variable}",
         StepKind.Roll => $"roll {step.variable} in [0, {step.expr})",
         _ => $"let {step.variable} = {step.expr}",
      };
   }

   private static void check(string name)
   {
      if (!PipelineContracts.PIPELINES.ContainsKey(name))
      {
         throw new DocumentError($"unknown pipeline {JsonText.repr(name)} (pipelines: {string.Join(", ", names)})");
      }
   }

   // The live steps; the engine's own are written into the ruleset first.
   private static JsonArray steps(Document ruleset, string name)
   {
      JsonArray given = shown_steps(ruleset, name);
      JsonObject pipelines = ruleset.data.child_or_new(KEY);

      if (!ReferenceEquals(pipelines.get(name), given))
      {
         pipelines[name] = given;
      }

      return given;
   }

   private static JsonObject step_at(Document ruleset, string pipeline, int index)
   {
      JsonArray list = steps(ruleset, pipeline);
      return index >= 0 && index < list.Count ? list[index] as JsonObject ?? throw new DocumentError(ADVICE)
         : throw new DocumentError(list.Count == 0 ? $"pipeline {pipeline} is empty"
                                      : $"pipeline {pipeline} has no step {index} (steps 0 to {list.Count - 1})");
   }

   private static JsonArray sources_with(Document ruleset, string name, string source)
   {
      JsonArray? list = point(ruleset, name).array(SOURCES);
      return list?.Contains(source) == true ? list
         : throw new DocumentError($"point {name} has no source {JsonText.repr(source)}");
   }

   private static string checked_holder(string holder)
   {
      return PipelineContracts.HOLDERS.Contains(holder) ? holder
         : throw new DocumentError($"holder: one of {string.Join(", ", PipelineContracts.HOLDERS)}");
   }

   private static JsonArray checked_sources(IReadOnlyList<string> sources)
   {
      if (!sources.All(point_sources.Contains))
      {
         throw new DocumentError($"sources are a list of {string.Join(", ", point_sources)}");
      }

      return sources.Distinct().Count() == sources.Count ? new JsonArray(sources)
         : throw new DocumentError("a source is listed twice");
   }

   private static JsonArray checked_range(object range)
   {
      return range is JsonArray { Count: Checks.PAIR } ends && ends.All(end => end is long or string)
         ? new JsonArray(ends) : throw new DocumentError("a range is [lo, hi] (integers or constant names)");
   }
}
