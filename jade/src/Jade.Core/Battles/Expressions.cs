using System.Text.RegularExpressions;
using Jade.Core.Battles.Logic;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;

namespace Jade.Core.Battles;

/// <summary>What an expression can name.</summary>
/// <param name="inputs">Its inputs.</param>
/// <param name="constants">The constants.</param>
/// <param name="functions">The functions with their number of arguments.</param>
internal sealed record ExpressionNames(IReadOnlyList<string> inputs, IReadOnlyList<string> constants,
                                       IReadOnlyDictionary<string, int> functions)
{
   /// <summary>Every name once, inputs first.</summary>
   public List<string> words => inputs.Concat(constants).Concat(functions.Keys).Distinct().ToList();
}

/// <summary>What a part of an expression is.</summary>
internal enum ExpressionPart
{
   Number,
   Input,
   Field,
   Constant,
   Function,
   BitOperator,
   Operator,
   Unknown,
   Invalid,
}

/// <summary>A part of an expression, for its colors.</summary>
internal readonly record struct ExpressionSpan(int start, int end, ExpressionPart part);

/// <summary>The expressions of rulesets and structures: their names, their colors, their checks.</summary>
internal static partial class Expressions
{
   private const string WHERE = "expression";
   private static readonly string[] bit_operators = ["&", "|", "^", "<<", ">>", "~"];

   /// <summary>The operators from the loosest to the tightest, in one line.</summary>
   public static string precedence => string.Join(" ; ", FormulaParser.LEVELS.Append(
      [.. FormulaParser.UNARY_OPERATORS.Keys]).Select(level => string.Join(' ', level)));

   /// <summary>What is wrong with an input's name, or null.</summary>
   public static string? name_problem(string name)
   {
      return input_name().IsMatch(name) ? null
         : $"input {JsonText.repr(name)}: must be an identifier (letters, digits, _)";
   }

   /// <summary>The constants of the ruleset.</summary>
   public static List<string> constants(BattleProject project)
   {
      return project.ruleset.data.child("constants")?.Keys.ToList() ?? [];
   }

   /// <summary>What a formula can name.</summary>
   public static ExpressionNames of_formula(BattleProject project, string slot)
   {
      return new ExpressionNames(Formulas.inputs_of(project, slot), constants(project), FormulaParser.FUNCTIONS);
   }

   /// <summary>What a pipeline's step can name.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="pipeline">The pipeline.</param>
   /// <param name="before">The step; only what stands before it is known. Null: the pipeline's end.</param>
   public static ExpressionNames of_pipeline(BattleProject project, string pipeline, int? before = null)
   {
      List<string> inputs = [.. PipelineContracts.PIPELINES[pipeline].inputs];

      foreach (JsonObject step in Pipelines.shown_steps(project.ruleset, pipeline).Take(before ?? int.MaxValue)
                  .OfType<JsonObject>())
      {
         inputs.AddRange(new[] { step.text("let"), step.text("roll") }.OfType<string>()
                                                                      .Where(name => !inputs.Contains(name)));
      }

      Dictionary<string, int> functions = new(FormulaParser.FUNCTIONS.Concat(FormulaMath.HELPERS));

      foreach (string name in Formulas.named(project))
      {
         functions[name] = Formulas.arguments_of(project, name)?.Count ?? 0;
      }

      return new ExpressionNames(inputs, [.. constants(project), .. RulesetCompiler.BATTLE_CONSTANTS], functions);
   }

   /// <summary>The parts of an expression.</summary>
   public static List<ExpressionSpan> spans(string text, ExpressionNames? names = null)
   {
      List<ExpressionSpan> found = [];

      foreach (Match match in token().Matches(text))
      {
         int end = match.Index + match.Length;
         ExpressionPart part = match.Groups["number"].Success ? ExpressionPart.Number
            : match.Groups["name"].Success ? name_part(match.Value, text[end..].TrimStart().StartsWith('('), names)
            : bit_operators.Contains(match.Value) ? ExpressionPart.BitOperator
            : match.Length > 1 || FormulaParser.SINGLE_OPERATORS.Contains(match.Value) ? ExpressionPart.Operator
            : ExpressionPart.Invalid;
         found.Add(new ExpressionSpan(match.Index, end, part));
      }

      return found;
   }

   /// <summary>What is wrong with an expression, or null.</summary>
   public static string? check(string text, ExpressionNames names)
   {
      return Guarded.problem_of(() => FormulaParser.parse(
         text, names.inputs, names.constants.ToDictionary(name => name, _ => 0L), WHERE,
         names.functions.Where(one => !FormulaParser.FUNCTIONS.ContainsKey(one.Key)).ToDictionary()));
   }

   private static ExpressionPart name_part(string name, bool is_call, ExpressionNames? names)
   {
      if (is_call)
      {
         return names?.functions.ContainsKey(name) == false ? ExpressionPart.Unknown : ExpressionPart.Function;
      }

      if (names?.inputs.Contains(name) != false)
      {
         return name.StartsWith(GenerationCompiler.SPECIES_PREFIX, StringComparison.Ordinal) ? ExpressionPart.Field
            : ExpressionPart.Input;
      }

      return names.constants.Contains(name) ? ExpressionPart.Constant : ExpressionPart.Unknown;
   }

   [GeneratedRegex(@"^[A-Za-z_][A-Za-z0-9_]*\z")]
   private static partial Regex input_name();

   [GeneratedRegex(@"(?<number>[0-9]+)|(?<name>[A-Za-z_][A-Za-z0-9_]*(\.([A-Za-z_][A-Za-z0-9_]*|[0-9]+))*)" +
                   @"|<<|>>|<=|>=|==|!=|&&|\|\||\S")]
   private static partial Regex token();
}
