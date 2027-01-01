using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Scripts;

/// <summary>What a placeholder of a game's texts prints.</summary>
/// <param name="kind">Its kind, by the engine's number.</param>
/// <param name="value">The characters of a name slot, or the name of what it reads.</param>
/// <param name="form">The form of a term.</param>
/// <param name="slot">The party slot of a creature.</param>
/// <param name="width">The most characters it prints.</param>
internal sealed record PlaceholderBinding(int kind, object value, string form, int slot, int width);

/// <summary>The placeholders and terms a scripts manifest declares for the game's texts.</summary>
internal sealed class FieldTexts
{
   /// <summary>The kinds of placeholders, by the engine's numbers.</summary>
   public static readonly IReadOnlyList<string> KINDS = ["name", "var", "term", "record"];

   private const string PLACEHOLDERS = "placeholders";
   private const string ONE = "one";
   private const string MANY = "many";
   private const int TEXT_WIDTH = 8;
   private const int VAR_DIGITS = 10;

   private readonly CodePage page;
   private readonly JsonObject? terms;
   private readonly TextRules rules;

   /// <summary>Reads them.</summary>
   /// <exception cref="ScriptError">One breaks a rule.</exception>
   public FieldTexts(JsonObject manifest, CodePage page, RecordLayout layout)
   {
      this.page = page;
      this.layout = layout;
      is_declared = manifest.ContainsKey(PLACEHOLDERS);

      if (manifest.get(PLACEHOLDERS, new JsonObject()) is not JsonObject given)
      {
         throw new ScriptError("placeholders: an object of name -> binding");
      }

      terms = manifest.child("terms");

      if (manifest.get("terms") is not null &&
          terms?.Values.All(term => term is string || (term as JsonObject)?.text(ONE) is not null) != true)
      {
         throw new ScriptError("terms: an object of concept -> \"text\" or {\"one\": text, \"many\": text}");
      }

      try
      {
         rules = TextRules.field(CodePage.field_placeholders(given.Keys), terms);
      }
      catch (ManifestError e)
      {
         throw new ScriptError(e.Message);
      }

      foreach ((string name, object? binding) in given)
      {
         bindings[name] = read(binding as JsonObject ?? [], $"placeholder {{{name}}}");
      }
   }

   /// <summary>The placeholders a scripts manifest declares, each with its code, for the texts of other data.</summary>
   /// <param name="path">The scripts manifest.</param>
   /// <param name="page">The game's code page.</param>
   /// <returns>Them, or null when the manifest declares none.</returns>
   /// <exception cref="ScriptError">One breaks a rule, or the manifest cannot be read.</exception>
   public static IReadOnlyDictionary<string, int>? codes_of(string path, CodePage page)
   {
      object? given;

      try
      {
         given = ManifestFiles.json(path);
      }
      catch (UnreadableFile e)
      {
         throw new ScriptError($"cannot read {path}: {e.Message}");
      }

      if (given is not JsonObject manifest || !manifest.ContainsKey(PLACEHOLDERS))
      {
         return null;
      }

      string folder = Path.GetDirectoryName(path) ?? "";
      RecordLayout layout = manifest.text("battle") is string battle
         ? ScriptBattle.layout_of(ManifestFiles.join(folder, battle))
         : manifest.text(ScriptGame.LAYOUT_KEY) is string named
            ? ScriptBattle.layout_file(ManifestFiles.join(folder, named)) : RecordLayout.engine;
      return CodePage.field_placeholders(new FieldTexts(manifest, page, layout).bindings.Keys);
   }

   /// <summary>The creatures' record.</summary>
   public RecordLayout layout { get; }

   /// <summary>Whether the manifest declares placeholders: braces in texts then name them.</summary>
   public bool is_declared { get; }

   /// <summary>The placeholders, in order.</summary>
   public OrderedDictionary<string, PlaceholderBinding> bindings { get; } = [];

