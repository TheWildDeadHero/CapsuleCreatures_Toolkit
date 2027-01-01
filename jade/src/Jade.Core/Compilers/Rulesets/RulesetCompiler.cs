using System.Numerics;
using System.Text.RegularExpressions;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Core.Compilers.Rulesets.PipelineContracts;

namespace Jade.Core.Compilers.Rulesets;

/// <summary>Checks rulesets (capsule.ruleset/2): formulas, points and pipelines.</summary>
internal static partial class RulesetCompiler
{
   /// <summary>The schema of a ruleset.</summary>
   public const string SCHEMA = "capsule.ruleset/2";

   private const int RANGE_ENDS = 2;
   private const int FIRST_GROWN_LEVEL = 2;

   private const string PP_MAX_RETIRED =
      "the pp_max slot is gone: a move resource's \"max\" names a formula of (base, raises); declare it as a named " +
      "formula, e.g. \"pp_max\": {\"args\": [\"pp_base\", \"pp_ups\"], \"expr\": ..., \"range\": ...} " +
      "(tools/battle_resources.py migrates a battle)";

   /// <summary>Constants that come from the battle's rules, with a stand-in value until a battle is bound.</summary>
   public static readonly IReadOnlyList<string> BATTLE_CONSTANTS = ["STAT_CAP", "LEVEL_MAX"];

   private static readonly HashSet<string> keys =
      ["schema", "id", "constants", "inputs", "formulas", "stat_formulas", "points", "pipelines"];

   private static readonly HashSet<string> formula_keys = ["expr", "range", "args"];

   private static readonly HashSet<string> point_keys = ["holder", "sources", "range", "combine"];

   private static readonly Dictionary<string, (StepKind kind, string[] allowed)> step_kinds = new()
   {
      ["let"] = (StepKind.Let, ["let", "expr", "range"]), ["point"] = (StepKind.Point, ["point", "on"]),
      ["roll"] = (StepKind.Roll, ["roll", "span"]),
   };

   /// <summary>Whether a text can name a formula, a stat formula, a point or a variable.</summary>
   public static bool is_rule_name(string name) => rule_name().IsMatch(name);

   /// <summary>Checks a ruleset.</summary>
   /// <param name="given">The parsed manifest without editor data.</param>
   /// <param name="where">Its name, for messages.</param>
   public static Ruleset load(object? given, string where)
   {
      if (given is not JsonObject data)
      {
         throw new ManifestError($"{where}: must be an object");
      }

      refuse_unknown(data, keys, where);

      if (data.text("schema") != SCHEMA)
      {
         throw new ManifestError($"{where}: schema must be {SCHEMA}");
      }

      OrderedDictionary<string, long> constants = constants_of(section(data, "constants"), where);
      Dictionary<string, Bounds> ranges = inputs_of(section(data, "inputs"), where);
      OrderedDictionary<string, Formula> formulas = formulas_of(section(data, "formulas"), constants, ranges, where);
      OrderedDictionary<string, Formula> stat_formulas = [];

      if (Checks.is_true(data.get("stat_formulas")) && data.child("stat_formulas") is null)
      {
         throw new ManifestError($"{where}: stat_formulas must be an object {{name: formula}}");
      }

      foreach ((string name, object? spec) in data.child("stat_formulas") ?? [])
      {
         if (!is_rule_name(name) || FORMULA_SLOTS.ContainsKey(name))
         {
            throw new ManifestError($"{where}: stat formula {JsonText.repr(name)}: a lower-case identifier that is " +
                                    "not a slot name");
         }

         stat_formulas[name] = formula(name, spec, STAT_INPUTS, constants, ranges,
                                       $"{where}: stat_formulas.{name}");
      }

      Dictionary<string, long> names = new(constants);

      foreach (string name in BATTLE_CONSTANTS)
      {
         names[name] = 0;
      }

      OrderedDictionary<string, RulePoint> points = points_of(or_empty(data.get("points")), names,
                                                              $"{where}: points");
      Dictionary<string, int> functions = new(FormulaMath.HELPERS);

      foreach ((string name, Formula made) in formulas.Where(f => !FORMULA_SLOTS.ContainsKey(f.Key)))
      {
         functions[name] = made.inputs.Count;
      }

      return new Ruleset
      {
         constants = constants, inputs = ranges, formulas = formulas, stat_formulas = stat_formulas, points = points,
         pipelines = pipelines_of(or_empty(data.get("pipelines")), names, points, functions, $"{where}: pipelines"),
      };
   }

