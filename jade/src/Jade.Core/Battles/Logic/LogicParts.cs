using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Logic;

/// <summary>Pieces of effect logic as text and as syntax trees.</summary>
internal static class LogicParts
{
   /// <summary>Reads one statement.</summary>
   /// <exception cref="DocumentError">It is none.</exception>
   public static JsonObject statement(string text)
   {
      return read(() => EffectParser.parse_statement(text));
   }

   /// <summary>Reads one expression.</summary>
   /// <exception cref="DocumentError">It is none.</exception>
   public static object expression(string text)
   {
      return read(() => EffectParser.parse_expression(text));
   }

   /// <summary>Writes one statement.</summary>
   public static string text_of(JsonObject statement) => EffectFormatter.format_body([statement]).TrimEnd('\n');

   /// <summary>Writes a handler as its source would have it.</summary>
   public static string handler_text(JsonObject handler)
   {
      JsonObject owner = new()
      {
         ["owner"] = new JsonObject { ["kind"] = "field", ["name"] = "x" }, ["handlers"] = new JsonArray([handler]),
      };
      string[] lines = LogicSource.format(owner).Trim('\n').Split('\n');
      return string.Join('\n', lines.Skip(1).SkipLast(1).Select(
         line => line.StartsWith(EffectFormatter.INDENT, StringComparison.Ordinal)
            ? line[EffectFormatter.INDENT.Length..] : line));
   }

   /// <summary>Reads something; what the compiler refuses is a refusal of the edit.</summary>
   public static T read<T>(Func<T> parse)
   {
      try
      {
         return parse();
      }
      catch (Compilers.ManifestError error)
      {
         throw new DocumentError(error.Message);
      }
   }
}
