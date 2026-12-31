namespace Jade.Core.Compilers.Rulesets;

/// <summary>Writes formulas as C++.</summary>
internal static class FormulaCode
{
   /// <summary>What a named formula's function starts with.</summary>
   public const string FORMULA_PREFIX = "formula_";

   private const string CONTEXT_HELPER = "type_scale";

   /// <summary>The engine's functions behind the pipelines' helpers.</summary>
   private static readonly Dictionary<string, string> helpers = new()
   {
      ["staged"] = "battle::pipeline_staged", ["accuracy_staged"] = "battle::pipeline_accuracy_staged",
      ["stage_scale"] = "battle::pipeline_stage_scale", ["crit_chance"] = "battle::pipeline_crit_chance",
      ["crit_out_of"] = "battle::pipeline_crit_out_of", ["mulq8"] = "rules::mulq8", ["pow2"] = "rules::pow2",
      [CONTEXT_HELPER] = "battle::pipeline_type_scale",
   };

   /// <summary>A tree as a C++ expression.</summary>
   /// <param name="node">The tree.</param>
   /// <param name="constants">The constants' values.</param>
   /// <param name="names">C++ names of inputs and variables called otherwise, or null.</param>
   public static string of(FormulaNode node, IReadOnlyDictionary<string, long> constants,
                           IReadOnlyDictionary<string, string>? names = null)
   {
      string code(FormulaNode part) => of(part, constants, names);

      switch (node)
      {
         case NumberNode number:
            return $"int32_t{{{number.value}}}";

         case VariableNode variable:
            return names?.GetValueOrDefault(variable.name) ?? variable.name;

         case ConstantNode constant:
            return $"int32_t{{{constants[constant.name]}}}";

         case UnaryNode unary:
            return unary.kind switch
            {
               UnaryKind.Negate => $"(-{code(unary.value)})",
               UnaryKind.Not => $"int32_t({code(unary.value)} == 0)",
               _ => $"(~{code(unary.value)})",
            };

         case BinaryNode binary:
            string a = code(binary.left);
            string b = code(binary.right);
            return binary.op switch
            {
               "&&" or "||" => $"int32_t(({a} != 0) {binary.op} ({b} != 0))",
               "<" or "<=" or ">" or ">=" or "==" or "!=" => $"int32_t({a} {binary.op} {b})",
               _ => $"({a} {binary.op} {b})",
            };

         case CallNode call:
            return call_code(call.name, call.arguments.Select(code).ToList());

         default:
            throw new InvalidOperationException(node.ToString());
      }
   }

   private static string call_code(string name, List<string> arguments)
   {
      string all = string.Join(", ", arguments);
      return name switch
      {
         "if" => $"(({arguments[0]}) != 0 ? ({arguments[1]}) : ({arguments[2]}))",
         "clamp" or "min" or "max" or "abs" => $"rules::{name}32({all})",
         "isqrt" or "isqrt_ceil" => $"rules::{name}({all})",
         CONTEXT_HELPER => $"{helpers[name]}(ctx, {all})",
         _ => $"{helpers.GetValueOrDefault(name) ?? FORMULA_PREFIX + name}({all})",
      };
   }
}
