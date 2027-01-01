using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Games;

/// <summary>Checks what the manifests of templates and samples have in common.</summary>
/// <param name="data">The manifest.</param>
/// <param name="where">Its place, for messages.</param>
internal sealed partial class ManifestCheck(JsonObject data, string where)
{
   private const long FIRST_VERSION = 1;

   /// <summary>Refuses a manifest of another kind.</summary>
   /// <param name="value">What the file holds.</param>
   /// <param name="path">The file.</param>
   /// <param name="schema">The schema it must have.</param>
   /// <param name="kind">Its kind in words.</param>
   /// <param name="keys">Every key it may have.</param>
   public static ManifestCheck of(object? value, string path, string schema, string kind, IReadOnlyList<string> keys)
   {
      if (value is not JsonObject data || data.text("schema") != schema)
      {
         throw new DocumentError($"{path}: not a {kind} (schema {schema})");
      }

      List<string> extra = data.Keys.Where(key => !keys.Contains(key)).Order(PythonText.order).ToList();
      return extra.Count == 0 ? new ManifestCheck(data, path) : throw new DocumentError(
         $"{path}: unknown key(s) {string.Join(", ", extra)} (keys: {string.Join(", ", keys)})");
   }

   /// <summary>The manifest.</summary>
   public JsonObject data { get; } = data;

   /// <summary>Its place, for messages.</summary>
   public string where { get; } = where;

   /// <summary>The template's id.</summary>
   public string id()
   {
      return data.text("id") is string id && template_id().IsMatch(id) ? id : throw new DocumentError(
         $"{where}: id is a lower-case word (letters, digits, - and _), got {JsonText.repr(data.get("id"))}");
   }

   /// <summary>The name shown.</summary>
   public string name()
   {
      return data.text("name")?.Trim() is { Length: > 0 } name ? name
         : throw new DocumentError($"{where}: name is a text");
   }

   /// <summary>The version.</summary>
   public long version()
   {
      return data.get("version") is long version && version >= FIRST_VERSION ? version : throw new DocumentError(
         $"{where}: version is a whole number from {FIRST_VERSION}, got {JsonText.repr(data.get("version"))}");
   }

   [GeneratedRegex(@"\A[a-z][a-z0-9_-]*\z")]
   private static partial Regex template_id();
}