   /// <summary>A range given as [lowest, highest], each a number or a constant's name.</summary>
   /// <param name="given">The range.</param>
   /// <param name="constants">The constants.</param>
   /// <param name="where">Where it stands.</param>
   /// <param name="ordered">Whether the ends are known already and must be in order.</param>
   public static Bounds check_range(object? given, IReadOnlyDictionary<string, long> constants, string where,
                                    bool ordered = true)
   {
      if (given is not JsonArray { Count: RANGE_ENDS } ends)
      {
         throw new ManifestError($"{where}: range must be [lo, hi]");
      }

      List<BigInteger> found = ends.Select(end => end switch
      {
         string name when constants.TryGetValue(name, out long value) => value,
         long number => number,
         BigInteger big => big,
         _ => throw new ManifestError(
            $"{where}: range bounds are integers or constant names ({JsonText.repr(end)})"),
      }).ToList();

      if (ordered && found[0] > found[1])
      {
         throw new ManifestError($"{where}: range must be [lo, hi] with lo <= hi");
      }

      return found[0] < int.MinValue || found[1] > int.MaxValue
         ? throw new ManifestError($"{where}: range outside int32")
         : new Bounds((long)found[0], (long)BigInteger.Max(found[1], long.MinValue));
   }

   /// <summary>The experience each level needs, from a formula in n; it never falls.</summary>
   /// <param name="text">The formula.</param>
   /// <param name="constants">The ruleset's constants.</param>
   /// <param name="levels">The highest level.</param>
   /// <param name="where">Where it stands.</param>
   /// <param name="most">The most experience a creature can have.</param>
   public static List<long> growth_table(object? text, IReadOnlyDictionary<string, long> constants, long levels,
                                         string where, long most = int.MaxValue)
   {
      FormulaNode tree = FormulaParser.parse(text, ["n"], constants, where);
      FormulaBounds.of(tree, new Dictionary<string, Bounds> { ["n"] = new(1, levels) }, constants, where);
      List<long> table = [0, 0];
      Bounds stored = new(0, most);

      for (long level = FIRST_GROWN_LEVEL; level <= levels; level++)
      {
         long needed = FormulaMath.evaluate(tree, new Dictionary<string, long> { ["n"] = level }, constants);
         table.Add(Math.Max(stored.clamp(needed), table[^1]));
      }

      return table;
   }

   /// <summary>A section that must be an object; one left out or empty is an empty one.</summary>
   private static JsonObject section(JsonObject data, string key)
   {
      return or_empty(data.get(key)) as JsonObject ?? throw new ManifestError($"{key} must be an object");
   }

   private static object? or_empty(object? value) => Checks.is_true(value) ? value : new JsonObject();

