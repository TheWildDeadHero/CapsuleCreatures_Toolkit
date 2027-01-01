using System.Security.Cryptography;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>An operation of a document's edits: the document and its arguments, to a result.</summary>
internal delegate object? EditOperation(Document document, JsonArray arguments);

/// <summary>Runs a list of edits on a file, so a comparison sees each step and what lies in the folder at the
/// end.</summary>
internal static class EditRun
{
   /// <summary>What stands for an error that is no refusal of the editor.</summary>
   private const string OTHER_ERROR = "?";

   /// <summary>Runs a request's steps: "path", "schema" and "steps" (an operation's name, then its
   /// arguments).</summary>
   public static JsonObject run(JsonObject request, IReadOnlyDictionary<string, EditOperation> operations)
   {
      Document document = Document.open_keeping_layout(request.text("path")!, request.text("schema")!);
      JsonArray outcomes = [];

      foreach (JsonArray step in request.array("steps")!.OfType<JsonArray>())
      {
         JsonObject outcome = [];

         try
         {
            document.edit("Edit", () => outcome["result"] =
                             operations[(string)step[0]!](document, new JsonArray(step.Skip(1))));
         }
         catch (Exception e) when (e is DocumentError or ManifestError)
         {
            outcome = new JsonObject { ["error"] = e.Message };
         }
         catch (Exception e) when (e is ArgumentException or InvalidOperationException or IOException)
         {
            outcome = new JsonObject { ["error"] = OTHER_ERROR, ["detail"] = e.ToString() };
         }

         outcome["data"] = JsonValues.copy(document.data);
         outcomes.Add(outcome);
      }

      return new JsonObject
      {
         ["steps"] = outcomes,
         ["pending"] = new JsonObject().with(document.pending.Select(p => (p.Key, (object?)digest(p.Value)))),
         ["dirty"] = document.dirty, ["undo"] = document.undo_label,
      };
   }

   /// <summary>A picture as its size and a hash of its pixels.</summary>
   public static string digest(PixelImage image)
   {
      return $"{image.w}x{image.h} {Convert.ToHexStringLower(SHA256.HashData(image.rgba))}";
   }

   /// <summary>A list of numbers.</summary>
   public static JsonArray numbers<T>(IEnumerable<T> values) where T : IConvertible
   {
      return new JsonArray(values.Select(v => (object?)Convert.ToInt64(v)));
   }

   /// <summary>The whole numbers of an argument.</summary>
   public static List<int> integers(object? value) => ((JsonArray)value!).Select(v => (int)(long)v!).ToList();

   /// <summary>A text argument.</summary>
   public static string text(JsonArray arguments, int at) => (string)arguments[at]!;

   /// <summary>The texts of an argument, or null when it is no list.</summary>
   public static List<string>? texts(object? value) => (value as JsonArray)?.OfType<string>().ToList();

   /// <summary>Makes a change that has no result.</summary>
   public static object? nothing(Action change)
   {
      change();
      return null;
   }

   /// <summary>A whole number argument, or null.</summary>
   public static int? integer(object? value) => (int?)(value as long?);

   /// <summary>The object with more entries.</summary>
   public static JsonObject with(this JsonObject target, IEnumerable<(string key, object? value)> entries)
   {
      foreach ((string key, object? value) in entries)
      {
         target[key] = value;
      }

      return target;
   }
}
