using Jade.Core.Json;

namespace Jade.Core.Compilers.Effects;

internal sealed partial class EffectParser
{
   /// <summary>Reads one expression.</summary>
   public static object parse_expression(string text)
   {
      EffectParser parser = new(text, "expression");
      object found = parser.expression();
      parser.expect_end("expression");
      return found;
   }

   /// <summary>Reads one statement.</summary>
   public static JsonObject parse_statement(string text)
   {
      EffectParser parser = new(text, "statement");
      JsonObject found = parser.statement();
      parser.expect_end("statement");
      return found;
   }

   private void expect_end(string what)
   {
      if (peek().kind != EffectTokenKind.End)
      {
         throw error($"unexpected {JsonText.repr(peek().text)} after the {what}");
      }
   }
}

internal sealed partial class EffectFormatter
{
   /// <summary>The first line of a handler, without its brace.</summary>
   public static string handler_head(JsonObject handler) => head(handler, "member", one => one.handler(handler));

   /// <summary>The first line of a statement, without its brace or semicolon.</summary>
   public static string statement_head(JsonObject statement)
   {
      return head(statement, "member", one => one.statement(statement, 0));
   }

   /// <summary>The code of a point handler as a manifest holds it: its condition and its block.</summary>
   public static string point_code(JsonObject handler)
   {
      EffectFormatter formatter = new();
      formatter.handler(handler);
      string head = $"point {handler.text("point")} ";
      IEnumerable<string> lines = formatter.lines.Select(
         line => line.StartsWith(INDENT, StringComparison.Ordinal) ? line[INDENT.Length..] : line);
      string code = string.Join('\n', lines);
      return code.StartsWith(head, StringComparison.Ordinal) ? code[head.Length..] : code;
   }

   private static string head(JsonObject node, string missing, Action<EffectFormatter> write)
   {
      EffectFormatter formatter = new();

      try
      {
         write(formatter);
      }
      catch (Exception e) when (e is EffectError or KeyNotFoundException or InvalidCastException or
                                     NullReferenceException or ArgumentException or InvalidOperationException)
      {
         return $"? {node.text("stmt") ?? missing}";
      }

      string line = formatter.lines.FirstOrDefault()?.Trim() ?? "";
      string? tail = new[] { " {}", " {", ";" }.FirstOrDefault(one => line.EndsWith(one, StringComparison.Ordinal));
      return tail is null ? line : line[..^tail.Length];
   }
}