   private static void refuse_unknown(JsonObject given, IReadOnlySet<string> allowed, string where)
   {
      List<string> unknown = given.Keys.Where(key => !allowed.Contains(key)).Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new ManifestError($"{where}: unknown key(s) {string.Join(", ", unknown)}");
      }
   }

   private static OrderedDictionary<string, long> constants_of(JsonObject given, string where)
   {
      OrderedDictionary<string, long> constants = [];

      foreach ((string name, object? value) in given)
      {
         if (!constant_name().IsMatch(name))
         {
            throw new ManifestError($"{where}: constant names are upper case ({JsonText.repr(name)})");
         }

         if (BATTLE_CONSTANTS.Contains(name))
         {
            throw new ManifestError($"{where}: constant {name} comes from the battle rules");
         }

         constants[name] = value is long and >= int.MinValue and <= int.MaxValue
            ? (long)value
            : throw new ManifestError($"{where}: constant {name} must be an int32");
      }

      return constants;
   }

   private static Dictionary<string, Bounds> inputs_of(JsonObject given, string where)
   {
      Dictionary<string, Bounds> ranges = [];

      foreach ((string name, object? value) in given)
      {
         if (!input_name().IsMatch(name))
         {
            throw new ManifestError($"{where}: input {JsonText.repr(name)}: must be an identifier (letters, digits, " +
                                    "_)");
         }

         ranges[name] = value is JsonArray { Count: RANGE_ENDS } ends && whole(ends[0]) is long low &&
                        whole(ends[1]) is long high && low <= high
            ? new Bounds(low, high)
            : throw new ManifestError($"{where}: input {name}: range must be [lo, hi]");
      }

      return ranges;
   }

   /// <summary>A whole number, or null; true and false count as 1 and 0, as in the engine's tools.</summary>
   private static long? whole(object? value) => value is bool flag ? flag ? 1 : 0 : value as long?;

   private static OrderedDictionary<string, Formula> formulas_of(JsonObject given,
                                                                 IReadOnlyDictionary<string, long> constants,
                                                                 IReadOnlyDictionary<string, Bounds> ranges,
                                                                 string where)
   {
      bool has_arguments(string name) => given.child(name)?.ContainsKey("args") == true;

      if (given.ContainsKey("pp_max") && !has_arguments("pp_max"))
      {
         throw new ManifestError($"{where}: {PP_MAX_RETIRED}");
      }

      List<string> unknown = given.Keys.Where(name => !FORMULA_SLOTS.ContainsKey(name) && !has_arguments(name))
                                  .Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new ManifestError($"{where}: unknown formula slot(s) {string.Join(", ", unknown)} (slots: " +
                                 $"{string.Join(", ", FORMULA_SLOTS.Keys)}; a named formula declares \"args\")");
      }

      List<string> missing = FORMULA_SLOTS.Keys.Where(slot => !given.ContainsKey(slot)).ToList();

      if (missing.Count > 0)
      {
         throw new ManifestError($"{where}: missing formula(s) {string.Join(", ", missing)}");
      }

      OrderedDictionary<string, Formula> made = [];

      foreach ((string slot, IReadOnlyList<string> inputs) in FORMULA_SLOTS)
      {
         made[slot] = formula(slot, given[slot], inputs, constants, ranges, $"{where}: {slot}");
      }

      foreach ((string name, object? spec) in given)
      {
         if (FORMULA_SLOTS.ContainsKey(name))
         {
            if (has_arguments(name))
            {
               throw new ManifestError($"{where}: {name}: a slot's inputs are fixed (no \"args\")");
            }

            continue;
         }

         string place = $"{where}: {name}";

         if (!is_rule_name(name) || FormulaParser.FUNCTIONS.ContainsKey(name) || FormulaMath.HELPERS.ContainsKey(name))
         {
            throw new ManifestError($"{place}: a named formula is a lower-case identifier that is not a function name");
         }

         if (((JsonObject)spec!).array("args") is not JsonArray arguments || arguments.Any(a => a is not string) ||
             arguments.Distinct().Count() != arguments.Count)
         {
            throw new ManifestError($"{place}: args must be a list of distinct input names");
         }

         made[name] = formula(name, spec, arguments.Cast<string>().ToList(), constants, ranges, place);
      }

      return made;
   }

   private static Formula formula(string name, object? given, IReadOnlyList<string> inputs,
                                  IReadOnlyDictionary<string, long> constants,
                                  IReadOnlyDictionary<string, Bounds> ranges, string where)
   {
      if (given is not JsonObject spec || spec.Keys.Any(key => !formula_keys.Contains(key)) ||
          !spec.ContainsKey("expr") || !spec.ContainsKey("range"))
      {
         throw new ManifestError($"{where}: a formula is {{\"expr\": text, \"range\": [lo, hi]}}");
      }

      Bounds range = check_range(spec["range"], new Dictionary<string, long>(), where);

      if (inputs.FirstOrDefault(input => !ranges.ContainsKey(input)) is string missing)
      {
         throw new ManifestError($"{where}: input {JsonText.repr(missing)} needs a range in \"inputs\"");
      }

      FormulaNode tree = FormulaParser.parse(spec["expr"], inputs, constants, where);
      return new Formula
      {
         name = name, inputs = inputs, tree = tree, expr = spec.text("expr")!, range = range,
         bounds = FormulaBounds.of(tree, ranges, constants, where),
         ranges = inputs.ToDictionary(input => input, input => ranges[input]), constants = constants,
      };
   }

   private static OrderedDictionary<string, RulePoint> points_of(object? given,
                                                                 IReadOnlyDictionary<string, long> constants,
                                                                 string where)
   {
      if (given is not JsonObject specs)
      {
         throw new ManifestError($"{where}: points must be an object {{name: point}}");
      }

      if (specs.Count > RulesetLimits.MAX_POINTS)
      {
         throw new ManifestError($"{where}: at most {RulesetLimits.MAX_POINTS} points");
      }

      OrderedDictionary<string, RulePoint> points = [];

      foreach ((string name, object? spec) in specs)
      {
         points[name] = point(name, spec, points.Count, constants, $"{where}.{name}");
      }

      return points;
   }

   private static RulePoint point(string name, object? given, int id, IReadOnlyDictionary<string, long> constants,
                                  string where)
   {
      if (!is_rule_name(name))
      {
         throw new ManifestError($"{where}: a point name is a lower-case identifier");
      }

      if (given is not JsonObject spec || spec.Keys.Any(key => !point_keys.Contains(key)) ||
          !spec.ContainsKey("range"))
      {
         throw new ManifestError($"{where}: a point is {{\"holder\", \"sources\": [...], \"range\": [lo, hi]}}");
      }

      if (spec.ContainsKey("combine"))
      {
         throw new ManifestError($"{where}: \"combine\" is reserved (points combine sequentially)");
      }

      if (spec.get("holder", "user") is not string holder || !HOLDERS.Contains(holder))
      {
         throw new ManifestError($"{where}: holder must be one of {string.Join(", ", HOLDERS)}");
      }

      if (spec.get("sources", new JsonArray()) is not JsonArray sources ||
          sources.Count > RulesetLimits.MAX_POINT_SOURCES)
      {
         throw new ManifestError($"{where}: sources must be a list of at most {RulesetLimits.MAX_POINT_SOURCES}");
      }

      List<string> resolved = sources.Select(source => resolve_source(source, holder, $"{where}.sources")).ToList();

      if (resolved.Distinct().Count() != resolved.Count)
      {
         throw new ManifestError($"{where}: a source is listed twice");
      }

      check_range(spec["range"], constants, $"{where}.range", false);
      return new RulePoint { id = id, holder = holder, sources = resolved, range_spec = spec.array("range")! };
   }

   /// <summary>A source's full name ("passive" is the holder's own).</summary>
   private static string resolve_source(object? given, string holder, string where)
   {
      string? name = given as string;

      if (name is not null && HOLDER_SOURCES.Contains(name))
      {
         name = $"{(holder == "target" ? "target" : "user")}.{name}";
      }

      return name is not null && POINT_SOURCES.Contains(name)
         ? name
         : throw new ManifestError($"{where}: unknown source {JsonText.repr(name ?? given)} (sources: " +
                                   $"{string.Join(", ", POINT_SOURCES)}; {string.Join(", ", HOLDER_SOURCES)} mean " +
                                   "the holder's)");
   }

   private static OrderedDictionary<string, Pipeline> pipelines_of(object? given,
                                                                   IReadOnlyDictionary<string, long> constants,
                                                                   OrderedDictionary<string, RulePoint> points,
                                                                   IReadOnlyDictionary<string, int> functions,
                                                                   string where)
   {
      if (given is not JsonObject specs)
      {
         throw new ManifestError($"{where}: pipelines must be an object {{name: [steps]}}");
      }

      List<string> unknown = specs.Keys.Where(name => !PIPELINES.ContainsKey(name)).Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new ManifestError($"{where}: unknown pipeline(s) {string.Join(", ", unknown)} (pipelines: " +
                                 $"{string.Join(", ", PIPELINES.Keys)})");
      }

      List<string> missing = PIPELINES.Keys.Where(name => !specs.ContainsKey(name) &&
                                                         !OPTIONAL_PIPELINES.ContainsKey(name)).ToList();

      if (missing.Count > 0)
      {
         throw new ManifestError($"{where}: missing pipeline(s) {string.Join(", ", missing)}");
      }

      OrderedDictionary<string, Pipeline> made = [];

      foreach ((string name, PipelineContract contract) in PIPELINES)
      {
         made[name] = pipeline(name, contract, specs.get(name, OPTIONAL_PIPELINES.get(name)), constants, points,
                               functions, $"{where}.{name}");
      }

      return made;
   }

   private static Pipeline pipeline(string name, PipelineContract contract, object? given,
                                    IReadOnlyDictionary<string, long> constants,
                                    OrderedDictionary<string, RulePoint> points,
                                    IReadOnlyDictionary<string, int> functions, string where)
   {
      if (given is not JsonArray specs)
      {
         throw new ManifestError($"{where}: a pipeline is a list of steps");
      }

      List<string> known = [.. contract.inputs];
      List<PipelineStep> steps = [];

      for (int i = 0; i < specs.Count; i++)
      {
         steps.Add(step(name, contract, specs[i], known, constants, points, functions, $"{where}[{i}]"));
      }

      foreach (string output in contract.outputs.Keys)
      {
         if (!known.Contains(output) || contract.inputs.Contains(output))
         {
            throw new ManifestError($"{where}: needs a step that sets the output {JsonText.repr(output)}");
         }
      }

      return new Pipeline { steps = steps, inputs = contract.inputs, outputs = contract.outputs.Keys.ToList() };
   }

   private static PipelineStep step(string pipeline, PipelineContract contract, object? given, List<string> known,
                                    IReadOnlyDictionary<string, long> constants,
                                    OrderedDictionary<string, RulePoint> points,
                                    IReadOnlyDictionary<string, int> functions, string where)
   {
      JsonObject? spec = given as JsonObject;
      List<string> kinds = step_kinds.Keys.Where(key => spec?.ContainsKey(key) == true).ToList();

      if (spec is null || kinds.Count != 1)
      {
         throw new ManifestError($"{where}: a step is {{\"let\", \"expr\", \"range\"}}, {{\"point\", \"on\"}} or " +
                                 "{\"roll\", \"span\"}");
      }

      string key = kinds[0];
      (StepKind kind, string[] allowed) = step_kinds[key];
      refuse_unknown(spec, allowed.ToHashSet(), where);

      if (kind == StepKind.Point && !contract.has_points)
      {
         throw new ManifestError($"{where}: {pipeline} runs out of battle (on the lead): it has no point steps");
      }

      if (kind == StepKind.Point)
      {
         if (spec["point"] is not string point || !points.ContainsKey(point))
         {
            throw new ManifestError($"{where}: unknown point {JsonText.repr(spec["point"])}");
         }

         return spec.get("on") is string on && known.Contains(on) && !contract.inputs.Contains(on)
            ? new PipelineStep { kind = kind, point = point, variable = on }
            : throw new ManifestError($"{where}: \"on\" names a variable set by an earlier let or roll (not an " +
                                      "input)");
      }

      if (spec[key] is not string variable || !is_rule_name(variable))
      {
         throw new ManifestError($"{where}: a variable name is a lower-case identifier");
      }

      if (contract.inputs.Contains(variable))
      {
         throw new ManifestError($"{where}: {JsonText.repr(variable)} is an input of the pipeline");
      }

      object? text = spec.get(kind == StepKind.Let ? "expr" : "span");
      FormulaNode tree = FormulaParser.parse(text, known, constants, where, functions);

      if (spec.ContainsKey("range"))
      {
         check_range(spec["range"], constants, $"{where}.range", false);
      }

      if (!known.Contains(variable))
      {
         known.Add(variable);
      }

      return new PipelineStep
      {
         kind = kind, variable = variable, expr = (string)text!, tree = tree, range_spec = spec.array("range"),
      };
   }

   [GeneratedRegex(@"^[a-z][a-z0-9_]*\z")]
   private static partial Regex rule_name();

   [GeneratedRegex(@"^[A-Z][A-Z0-9_]*\z")]
   private static partial Regex constant_name();

   [GeneratedRegex(@"^[A-Za-z_][A-Za-z0-9_]*\z")]
   private static partial Regex input_name();
}
