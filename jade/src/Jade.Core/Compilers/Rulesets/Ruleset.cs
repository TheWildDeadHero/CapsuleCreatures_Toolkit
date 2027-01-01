using Jade.Core.Json;

namespace Jade.Core.Compilers.Rulesets;

/// <summary>A checked formula.</summary>
internal sealed class Formula
{
   /// <summary>Its name.</summary>
   public required string name { get; init; }

   /// <summary>The names of its inputs.</summary>
   public required IReadOnlyList<string> inputs { get; init; }

   /// <summary>Its syntax tree.</summary>
   public required FormulaNode tree { get; init; }

   /// <summary>Its text.</summary>
   public required string expr { get; init; }

   /// <summary>The range its value is held to.</summary>
   public required Bounds range { get; init; }

   /// <summary>The range its value can reach before that.</summary>
   public required Bounds bounds { get; init; }

   /// <summary>The inputs' declared ranges.</summary>
   public required IReadOnlyDictionary<string, Bounds> ranges { get; init; }

   /// <summary>The ruleset's constants.</summary>
   public required IReadOnlyDictionary<string, long> constants { get; init; }

   /// <summary>Whether the declared range cuts values off.</summary>
   public bool clamp_active => !range.holds(bounds);

   /// <summary>The formula's value.</summary>
   /// <param name="values">A value per input, in their order.</param>
   /// <param name="with">Other constants than the ruleset's, or null.</param>
   public long run(IEnumerable<long> values, IReadOnlyDictionary<string, long>? with = null)
   {
      return run(inputs.Zip(values).ToDictionary(pair => pair.First, pair => pair.Second), with);
   }

   /// <summary>The formula's value.</summary>
   public long run(IReadOnlyDictionary<string, long> values, IReadOnlyDictionary<string, long>? with = null)
   {
      return range.clamp(FormulaMath.evaluate(tree, values, with ?? constants));
   }
}

/// <summary>A point: a place in a pipeline where the owners of effect logic may change a value.</summary>
internal sealed record RulePoint
{
   /// <summary>Its number.</summary>
   public required int id { get; init; }

   /// <summary>Whose handlers run: "user", "target" or "self".</summary>
   public required string holder { get; init; }

   /// <summary>Which owners' handlers run, in order.</summary>
   public required IReadOnlyList<string> sources { get; init; }

   /// <summary>The value's range as the ruleset states it (numbers or constants).</summary>
   public required JsonArray range_spec { get; init; }

   /// <summary>The value's range, known once a battle is bound.</summary>
   public Bounds range { get; init; }
}

/// <summary>What a step of a pipeline does.</summary>
internal enum StepKind
{
   /// <summary>Computes a variable.</summary>
   Let,

   /// <summary>Lets handlers change a variable.</summary>
   Point,

   /// <summary>Draws a random number.</summary>
   Roll,
}

/// <summary>A step of a pipeline.</summary>
internal sealed record PipelineStep
{
   /// <summary>What it does.</summary>
   public required StepKind kind { get; init; }

   /// <summary>The variable it sets.</summary>
   public required string variable { get; init; }

   /// <summary>The point's name, or null.</summary>
   public string? point { get; init; }

   /// <summary>The text of its expression, or null for a point.</summary>
   public string? expr { get; init; }

   /// <summary>The expression, or null for a point.</summary>
   public FormulaNode? tree { get; init; }

   /// <summary>The range the variable is held to, as the ruleset states it, or null.</summary>
   public JsonArray? range_spec { get; init; }

   /// <summary>The same as numbers, once a battle is bound.</summary>
   public Bounds? range { get; init; }

   /// <summary>The range the expression reaches, once a battle is bound.</summary>
   public Bounds analysed { get; init; }

   /// <summary>The range of the variable after the step, once a battle is bound.</summary>
   public Bounds bounds { get; init; }

   /// <summary>Whether its declared range cuts values off.</summary>
   public bool clamp_active => range is Bounds held && !held.holds(analysed);
}

/// <summary>A pipeline: the steps that compute damage, speed, odds and the like.</summary>
internal sealed record Pipeline
{
   /// <summary>Its steps.</summary>
   public required IReadOnlyList<PipelineStep> steps { get; init; }

   /// <summary>What the engine passes in.</summary>
   public required IReadOnlyList<string> inputs { get; init; }

   /// <summary>The variables the engine reads.</summary>
   public required IReadOnlyList<string> outputs { get; init; }

   /// <summary>The variables' ranges after the last step, once a battle is bound.</summary>
   public IReadOnlyDictionary<string, Bounds> ranges { get; init; } = new Dictionary<string, Bounds>();
}

/// <summary>A checked ruleset.</summary>
internal record Ruleset
{
   /// <summary>Its constants.</summary>
   public required IReadOnlyDictionary<string, long> constants { get; init; }

   /// <summary>The inputs' ranges.</summary>
   public required IReadOnlyDictionary<string, Bounds> inputs { get; init; }

   /// <summary>The engine's formulas, then the named ones.</summary>
   public required OrderedDictionary<string, Formula> formulas { get; init; }

   /// <summary>The stats' formulas.</summary>
   public required OrderedDictionary<string, Formula> stat_formulas { get; init; }

   /// <summary>The points.</summary>
   public required OrderedDictionary<string, RulePoint> points { get; init; }

   /// <summary>The pipelines.</summary>
   public required OrderedDictionary<string, Pipeline> pipelines { get; init; }

   /// <summary>The formulas the ruleset names itself.</summary>
   public OrderedDictionary<string, Formula> named_formulas => new(
      formulas.Where(entry => !PipelineContracts.FORMULA_SLOTS.ContainsKey(entry.Key)));

   /// <summary>A formula of any kind.</summary>
   public Formula formula_of(string name) => formulas.TryGetValue(name, out Formula? found) ? found
      : stat_formulas[name];
}

/// <summary>A ruleset checked against a battle's numbers.</summary>
internal sealed record BoundRuleset : Ruleset
{
   /// <summary>The battle's numbers.</summary>
   public required PipelineBattle battle { get; init; }

   /// <summary>The constants with those of the battle.</summary>
   public required IReadOnlyDictionary<string, long> pipeline_constants { get; init; }

   /// <summary>What the pipelines' helpers read.</summary>
   public required PipelineScope scope { get; init; }
}
