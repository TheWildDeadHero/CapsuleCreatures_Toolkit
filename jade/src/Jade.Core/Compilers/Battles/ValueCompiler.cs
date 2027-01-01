using Jade.Core.Compilers.Rulesets;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Compiles values of combinations, nurseries and calls.</summary>
/// <param name="expressions">Gets the values.</param>
/// <param name="scope">What they can read.</param>
internal sealed class ValueCompiler(List<ValueExpression> expressions, ValueScope scope)
{
   /// <summary>The most values of a battle.</summary>
   public const int MAX_EXPRESSIONS = NONE16 - 1;

   /// <summary>What the values can read.</summary>
   public ValueScope scope { get; } = scope;

   /// <summary>Compiles a value; gives its number.</summary>
   /// <param name="value">The value as it is written.</param>
   /// <param name="kind">What it is for.</param>
   /// <param name="owner">What it belongs to.</param>
   /// <param name="where">Where it stands.</param>
   public int compile(object? value, ValueKind kind, string owner, string where)
   {
      if (value is not string text || text.Trim().Length == 0)
      {
         throw new ManifestError($"{where}: an expression (the ruleset language)");
      }

      OrderedDictionary<string, ValueInput> inputs = scope.view(kind, text);
      FormulaNode tree = FormulaParser.parse(text, inputs.Keys, scope.constants, where);
      FormulaBounds.of(tree, inputs.ToDictionary(one => one.Key, one => one.Value.range), scope.constants, where);
      List<string> used = tree.used_inputs().ToList();
      expressions.Add(new ValueExpression(tree, text, owner, scope.constants,
                                          used.ToDictionary(name => name, name => inputs[name].code),
                                          used.Any(name => inputs[name].reads_field)));
      return expressions.Count <= MAX_EXPRESSIONS
         ? expressions.Count - 1
         : throw new ManifestError($"{where}: more than {MAX_EXPRESSIONS} combination expressions");
   }

   /// <summary>Compiles a value that may be a plain number.</summary>
   /// <param name="value">The value or number.</param>
   /// <param name="most">The highest number.</param>
   /// <param name="kind">What it is for.</param>
   /// <param name="owner">What it belongs to.</param>
   /// <param name="where">Where it stands.</param>
   public int compile_number(object? value, long most, ValueKind kind, string owner, string where)
   {
      return compile(value is string ? value : integer(value, 1, most, where).ToString(), kind, owner, where);
   }
}
