using static Jade.Core.Compilers.Rulesets.RulesetWriter;

namespace Jade.Core.Compilers.Effects;

/// <summary>Writes the functions of points as C++.</summary>
internal static class PureWriter
{
   private const string INDENT = "   ";
   private const string DEEPER = INDENT + INDENT;

   private static readonly Dictionary<string, string> operators = new()
   {
      ["+"] = "effect::sat_add", ["-"] = "effect::sat_sub", ["*"] = "effect::sat_mul", ["/"] = "effect::safe_div",
      ["%"] = "effect::safe_mod", ["<<"] = "effect::sat_shl", [">>"] = "effect::arith_shr",
   };

   /// <summary>The functions and the one that chooses between them, as one text.</summary>
   /// <param name="points">The functions.</param>
   /// <param name="name">What the choosing one is called.</param>
   public static string write(IReadOnlyList<PointFunction> points, string name = "point_handler")
   {
      List<string> lines = [];

      foreach ((int i, PointFunction point) in points.Index())
      {
         lines.AddRange([
            $"/// {point.label}.", $"[[maybe_unused]] static int32_t point_{i}(effect::PointCtx& c, int32_t v)", "{",
            INDENT + "(void)c;",
         ]);

         if (point.function.when is PureValue when)
         {
            lines.AddRange([$"{INDENT}if (({of(when)}) == 0)", INDENT + "{", DEEPER + "return v;", INDENT + "}"]);
         }

         write(lines, point.function.body, INDENT);
         lines.AddRange([INDENT + "return v;", "}", ""]);
      }

      lines.AddRange([
         "/// Runs point handler @p fn on @p v.", $"int32_t {name}(uint16_t fn, effect::PointCtx& c, int32_t v)", "{",
         INDENT + "switch (fn)", INDENT + "{",
      ]);

      for (int i = 0; i < points.Count; i++)
      {
         lines.AddRange([$"{INDENT}case {i}:", $"{DEEPER}return point_{i}(c, v);"]);
      }

      lines.AddRange([$"{INDENT}default:", $"{DEEPER}(void)c;", $"{DEEPER}return v;", INDENT + "}", "}"]);
      return string.Join('\n', lines) + "\n";
   }

   private static void write(List<string> lines, IReadOnlyList<PureStatement> body, string lead)
   {
      foreach (PureStatement statement in body)
      {
         switch (statement)
         {
            case PureSet set:
               lines.Add($"{lead}{(set.declares ? "int32_t " : "")}l_{set.name} = {of(set.value)};");

               if (set.declares)
               {
                  lines.Add($"{lead}(void)l_{set.name};");
               }

               break;

            case PureIf choice:
               lines.Add($"{lead}if (({of(choice.condition)}) != 0)");
               write_block(lines, choice.then, lead);

               if (choice.other.Count > 0)
               {
                  lines.Add(lead + "else");
                  write_block(lines, choice.other, lead);
               }

               break;

            case PureModify change:
               string mode = camel(EffectActions.MODIFY_MODES[change.mode]);
               lines.Add($"{lead}v = effect::modify_value(effect::ModifyMode::{mode}, v, {of(change.value)});");
               break;

            case PureReturn:
               lines.Add($"{lead}return v;");
               break;
         }
      }
   }

   private static void write_block(List<string> lines, IReadOnlyList<PureStatement> body, string lead)
   {
      lines.Add(lead + "{");
      write(lines, body, lead + INDENT);
      lines.Add(lead + "}");
   }

   private static string of(PureValue node)
   {
      return node switch
      {
         PureNumber number => number.number == int.MinValue ? "INT32_MIN" : $"int32_t{{{number.number}}}",
         PureLocal local => $"l_{local.name}",
         PureGiven => "v",
         PureRead { asks: true } has => $"int32_t(effect::point_has(c, effect::HasKind::" +
                                        $"{camel(EffectRefs.HAS_KINDS[has.index])}, {has.subject}, {has.argument}))",
         PureRead get => $"effect::point_get(c, effect::Ref::{camel(EffectRefs.REFS[get.index])}, {get.subject}, " +
                         $"{get.argument})",
         PureOperation operation => of(operation.op, operation.values.Select(of).ToList()),
         PureCall call => of_call(call.name, call.values.Select(of).ToList()),
         _ => throw new InvalidOperationException(node.ToString()),
      };
   }

   private static string of(string op, List<string> values)
   {
      return op switch
      {
         "and" => $"int32_t(({values[0]}) != 0 && ({values[1]}) != 0)",
         "or" => $"int32_t(({values[0]}) != 0 || ({values[1]}) != 0)",
         "not" => $"int32_t(({values[0]}) == 0)",
         "neg" => $"effect::sat_neg({values[0]})",
         _ when EffectCompiler.compares(op) => $"int32_t(({values[0]}) {op} ({values[1]}))",
         _ => $"{operators[op]}({values[0]}, {values[1]})",
      };
   }

   private static string of_call(string name, List<string> values)
   {
      return name switch
      {
         "min" or "max" or "clamp" => $"effect::{name}_value({string.Join(", ", values)})",
         "abs" => $"effect::sat_abs({values[0]})",
         "scale" => $"effect::mul_q8({values[0]}, {values[1]})",
         _ => $"effect::pick_value({values[0]}, {{{string.Join(", ", values.Skip(1))}}})",
      };
   }
}
