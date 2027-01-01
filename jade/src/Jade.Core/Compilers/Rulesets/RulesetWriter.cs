namespace Jade.Core.Compilers.Rulesets;

/// <summary>Writes a ruleset's formulas and pipelines as C++.</summary>
internal static class RulesetWriter
{
   private const string STAT_PREFIX = "stat_formula_";
   private const string VARIABLE_PREFIX = "l_";

   /// <summary>A name in capitals and small letters: "same_type" is "SameType".</summary>
   public static string camel(string name)
   {
      return string.Concat(name.Split('_').Select(part => part.Length == 0 ? "" : char.ToUpperInvariant(part[0]) +
                                                                                 part[1..]));
   }

   /// <summary>The functions of the formulas.</summary>
   /// <param name="ruleset">The ruleset.</param>
   /// <param name="stat_formulas">The stat formulas the battle uses.</param>
   public static List<string> functions(Ruleset ruleset, IEnumerable<string> stat_formulas)
   {
      List<string> lines = [];

      foreach ((string slot, Formula formula) in ruleset.formulas.Where(f => is_slot(f.Key)))
      {
         write_function(lines, slot, formula, slot, false);
      }

      List<(string function, Formula formula, bool maybe_unused)> own =
      [
         .. ruleset.named_formulas.Select(f => (FormulaCode.FORMULA_PREFIX + f.Key, f.Value, true)),
         .. stat_formulas.Distinct().Select(name => (STAT_PREFIX + name, ruleset.stat_formulas[name], false)),
      ];

      if (own.Count == 0)
      {
         return lines;
      }

      lines.AddRange(["", "namespace", "{", ""]);

      foreach ((string function, Formula formula, bool maybe_unused) in own)
      {
         write_function(lines, function, formula, formula.name, maybe_unused);
      }

      lines.AddRange(["", "} // namespace"]);
      return lines;
   }

   /// <summary>The function that computes a stat by its index.</summary>
   public static List<string> stat_dispatch(IReadOnlyList<string> stat_formulas)
   {
      string call = string.Join(", ", PipelineContracts.STAT_INPUTS);
      return
      [
         $"int32_t stat(int32_t index, {parameters(PipelineContracts.STAT_INPUTS)}) {{", "    switch (index) {",
         .. stat_formulas.Select((name, index) => $"    case {index}: return {STAT_PREFIX}{name}({call});"),
         $"    default: return {STAT_PREFIX}{stat_formulas[0]}({call});", "    }", "}",
      ];
   }

   /// <summary>The functions of the pipelines.</summary>
   public static List<string> pipelines(BoundRuleset ruleset)
   {
      List<string> lines = ["", "namespace", "{", ""];

      foreach ((string name, RulePoint point) in ruleset.points)
      {
         string sources = point.sources.Count == 0 ? "none" : string.Join(", ", point.sources);
         lines.Add($"[[maybe_unused]] constexpr uint8_t {point_constant(name)} = {point.id};   // sources: " +
                   $"{sources}; range {point.range}");
      }

      lines.AddRange(["", "} // namespace"]);

      foreach ((string name, Pipeline pipeline) in ruleset.pipelines)
      {
         write_pipeline(lines, name, pipeline, ruleset.pipeline_constants);
      }

      return lines;
   }

   private static bool is_slot(string name) => PipelineContracts.FORMULA_SLOTS.ContainsKey(name);

   private static string point_constant(string name) => $"kPoint{camel(name)}";

   private static string parameters(IEnumerable<string> names) => string.Join(", ", names.Select(n => $"int32_t {n}"));

   private static string clamped(string code, Bounds range)
   {
      return $"rules::clamp32({code}, int32_t{{{range.low}}}, int32_t{{{range.high}}})";
   }

   private static void write_function(List<string> lines, string function, Formula formula, string name,
                                      bool maybe_unused)
   {
      HashSet<string> used = formula.tree.used_inputs();
      lines.Add($"// {name} = {formula.expr}");
      lines.Add($"//   analysed {formula.bounds}, declared {formula.range} " +
                (formula.clamp_active ? "(clamp can engage)" : "(clamp never engages)"));
      lines.Add($"{(maybe_unused ? "[[maybe_unused]] " : "")}int32_t {function}({parameters(formula.inputs)}) {{");
      lines.AddRange(formula.inputs.Where(input => !used.Contains(input)).Select(input => $"    (void){input};"));
      lines.Add($"    return {clamped(FormulaCode.of(formula.tree, formula.constants), formula.range)};");
      lines.Add("}");
   }

   private static void write_pipeline(List<string> lines, string name, Pipeline pipeline,
                                      IReadOnlyDictionary<string, long> constants)
   {
      bool has_odds = pipeline.outputs.Count > 1;
      lines.Add("");
      lines.Add($"{(has_odds ? "battle::ChanceResult" : "int32_t")} {name}(battle::PipelineCtx& ctx, const " +
                $"battle::{PipelineContracts.PIPELINES[name].struct_name}& in) {{");
      Dictionary<string, string> names = pipeline.inputs.ToDictionary(input => input, input => $"in.{input}");
      HashSet<string> reads = pipeline.steps.SelectMany(step => step.tree?.used_inputs() ?? []).ToHashSet();

      if (pipeline.steps.All(step => step.kind == StepKind.Let))
      {
         lines.Add("    (void)ctx;");
      }

      if (!pipeline.inputs.Any(reads.Contains))
      {
         lines.Add("    (void)in;");
      }

      HashSet<string> declared = [];

      foreach (PipelineStep step in pipeline.steps)
      {
         string target = VARIABLE_PREFIX + step.variable;

         if (step.kind == StepKind.Point)
         {
            lines.Add($"    {target} = battle::run_point(ctx, {point_constant(step.point!)}, {target});");
            continue;
         }

         string code = FormulaCode.of(step.tree!, constants, names);

         if (step.kind == StepKind.Roll)
         {
            lines.Add($"    // {step.variable} = roll in [0, {step.expr})");
            code = $"battle::pipeline_roll(ctx, {code})";
         }
         else
         {
            lines.Add($"    // {step.variable} = {step.expr}   analysed {step.analysed}" +
                      (step.range is Bounds held ? $", clamped to {held}" : ""));
            code = step.range is Bounds range ? clamped(code, range) : code;
         }

         if (declared.Add(step.variable))
         {
            lines.Add($"    int32_t {target} = {code};");
            lines.Add($"    (void){target};");
         }
         else
         {
            lines.Add($"    {target} = {code};");
         }

         names[step.variable] = target;
      }

      List<string> outputs = pipeline.outputs.Select(output => VARIABLE_PREFIX + output).ToList();
      lines.Add(has_odds
                   ? $"    return battle::ChanceResult{{{string.Join(", ", outputs)}}};"
                   : $"    return {outputs[0]};");
      lines.Add("}");
   }
}
