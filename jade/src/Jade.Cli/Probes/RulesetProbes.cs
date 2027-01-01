using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>Rulesets: checking, binding, running and writing them (the engine's tools/ruleset_compiler.py).</summary>
internal static class RulesetProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("ruleset.compile", request =>
      {
         Ruleset ruleset = RulesetCompiler.load(request.get("data"), "here");
         BoundRuleset bound = RulesetBinder.bind(ruleset, null, "here");
         return new JsonArray([.. RulesetWriter.functions(ruleset, ruleset.stat_formulas.Keys),
                               .. RulesetWriter.pipelines(bound)]);
      });
      table.add("ruleset.run", request =>
      {
         Ruleset ruleset = RulesetCompiler.load(request.get("data"), "here");
         Dictionary<string, long> values = request.child("values")!.ToDictionary(v => v.Key, v => (long)v.Value!);
         return ruleset.formula_of(request.text("formula")!).run(values);
      });
      table.add("ruleset.pipeline", request =>
      {
         BoundRuleset bound = RulesetBinder.bind(RulesetCompiler.load(request.get("data"), "here"), null, "here");
         Dictionary<string, long> values = request.child("values")!.ToDictionary(v => v.Key, v => (long)v.Value!);
         PipelineRun run = RulesetBinder.run_pipeline(bound, request.text("name")!, values,
                                                      (_, value) => value + request.integer("add", 0),
                                                      RulesetBinder.fixed_roll(request.integer("roll", 0)));
         return new JsonArray(run.variables.Select(v => (object?)new JsonArray([v.Key, v.Value])));
      });
   }
}
