using System.Numerics;
using Jade.Core.Json;
using static Jade.Core.Compilers.Effects.EffectActions;
using static Jade.Core.Compilers.Effects.EffectRefs;

namespace Jade.Core.Compilers.Effects;

/// <summary>Writes the code of values.</summary>
internal sealed partial class EffectCompiler
{
   private const string AND = "and";
   private const string OR = "or";
   private const string NOT = "not";
   private const int ODDS_LIMIT = 0xFFFF;
   private const int ODDS_OPERANDS = 2;

   private static readonly OrderedDictionary<string, string> operators = new()
   {
      ["+"] = "Add", ["-"] = "Sub", ["*"] = "Mul", ["/"] = "Div", ["%"] = "Mod", ["<<"] = "Shl", [">>"] = "Shr",
      ["=="] = "Eq", ["!="] = "Ne", ["<"] = "Lt", ["<="] = "Le", [">"] = "Gt", [">="] = "Ge",
   };

   private static readonly Dictionary<string, string> function_ops = new()
   {
      ["min"] = "Min", ["max"] = "Max", ["clamp"] = "Clamp", ["abs"] = "Abs", ["scale"] = "MulQ8",
      ["chance"] = "Chance", ["between"] = "Between", ["rand"] = "Rand",
   };

   /// <summary>Whether an operator compares.</summary>
   internal static bool compares(string? op) => op is "==" or "!=" or "<" or "<=" or ">" or ">=";

   /// <summary>Whether a function's value is of the kind of its arguments.</summary>
   private static bool keeps_kind(string function) => function is "min" or "max" or "clamp";

   /// <summary>What a value is, as far as that is known before it is written.</summary>
   internal string? static_kind(object? node)
   {
      if (EffectNumbers.of(node) is not null)
      {
         return INT;
      }

      if (node is not JsonObject tree)
      {
         return null;
      }

      return tree.ContainsKey("subject") ? BATTLER
         : tree.text("name") is string name ? scope.find(name)?.kind
         : tree.text("ref") is string reference ? spec_of(reference)?.kind
         : tree.text("call") is string call && keeps_kind(call) && tree.array("args") is [object first, ..]
            ? static_kind(first)
            : null;
   }

   /// <summary>What a name stands for: its kind, and its number unless it is a local.</summary>
   internal (string kind, int? id) name_value(JsonObject node, string? expected)
   {
      string name = node.text("name")!;

      if (scope.find(name) is EffectLocal local)
      {
         return (local.kind, null);
      }

      if (name == NONE)
      {
         if (expected is not null && NONE_VALUES.TryGetValue(expected, out int none))
         {
            return (expected, none);
         }

         error("none-kind", node, ("kinds", string.Join(", ", NONE_VALUES.Keys)));
         return (INT, 0);
      }

      if (expected is not null && VALUE_KINDS.TryGetValue(expected, out string? list))
      {
         return (expected, lookup(list, name, node, expected, EffectLimits.MAX_ID16));
      }

      List<(string kind, int? id)> matches = VALUE_KINDS.Select(one => (one.Key, catalog.find(one.Value, name)))
         .Where(one => one.Item2 is not null).ToList();

      if (matches.Count == 1)
      {
         return matches[0];
      }

      if (matches.Count > 0)
      {
         error("ambiguous-name", node, ("name", name), ("kinds", string.Join(", ", matches.Select(one => one.kind))));
      }
      else
      {
         error("unknown-name", node, ("name", name));
      }

      return (INT, 0);
   }

   /// <summary>Writes a value; gives its kind.</summary>
   private string value(object? node, string? expected = null)
   {
      if (EffectNumbers.of(node) is BigInteger number)
      {
         assembler.push(number);
         return INT;
      }

      if (node is not JsonObject tree)
      {
         error("syntax", null, ("text", $"not an expression: {JsonText.repr(node)}"));
         return INT;
      }

      if (tree.text("dec") is string decimals)
      {
         assembler.push(EffectNumbers.decimal_q8(decimals));
         return INT;
      }

      if (tree.text("name") is string name)
      {
         (string kind, int? id) = name_value(tree, expected);

         if (id is int known)
         {
            assembler.push(known);
         }
         else
         {
            assembler.emit("Load", scope.find(name)!.slot);
         }

         return kind;
      }

      if (tree.text("subject") is string who)
      {
         assembler.emit("Subj", subject(who, tree));
         return BATTLER;
      }

      return tree.ContainsKey("ref") ? reference(tree)
         : tree.ContainsKey("call") ? function(tree, expected)
         : operation(tree);
   }

   private string reference(JsonObject node)
   {
      if (resolve(node) is not ResolvedRef found)
      {
         assembler.push(0);
         return INT;
      }

      read(found);
      return found.spec.kind;
   }

   private string operation(JsonObject node)
   {
      string? op = node.text("op");
      JsonArray arguments = node.array("args") ?? [];

      switch (op)
      {
         case AND or OR:
            int no = assembler.label();
            int end = assembler.label();
            jump_unless(node, no);
            assembler.push(1);
            assembler.jump("Jmp", end);
            assembler.place(no);
            assembler.push(0);
            assembler.place(end);
            return BOOL;

         case NOT or "neg":
            value(arguments[0]);
            assembler.emit(op == NOT ? "Not" : "Neg");
            return op == NOT ? BOOL : INT;
      }

      if (op is null || !operators.TryGetValue(op, out string? instruction))
      {
         error("syntax", node, ("text", $"unknown operator {JsonText.repr(op)}"));
         return INT;
      }

      value(arguments[0], static_kind(arguments[1]));
      value(arguments[1], static_kind(arguments[0]));
      assembler.emit(instruction);
      range_of(node);
      return compares(op) ? BOOL : INT;
   }

