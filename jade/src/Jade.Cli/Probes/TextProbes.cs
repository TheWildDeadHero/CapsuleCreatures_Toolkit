using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Cli.Probes;

/// <summary>The code page's functions (the engine's tools/text_encoder.py).</summary>
internal static class TextProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("text.page", request =>
      {
         CodePage page = new(request.get("page"));
         return new JsonObject
         {
            ["codes"] = numbers(page.glyph_codes()), ["named"] = numbers(page.named_codes()),
            ["span"] = numbers([page.font_span().first, page.font_span().count]),
         };
      });
      table.add("text.encode", request =>
      {
         JsonObject? field = request.child("field");
         JsonObject? terms = request.child("terms");
         TextRules rules = field is null
            ? new TextRules
            {
               placeholders = request.array("placeholders")?.OfType<string>().ToList() ?? [], terms = terms,
               controls = request.get("controls") is true, markup = request.get("markup") is not false,
            }
            : TextRules.field(field.ToDictionary(entry => entry.Key, entry => (int)(long)entry.Value!), terms);
         return numbers(page_of(request).encode(request.get("text"), "here", rules));
      });
      table.add("text.decode", request => page_of(request).decode(
                   request.array("codes")!.Select(code => (int)(long)code!)));
      table.add("text.missing", request => new JsonArray(page_of(request).missing(request.text("text")!)));
      table.add("text.placeholders", request => new JsonArray(
                   CodePage.field_placeholders(request.array("names")!).Select(p => (object?)(long)p.Value)));
   }

   private static CodePage page_of(JsonObject request)
   {
      return request.child("page") is JsonObject page ? new CodePage(page) : CodePage.DEFAULT;
   }

   private static JsonArray numbers(IEnumerable<int> values) => new(values.Select(value => (object?)(long)value));
}
