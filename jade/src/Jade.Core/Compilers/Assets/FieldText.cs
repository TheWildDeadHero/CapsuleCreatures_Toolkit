using System.Text.Json;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Assets;

/// <summary>
/// What a game's scripts manifest says about texts shown on the field: its own placeholders ({player}) and its words
/// ({@item}). Without declared placeholders braces are plain characters, and there is no object of this class.
/// </summary>
public sealed class FieldText
{
   private const string DEFAULT_FORM = "one";
   private const string MANY = "many";

   private readonly CodePage page;
   private readonly JsonObject? terms;
   private readonly OrderedDictionary<string, int> placeholders;

   private FieldText(JsonObject manifest, CodePage page)
   {
      this.page = page;

      if (manifest.get("placeholders") is not JsonObject declared)
      {
         throw new ManifestError("placeholders: an object of name -> binding");
      }

      terms = manifest.get("terms") as JsonObject;

      if (manifest.get("terms") is not null && terms?.Values.All(
             v => v is string || (v as JsonObject)?.get(DEFAULT_FORM) is string) != true)
      {
         throw new ManifestError("terms: an object of concept -> \"text\" or {\"one\": text, \"many\": text}");
      }

      placeholders = CodePage.field_placeholders(declared.Keys);
      Dictionary<int, IReadOnlyList<int>> found = [];

      foreach ((string name, object? binding) in declared)
      {
         if (binding is JsonObject given && given.ContainsKey("term"))
         {
            found[placeholders[name]] = codes_of(given.get("term"), given.get("form", DEFAULT_FORM),
                                                 $"placeholder {{{name}}}");
         }
      }

      term_codes = found;
   }

   /// <summary>The placeholders that stand for one of the game's words, by argument byte: the word's codes.</summary>
   public IReadOnlyDictionary<int, IReadOnlyList<int>> term_codes { get; }

   /// <summary>The placeholders' argument bytes by name.</summary>
   public IReadOnlyDictionary<string, int> names => placeholders;

   /// <summary>What a scripts manifest declares, or null when it declares no placeholders.</summary>
   public static FieldText? of(JsonObject manifest, CodePage page)
   {
      return manifest.ContainsKey("placeholders") ? new FieldText(manifest, page) : null;
   }

   /// <summary>What a scripts manifest's file declares, or null.</summary>
   public static FieldText? load(string? path, CodePage page)
   {
      if (path is null)
      {
         return null;
      }

      try
      {
         return JsonText.parse(File.ReadAllText(path)) is JsonObject manifest ? of(manifest, page) : null;
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         throw new ManifestError($"cannot read {path}: {FileProblems.reason(e, path)}");
      }
   }

   /// <summary>A text's codes, ending with the end code.</summary>
   public List<int> encode(object? text, string where)
   {
      return page.encode(text, where, TextRules.field(placeholders, terms));
   }

   private List<int> codes_of(object? concept, object? form, string where)
   {
      if (concept is not string name || terms?.ContainsKey(name) != true)
      {
         string known = string.Join(", ", terms?.Keys ?? Enumerable.Empty<string>());
         throw new ManifestError($"{where}: term names a concept of \"terms\" ({(known.Length > 0 ? known : "none")})");
      }

      if (form is not (DEFAULT_FORM or MANY))
      {
         throw new ManifestError($"{where}: form is {DEFAULT_FORM} or {MANY}");
      }

      string? text = terms[name] is JsonObject forms ? forms.text((string)form)
         : form is DEFAULT_FORM ? terms.text(name) : null;

      if (text is null)
      {
         throw new ManifestError($"{where}: term {JsonText.repr(name)} has no {JsonText.repr(form)} form");
      }

      List<int> codes = page.encode(text, where, new TextRules { markup = false });
      codes.RemoveAt(codes.Count - 1);
      return codes.Count <= TextCodes.MAX_PLACEHOLDER_CODES ? codes : throw new ManifestError(
         $"{where}: the term's text is longer than {TextCodes.MAX_PLACEHOLDER_CODES} characters");
   }
}