   /// <summary>A function's fewest and most values as messages write them; null when so many are given.</summary>
   internal bool check_call(JsonObject node, string name, int count)
   {
      if (!FUNCTIONS.TryGetValue(name, out (int least, int most) takes))
      {
         error("unknown-function", node, ("name", name));
         return false;
      }

      if (count >= takes.least && count <= takes.most)
      {
         return true;
      }

      error("arity", node, ("name", name),
            ("want", takes.least == takes.most ? $"{takes.least}" : $"{takes.least}-{takes.most}"), ("got", count));
      return false;
   }

   private string function(JsonObject node, string? expected)
   {
      string name = node.text("call")!;
      JsonArray arguments = node.array("args")!;

      if (!check_call(node, name, arguments.Count))
      {
         assembler.push(0);
         return INT;
      }

      if (DRAWING.Contains(name))
      {
         refuse_draw(node, $"{name}() (it draws)");
         program.flags |= EffectProgram.DRAWS;
      }

      switch (name)
      {
         case "odds":
            odds(node, arguments);
            return BOOL;

         case "is_foe" or "is_ally":
            int first = creature(arguments[0], node);
            int second = creature(arguments[1], node);
            int side = Battles.Checks.position(REFS, "side");
            assembler.emit("Get", side, first, 0);
            assembler.emit("Get", side, second, 0);
            assembler.emit(name == "is_foe" ? "Ne" : "Eq");
            return BOOL;
      }

      List<string> kinds = arguments.Select(
         (one, i) => value(one, keeps_kind(name) || (name == "pick" && i > 0) ? expected : null)).ToList();

      if (name == "pick")
      {
         assembler.emit("Pick", arguments.Count - 1);
         return INT;
      }

      assembler.emit(function_ops[name]);
      range_of(node);
      return name == "chance" ? BOOL : keeps_kind(name) ? kinds[0] : INT;
   }

   /// <summary>Refuses to draw where logic may only compute.</summary>
   private void refuse_draw(object? node, string what)
   {
      if (context.in_point)
      {
         error("pure", node, ("what", what));
      }
      else if (context.spec?.is_pure == true)
      {
         error("pure-hook", node, ("hook", context.hook), ("what", what));
      }
   }

   private void odds(JsonObject node, JsonArray arguments)
   {
      foreach ((string which, object? operand) in new[] { "n", "m" }.Zip(arguments))
      {
         if (range_of(operand) is { high: > ODDS_LIMIT } range)
         {
            error("odds-range", operand, ("which", which), ("hi", range.high), ("limit", ODDS_LIMIT));
         }
      }

      value(arguments[0]);
      value(arguments[1]);

      foreach ((int i, string usual) in new[] { "user", "target" }.Index())
      {
         if (ODDS_OPERANDS + i < arguments.Count)
         {
            value(arguments[ODDS_OPERANDS + i], BATTLER);
         }
         else
         {
            assembler.emit("Subj", subject(usual, node));
         }
      }

      assembler.emit("Odds");
   }

   /// <summary>A creature as the subject of an instruction; one that is computed goes to a local first.</summary>
   private int creature(object? given, JsonObject node)
   {
      if ((given as JsonObject)?.text("subject") is string who)
      {
         return subject(who, node);
      }

      if ((given as JsonObject)?.text("name") is string name && scope.find(name) is EffectLocal local)
      {
         return EffectSubjects.LOCAL + local.slot;
      }

      value(given);
      int slot = scope.allocate();
      assembler.emit("Store", slot);
      return EffectSubjects.LOCAL + slot;
   }

   /// <summary>Writes a jump that is taken when a condition isn't met.</summary>
   private void jump_unless(object? node, int label)
   {
      string? op = (node as JsonObject)?.text("op");
      JsonArray arguments = (node as JsonObject)?.array("args") ?? [];

      switch (op)
      {
         case AND:
            jump_unless(arguments[0], label);
            jump_unless(arguments[1], label);
            break;

         case OR:
            int yes = assembler.label();
            jump_if(arguments[0], yes);
            jump_unless(arguments[1], label);
            assembler.place(yes);
            break;

         case NOT:
            jump_if(arguments[0], label);
            break;

         default:
            value(node);
            assembler.jump("Jz", label);
            break;
      }
   }

   /// <summary>Writes a jump that is taken when a condition is met.</summary>
   private void jump_if(object? node, int label)
   {
      string? op = (node as JsonObject)?.text("op");
      JsonArray arguments = (node as JsonObject)?.array("args") ?? [];

      switch (op)
      {
         case OR:
            jump_if(arguments[0], label);
            jump_if(arguments[1], label);
            break;

         case AND:
            int no = assembler.label();
            jump_unless(arguments[0], no);
            jump_if(arguments[1], label);
            assembler.place(no);
            break;

         case NOT:
            jump_unless(arguments[0], label);
            break;

         default:
            value(node);
            assembler.jump("Jnz", label);
            break;
      }
   }

   /// <summary>Writes a factor in 256ths; a whole number is the factor itself.</summary>
   private void factor(object? node)
   {
      if (EffectNumbers.of(node) is BigInteger number)
      {
         assembler.push(number * EffectLimits.Q8_ONE);
      }
      else
      {
         value(node);
      }
   }
}
