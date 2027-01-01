using Jade.Core.Json;

namespace Jade.Core.Compilers.Rulesets;

/// <summary>A step a pipeline ran.</summary>
/// <param name="index">The step's place.</param>
/// <param name="kind">What it did.</param>
/// <param name="variable">The variable it set.</param>
/// <param name="value">The variable's value after it.</param>
internal readonly record struct TracedStep(int index, StepKind kind, string variable, long value);

/// <summary>What a pipeline computed.</summary>
/// <param name="outputs">Its outputs.</param>
/// <param name="variables">Every input and variable.</param>
/// <param name="trace">The steps.</param>
internal sealed record PipelineRun(OrderedDictionary<string, long> outputs, OrderedDictionary<string, long> variables,
                                   IReadOnlyList<TracedStep> trace);

/// <summary>Checks a ruleset's pipelines against a battle's numbers, and runs them.</summary>
internal static class RulesetBinder
{
   /// <summary>Checks the ruleset for a battle.</summary>
   /// <param name="ruleset">The ruleset.</param>
   /// <param name="battle">The battle's numbers, or null for neutral ones.</param>
   /// <param name="where">The ruleset's name, for messages.</param>
   public static BoundRuleset bind(Ruleset ruleset, PipelineBattle? battle, string where)
   {
      battle ??= neutral_battle(ruleset);
      Dictionary<string, long> constants = new(ruleset.constants)
      {
         ["STAT_CAP"] = battle.stat_cap, ["LEVEL_MAX"] = battle.level_max,
      };
      PipelineScope scope = new(ruleset.named_formulas, battle);
      OrderedDictionary<string, RulePoint> points = [];

      foreach ((string name, RulePoint point) in ruleset.points)
      {
         points[name] = point with
         {
            range = RulesetCompiler.check_range(point.range_spec, constants, $"{where}: points.{name}.range"),
         };
      }

      Dictionary<string, Dictionary<string, Bounds>> inputs = PipelineContracts.input_ranges(battle);
      OrderedDictionary<string, Pipeline> pipelines = [];

      foreach ((string name, Pipeline pipeline) in ruleset.pipelines)
      {
         pipelines[name] = bound(name, pipeline, inputs[name], points, constants, scope,
                                 $"{where}: pipelines.{name}");
      }

      return new BoundRuleset
      {
         constants = ruleset.constants, inputs = ruleset.inputs, formulas = ruleset.formulas,
         stat_formulas = ruleset.stat_formulas, points = points, pipelines = pipelines, battle = battle,
         pipeline_constants = constants, scope = scope,
      };
   }

   /// <summary>Runs a pipeline.</summary>
   /// <param name="ruleset">The bound ruleset.</param>
   /// <param name="name">The pipeline.</param>
   /// <param name="inputs">Its inputs' values.</param>
   /// <param name="point">Gives a point's new value from its name and the old one, or null for no change.</param>
   /// <param name="roll">Draws below a number, or null: draws are 0.</param>
   /// <param name="types">The multipliers of the target's types, or null.</param>
   public static PipelineRun run_pipeline(BoundRuleset ruleset, string name, IReadOnlyDictionary<string, long> inputs,
                                          Func<string, long, long?>? point = null, Func<long, long>? roll = null,
                                          IReadOnlyList<long>? types = null)
   {
      Pipeline pipeline = ruleset.pipelines[name];
      PipelineScope scope = ruleset.scope with { types = types };
      OrderedDictionary<string, long> values = [];

      foreach (string input in pipeline.inputs)
      {
         values[input] = inputs.TryGetValue(input, out long value) ? value : PipelineContracts.INPUT_DEFAULTS[input];
      }

      List<TracedStep> trace = [];

      for (int i = 0; i < pipeline.steps.Count; i++)
      {
         PipelineStep step = pipeline.steps[i];

         if (step.kind == StepKind.Point)
         {
            if (point?.Invoke(step.point!, values[step.variable]) is long changed)
            {
               values[step.variable] = ruleset.points[step.point!].range.clamp(changed);
            }
         }
         else
         {
            long value = FormulaMath.evaluate(step.tree!, values, ruleset.pipeline_constants, scope);
            values[step.variable] = step.kind == StepKind.Roll
               ? value <= 0 ? 0 : roll?.Invoke(value) ?? 0
               : step.range?.clamp(value) ?? value;
         }

         trace.Add(new TracedStep(i, step.kind, step.variable, values[step.variable]));
      }

      OrderedDictionary<string, long> outputs = [];

      foreach (string output in pipeline.outputs)
      {
         outputs[output] = values[output];
      }

      return new PipelineRun(outputs, values, trace);
   }

   /// <summary>A draw that gives the same number each time, held below the span.</summary>
   public static Func<long, long> fixed_roll(long value) => span => Math.Max(0, Math.Min(span - 1, value));

   private static PipelineBattle neutral_battle(Ruleset ruleset)
   {
      PipelineBattle battle = new();

      if (ruleset.inputs.TryGetValue("level", out Bounds level))
      {
         battle = battle with { level_max = new Bounds(1, RulesetLimits.BYTE_MAX).clamp(level.high) };
      }

      return ruleset.stat_formulas.Count == 0
         ? battle
         : battle with
         {
            stat_cap = new Bounds(1, RulesetLimits.U16_MAX).clamp(ruleset.stat_formulas.Values.Max(f => f.range.high)),
         };
   }

   private static Pipeline bound(string name, Pipeline pipeline, Dictionary<string, Bounds> ranges,
                                 OrderedDictionary<string, RulePoint> points,
                                 IReadOnlyDictionary<string, long> constants, PipelineScope scope, string where)
   {
      List<PipelineStep> steps = [];

      for (int i = 0; i < pipeline.steps.Count; i++)
      {
         PipelineStep step = bound_step(pipeline.steps[i], ranges, points, constants, scope, $"{where}[{i}]");
         ranges[step.variable] = step.bounds;
         steps.Add(step);
      }

      foreach ((string output, Bounds taken) in PipelineContracts.PIPELINES[name].outputs)
      {
         if (!taken.holds(ranges[output]))
         {
            throw new ManifestError($"{where}: output {output} can reach {ranges[output]}; the engine needs {taken}");
         }
      }

      return pipeline with { steps = steps, ranges = ranges };
   }

   private static PipelineStep bound_step(PipelineStep step, Dictionary<string, Bounds> ranges,
                                          OrderedDictionary<string, RulePoint> points,
                                          IReadOnlyDictionary<string, long> constants, PipelineScope scope,
                                          string where)
   {
      if (step.kind == StepKind.Point)
      {
         Bounds given = points[step.point!].range;
         Bounds have = ranges[step.variable];
         return step with { bounds = new Bounds(Math.Min(have.low, given.low), Math.Max(have.high, given.high)) };
      }

      Bounds found = FormulaBounds.of(step.tree!, ranges, constants, where, scope);

      if (step.kind == StepKind.Roll)
      {
         return found.high > RulesetLimits.DRAW_SPAN
            ? throw new ManifestError(
               $"{where}: span can reach {found.high} (at most {RulesetLimits.DRAW_SPAN})")
            : step with { bounds = new Bounds(0, Math.Max(0, found.high - 1)) };
      }

      Bounds? range = step.range_spec is JsonArray spec
         ? RulesetCompiler.check_range(spec, constants, $"{where}.range")
         : null;
      return step with { analysed = found, range = range, bounds = range?.clamp(found) ?? found };
   }
}
