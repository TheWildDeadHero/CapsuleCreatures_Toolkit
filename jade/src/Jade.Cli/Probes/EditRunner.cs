using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Cli.Probes;

/// <summary>Runs lists of edits, [name, arguments...] each, as a comparison sends them.</summary>
internal static class EditRunner
{
   /// <summary>Runs edits of a document one after another.</summary>
   /// <param name="document">The document.</param>
   /// <param name="edits">The edits.</param>
   /// <param name="apply">Makes one edit; what it returns is compared.</param>
   /// <returns>Per edit its result or {"refused": why}.</returns>
   public static JsonArray run(Document document, JsonArray edits, Func<string, EditArguments, object?> apply)
   {
      JsonArray outcome = [];

      foreach (JsonArray edit in edits.OfType<JsonArray>())
      {
         object? result = null;

         try
         {
            document.edit("edit", () => result = apply((string)edit[0]!, new EditArguments(edit)));
            outcome.Add(result);
         }
         catch (DocumentError e)
         {
            outcome.Add(new JsonObject { ["refused"] = e.Message });
         }
      }

      return outcome;
   }
}

/// <summary>The arguments of an edit, after its name.</summary>
/// <param name="edit">The edit.</param>
internal sealed class EditArguments(JsonArray edit)
{
   /// <summary>An argument.</summary>
   public object? this[int index] => edit[index + 1];

   /// <summary>A text argument.</summary>
   public string text(int index) => (string)this[index]!;

   /// <summary>A text argument, or null.</summary>
   public string? name(int index) => this[index] as string;

   /// <summary>A number argument.</summary>
   public int number(int index) => (int)(long)this[index]!;

   /// <summary>A position in a list, or null.</summary>
   public int? index(int index) => this[index] is long value ? (int)value : null;

   /// <summary>A cell argument.</summary>
   public Cell cell(int index) => Cells.of(this[index])!.Value;

   /// <summary>An argument of names and values, or null.</summary>
   public JsonObject? fields(int index) => this[index] as JsonObject;

   /// <summary>A list of texts, or null.</summary>
   public List<string>? texts(int index) => (this[index] as JsonArray)?.OfType<string>().ToList();
}
