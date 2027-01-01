using Jade.Core.Json;

namespace Jade.Core.Compilers.Effects;

/// <summary>Reads the expressions of effect source.</summary>
internal sealed partial class EffectParser
{
   /// <summary>The operators between two values, the loosest first, as the syntax tree names them.</summary>
   private static readonly IReadOnlyList<IReadOnlyList<string>> levels =
   [
      ["or"], ["and"], ["==", "!="], ["<", "<=", ">", ">="], ["<<", ">>"], ["+", "-"], ["*", "/", "%"],
   ];

   private static readonly IReadOnlySet<string> word_operators = new HashSet<string> { "and", "or", "not" };

   /// <summary>Reads an expression; its operators are placed at the token after it.</summary>
   private object expression()
   {
      List<JsonObject> operators = [];
      object node = binary(0, operators);
      operators.ForEach(op => at(op, peek()));
      return node;
   }

   private object binary(int level, List<JsonObject> operators)
   {
      if (level == levels.Count)
      {
         return unary(operators);
      }

      object node = binary(level + 1, operators);

      while (operator_here() is string op && levels[level].Contains(op))
      {
         position++;
         node = new JsonObject { ["op"] = op, ["args"] = new JsonArray([node, binary(level + 1, operators)]) };
         operators.Add((JsonObject)node);
      }

      return node;
   }

   private object unary(List<JsonObject> operators)
   {
      string? op = operator_here() switch { "-" => "neg", "not" => "not", _ => null };

      if (op is null)
      {
         return atom();
      }

      position++;
      object inner = unary(operators);

      if (op == "neg" && EffectNumbers.of(inner) is System.Numerics.BigInteger number)
      {
         return EffectNumbers.value(-number);
      }

      JsonObject node = new() { ["op"] = op, ["args"] = new JsonArray([inner]) };
      operators.Add(node);
      return node;
   }

   /// <summary>The operator at the current token, or null.</summary>
   private string? operator_here()
   {
      EffectToken token = peek();
      return token.kind == EffectTokenKind.Symbol ||
         (token.kind == EffectTokenKind.Name && word_operators.Contains(token.text))
         ? token.text
         : null;
   }

   private object atom()
   {
      EffectToken start = peek();

      if (start.kind == EffectTokenKind.End)
      {
         throw error("expected a value, got the end");
      }

      position++;

      switch (start.kind)
      {
         case EffectTokenKind.Number:
            return EffectLexer.number_of(start.text);

         case EffectTokenKind.Decimal:
            return at(new JsonObject { ["dec"] = EffectNumbers.normal_decimal(start.text) }, start);

         case EffectTokenKind.Text:
            return at(new JsonObject { ["name"] = start.text }, start);

         case EffectTokenKind.Symbol when start.text == "(":
            object node = expression();
            close(")");
            return node;

         case EffectTokenKind.Name when !word_operators.Contains(start.text):
            return named(start);

         default:
            throw error($"unexpected {JsonText.repr(start.text)}", start);
      }
   }

   private JsonObject named(EffectToken start)
   {
      string name = start.text;

      if (name == "side" && is_symbol("("))
      {
         position++;
         string subject = word("a subject");
         close(")");
         return is_symbol(".")
            ? chain("side", start, subject)
            : throw error("side(...) needs a field (side(x).layers(c), ...)", start);
      }

      if (is_symbol("("))
      {
         return call(name, start);
      }

      if (is_symbol("."))
      {
         return chain(name, start, null);
      }

      string key = EffectRefs.BATTLERS.Contains(name) ? "subject" : EffectRefs.GLOBAL.ContainsKey(name) ? "ref"
         : "name";
      return at(new JsonObject { [key] = name }, start);
   }

   private JsonObject call(string name, EffectToken start)
   {
      position++;
      JsonArray arguments = is_symbol(")") ? [] : new JsonArray([expression()]);

      while (is_symbol(","))
      {
         position++;
         arguments.Add(expression());
      }

      close(")");
      return at(new JsonObject { ["call"] = name, ["args"] = arguments }, start);
   }

   private JsonObject chain(string head, EffectToken start, string? of)
   {
      List<string> parts = [head];
      JsonObject node = new() { ["ref"] = "" };

      if (of is not null)
      {
         node["of"] = of;
      }

      if (of is null && head == EffectRefs.INPUT && is_symbol(".") && peek(1).kind == EffectTokenKind.Number)
      {
         parts.Add(peek(1).text);
         position += INPUT_TOKENS;
      }

      while (is_symbol("."))
      {
         position++;
         parts.Add(word("a field name"));
      }

      if (is_symbol("("))
      {
         position++;
         node["arg"] = ref_argument();

         if (is_symbol(","))
         {
            position++;
            object index = ref_argument();
            node["index"] = index is not string
               ? index
               : throw error("a ref's second argument is an element number", tokens[position - 1]);
         }

         close(")");
      }

      node["ref"] = string.Join('.', parts);
      return at(node, start);
   }

   private object ref_argument()
   {
      EffectToken token = peek();

      if (token.kind is not (EffectTokenKind.Name or EffectTokenKind.Text or EffectTokenKind.Number))
      {
         throw error($"expected a name or a number, got {JsonText.repr(token.text)}");
      }

      position++;
      return token.kind == EffectTokenKind.Number ? EffectLexer.number_of(token.text) : token.text;
   }

   private string word(string what)
   {
      EffectToken token = peek();

      if (token.kind != EffectTokenKind.Name)
      {
         throw error($"expected {what}, got {JsonText.repr(token.text)}");
      }

      position++;
      return token.text;
   }

   /// <summary>Takes a sign inside an expression.</summary>
   private void close(string symbol)
   {
      if (!is_symbol(symbol))
      {
         EffectToken token = peek();
         string got = token.kind == EffectTokenKind.End ? "the end" : JsonText.repr(token.text);
         throw error($"expected {symbol}, got {got}");
      }

      position++;
   }
}