   /// <summary>The codes of a text with placeholders.</summary>
   /// <exception cref="ManifestError">Something in it has no code.</exception>
   public List<int> encode(string text, string where) => page.encode(text, where, rules);

   /// <summary>The codes of a term.</summary>
   /// <exception cref="ScriptError">There is no such term, or it cannot be shown.</exception>
   public List<int> term_codes(string where, object? concept, object? form)
   {
      if (concept is not string name || terms?.ContainsKey(name) != true)
      {
         string known = terms is { Count: > 0 } ? string.Join(", ", terms.Keys) : "none";
         throw new ScriptError($"{where}: term names a concept of \"terms\" ({known})");
      }

      if (form is not (ONE or MANY))
      {
         throw new ScriptError($"{where}: form is {ONE} or {MANY}");
      }

      string? text = terms[name] is string single ? form is ONE ? single : null
         : ((JsonObject)terms[name]!).text((string)form);

      if (text is null)
      {
         throw new ScriptError($"{where}: term {JsonText.repr(name)} has no {JsonText.repr(form)} form");
      }

      try
      {
         List<int> codes = page.encode(text, where, new TextRules { markup = false });
         return codes.Count - 1 <= TextCodes.MAX_PLACEHOLDER_CODES ? codes : throw new ScriptError(
            $"{where}: the term's text is longer than {TextCodes.MAX_PLACEHOLDER_CODES} characters");
      }
      catch (ManifestError e)
      {
         throw new ScriptError(e.Message);
      }
   }

   /// <summary>The characters of a role that holds a text; 0 for one that holds a number.</summary>
   public int text_codes(string role)
   {
      RecordRole found = layout.roles[role];
      return found is { width: TEXT_WIDTH, count: > 1 } ? Math.Min(found.count, TextCodes.MAX_PLACEHOLDER_CODES) : 0;
   }

   private PlaceholderBinding read(JsonObject binding, string where)
   {
      List<string> kinds = KINDS.Where(binding.ContainsKey).ToList();

      if (kinds is not [string kind])
      {
         throw new ScriptError($"{where}: a binding with one of {string.Join(", ", KINDS)}");
      }

      string? extra = kind switch { "term" => "form", "record" => "slot", _ => null };
      List<string> unknown = binding.Keys.Where(key => key != kind && key != extra).Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new ScriptError($"{where}: unknown keys {JsonText.repr(new JsonArray(unknown))}");
      }

      object? value = binding.get(kind);
      int width = width_of(kind, value, binding, where);
      return new PlaceholderBinding(ScriptVmTable.index_of(KINDS, kind), value!, binding.text("form") ?? ONE,
                                    (int)binding.integer("slot", 0), width);
   }

   private int width_of(string kind, object? value, JsonObject binding, string where)
   {
      switch (kind)
      {
         case "name":
            return value is long length and >= 1 and <= TextCodes.MAX_PLACEHOLDER_CODES
               ? (int)length
               : throw new ScriptError($"{where}: a name slot holds 1-{TextCodes.MAX_PLACEHOLDER_CODES} characters");

         case "var":
            return value is string ? VAR_DIGITS : throw new ScriptError($"{where}: var names a declared variable");

         case "term":
            return term_codes(where, value, binding.get("form", ONE)).Count - 1;
      }

      if (value is not string role || !layout.roles.TryGetValue(role, out RecordRole? found))
      {
         throw new ScriptError($"{where}: record names a record role ({string.Join(", ", layout.roles.Keys)})");
      }

      if (binding.get("slot", 0L) is not long slot || slot < 0 || slot >= layout.party_size)
      {
         throw new ScriptError($"{where}: slot is a party slot, 0-{layout.party_size - 1}");
      }

      long highest = Math.Min((1L << found.width) - 1, ScriptLanguage.MAX_VAR_VALUE);
      return text_codes(role) is > 0 and int codes ? codes : highest.ToString().Length;
   }
}
