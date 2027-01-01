using System.Text.Json;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Assets.Tables;

/// <summary>A text table an asset manifest reads.</summary>
/// <param name="path">The file.</param>
/// <param name="label">Its path from the manifest's folder.</param>
/// <param name="language">Its language, "" for every language.</param>
/// <param name="owner">The manifest that lists it.</param>
/// <param name="is_listed">Whether a manifest lists it; else it is a translation found beside a listed one.</param>
public sealed record TableRef(string path, string label, string language, string owner, bool is_listed = true);

/// <summary>What an asset manifest reads besides its own assets: included manifests, text tables, fonts, languages.
/// </summary>
public static class AssetTables
{
   /// <summary>The manifest's list of included manifests.</summary>
   public const string INCLUDES = "includes";

   /// <summary>The manifest's list of text tables.</summary>
   public const string TABLES = "text_tables";

   /// <summary>The setting of the build's language.</summary>
   public const string LANGUAGE = "language";

   /// <summary>The setting of the language that fills gaps.</summary>
   public const string FALLBACK = "fallback_language";

   private static readonly OrderedDictionary<string, string> list_schemas = new()
   {
      [INCLUDES] = AssetCompiler.SCHEMA, [TABLES] = AssetExpansion.TABLE_SCHEMA,
   };

   // -- the lists ---------------------------------------------------------------------------------------------------

   /// <summary>The paths of one of the lists.</summary>
   public static List<string> entries(Document manifest, string key)
   {
      schema_of(key);
      return (manifest.data.array(key) ?? []).Select(PythonValues.text_of).ToList();
   }

   /// <summary>Adds a file to a list; the file must be of the right kind and the whole must still expand.</summary>
   /// <returns>The path as the list has it.</returns>
   public static string add_entry(Document manifest, string key, string path)
   {
      string schema = schema_of(key);
      string relative = Manifests.is_absolute(path) ? PathText.relative(path, manifest.folder) : PathText.unified(path);
      List<string> have = entries(manifest, key);

      if (have.Contains(relative))
      {
         throw new DocumentError($"{relative} is in {key} already");
      }

      string full = Path.Combine(manifest.folder, relative);
      object? found;

      try
      {
         found = (JsonText.parse(File.ReadAllText(full)) as JsonObject)?.get("schema");
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         throw new DocumentError($"cannot read {relative}: {FileProblems.reason(e, full)}");
      }

      if (found is not string text || text != schema)
      {
         throw new DocumentError($"{relative} is not a {schema} file");
      }

      if (key == INCLUDES && reaches(PathText.real(full), manifest.path, []))
      {
         throw new DocumentError($"includes: {relative} includes this manifest (a cycle)");
      }

      manifest.data[key] = new JsonArray(have.Append(relative));
      expanded(manifest);
      return relative;
   }

   /// <summary>Removes a file from a list.</summary>
   public static void remove_entry(Document manifest, string key, string path)
   {
      List<string> have = entries(manifest, key);
      have.RemoveAt(place_of(have, key, path));

      if (have.Count > 0)
      {
         manifest.data[key] = new JsonArray(have);
      }
      else
      {
         manifest.data.Remove(key);
      }
   }

   /// <summary>Moves a file up or down in a list.</summary>
   public static void move_entry(Document manifest, string key, string path, int step)
   {
      List<string> have = entries(manifest, key);
      int from = place_of(have, key, path);
      have.RemoveAt(from);
      have.Insert(Math.Clamp(from + step, 0, have.Count), path);
      manifest.data[key] = new JsonArray(have);
   }

   /// <summary>The manifest with what it includes, and the texts of all tables.</summary>
   public static (JsonObject manifest, List<TableText> texts) expanded(Document manifest)
   {
      try
      {
         return AssetExpansion.expand(manifest.data, manifest.folder);
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }
   }

   // -- tables ------------------------------------------------------------------------------------------------------

   /// <summary>The tables of a manifest and of the manifests it includes.</summary>
   public static List<TableRef> tables(Document manifest)
   {
      List<TableRef> found = [];
      HashSet<string> seen = [manifest.path];
      collect(manifest.data, manifest.path, manifest.folder, found, seen);
      return found;
   }

   /// <summary>The tables of a manifest with their translations: the same file name in another language's folder.
   /// </summary>
   public static List<TableRef> table_set(Document manifest)
   {
      List<TableRef> found = tables(manifest);
      HashSet<string> seen = found.Select(t => t.path).ToHashSet();
      found.AddRange(found.ToList().SelectMany(t => translations(t, manifest.folder)).Where(t => seen.Add(t.path)));
      return found;
   }

   /// <summary>The translations beside a table.</summary>
   public static List<TableRef> translations(TableRef table, string folder)
   {
      string name = Path.GetFileName(table.path);
      List<TableRef> found = [];

      if (Path.GetDirectoryName(Path.GetDirectoryName(table.path)) is not string above)
      {
         return found;
      }

      foreach (string candidate in Directory.GetDirectories(above).Order(StringComparer.Ordinal)
                                            .Select(f => Path.Combine(f, name)).Where(File.Exists)
                                            .Select(PathText.real).Where(path => path != table.path))
      {
         if (read(candidate) is JsonObject data && data.text("schema") == AssetExpansion.TABLE_SCHEMA &&
             language_of(data) is { Length: > 0 } language && language != table.language)
         {
            found.Add(new TableRef(candidate, label_of(candidate, folder), language, table.owner, false));
         }
      }

      return found;
   }

   /// <summary>Which table has each text, by language.</summary>
   public static OrderedDictionary<string, Dictionary<string, string>> key_matrix(
      IReadOnlyDictionary<string, Document> tables)
   {
      OrderedDictionary<string, Dictionary<string, string>> matrix = [];

      foreach ((string path, Document table) in tables)
      {
         foreach (string key in table.data.child("texts")?.Keys ?? Enumerable.Empty<string>())
         {
            matrix.TryAdd(key, []);
            matrix[key][language_of(table.data)] = path;
         }
      }

      return matrix;
   }

   /// <summary>The texts each language lacks.</summary>
   public static OrderedDictionary<string, List<string>> missing_translations(
      IReadOnlyDictionary<string, Document> tables)
   {
      OrderedDictionary<string, Dictionary<string, string>> matrix = key_matrix(tables);
      OrderedDictionary<string, List<string>> missing = [];

      foreach (string language in tables.Values.Select(t => language_of(t.data)).Where(l => l.Length > 0).Distinct()
                                        .Order(PythonText.order))
      {
         List<string> keys = matrix.Where(e => !e.Value.ContainsKey(language) && !e.Value.ContainsKey(""))
                                   .Select(e => e.Key).Order(PythonText.order).ToList();

         if (keys.Count > 0)
         {
            missing[language] = keys;
         }
      }

      return missing;
   }

   /// <summary>The texts a build takes from the fallback language.</summary>
   public static List<string> fallback_keys(IReadOnlyDictionary<string, Document> tables, string language,
                                            string? fallback)
   {
      return fallback is not { Length: > 0 } || fallback == language ? [] : key_matrix(tables)
         .Where(e => e.Value.ContainsKey(fallback) && !e.Value.ContainsKey(language) && !e.Value.ContainsKey(""))
         .Select(e => e.Key).Order(PythonText.order).ToList();
   }

   // -- languages ---------------------------------------------------------------------------------------------------

   /// <summary>A language setting of the manifest, or null.</summary>
   public static string? language_setting(Document manifest, string key)
   {
      if (key is not (LANGUAGE or FALLBACK))
      {
         throw new DocumentError($"{JsonText.repr(key)} is not one of {LANGUAGE}, {FALLBACK}");
      }

      return manifest.data.text(key) is { Length: > 0 } language ? language : null;
   }

   /// <summary>The languages the tables have.</summary>
   /// <param name="manifest">The manifest.</param>
   /// <param name="open">Tables open in an editor, which count as they are there, or null.</param>
   public static List<string> languages(Document manifest, IReadOnlyDictionary<string, Document>? open = null)
   {
      return table_texts(manifest, open).Select(t => t.language).OfType<string>().Distinct().Order(PythonText.order)
                                        .ToList();
   }

   /// <summary>Why a build cannot take a language, or null.</summary>
   /// <param name="manifest">The manifest.</param>
   /// <param name="language">The language, or null for the manifest's.</param>
   /// <param name="open">Tables open in an editor, or null.</param>
   /// <param name="settings">Other language settings than the manifest's, or null.</param>
   public static string? language_problem(Document manifest, string? language = null,
                                          IReadOnlyDictionary<string, Document>? open = null,
                                          JsonObject? settings = null)
   {
      try
      {
         AssetExpansion.select(table_texts(manifest, open), language_settings(settings ?? manifest.data), language);
         return null;
      }
      catch (ManifestError e)
      {
         return e.Message;
      }
   }

   /// <summary>The language a build takes, or null when it is open.</summary>
   public static string? build_language(Document manifest, string? language = null,
                                        IReadOnlyDictionary<string, Document>? open = null)
   {
      List<string> known = languages(manifest, open);
      string? chosen = language is { Length: > 0 } ? language : language_setting(manifest, LANGUAGE);
      chosen ??= known.Count == 1 ? known[0] : null;
      return chosen is not null && known.Contains(chosen) ? chosen : null;
   }

   /// <summary>Sets or removes a language setting; one no table has is refused.</summary>
   public static void set_language(Document manifest, string key, string? value,
                                   IReadOnlyDictionary<string, Document>? open = null)
   {
      language_setting(manifest, key);

      if (value is not { Length: > 0 })
      {
         manifest.data.Remove(key);
         return;
      }

      JsonObject wanted = language_settings(manifest.data);
      wanted[key] = value;

      if (language_problem(manifest, null, open, wanted) is string problem)
      {
         throw new DocumentError(problem);
      }

      manifest.data[key] = value;
   }

   // -- fonts and fit -----------------------------------------------------------------------------------------------

   /// <summary>The proportional fonts: those of font assets, then those only tables name.</summary>
   public static List<(string label, string path)> fonts(Document manifest)
   {
      List<(string label, string path)> found = [];
      HashSet<string> seen = [];
      JsonObject merged;

      try
      {
         merged = expanded(manifest).manifest;
      }
      catch (DocumentError)
      {
         merged = manifest.data;
      }

      void add(string label, string path)
      {
         if (seen.Add(path))
         {
            found.Add((label, path));
         }
      }

      foreach (JsonObject asset in (merged.array("assets") ?? []).objects().Where(a => a.text("kind") == "font"))
      {
         if (asset.text("font") is string file)
         {
            add(PythonValues.text_of(asset.get("key")), PathText.real(Path.Combine(manifest.folder, file)));
         }
      }

      foreach (TableRef table in tables(manifest))
      {
         foreach ((string name, object? file) in (read(table.path) as JsonObject)?.child("fonts") ?? [])
         {
            string folder = Path.GetDirectoryName(table.path)!;
            add($"table font {name}", PathText.real(Path.Combine(folder, PythonValues.text_of(file))));
         }
      }

      return found;
   }

   /// <summary>Compiles the manifest and tells which texts are too wide for their boxes.</summary>
   /// <returns>The report, and the number of assets.</returns>
   public static (FitReport fit, int assets) fit_report(Document manifest, CodePage page, FieldText? field,
                                                        string? language = null)
   {
      try
      {
         CompiledAssets compiled = AssetCompiler.compile(manifest.data, manifest.folder,
                                                         new AssetOptions
         {
            page = page, field = field, language = language,
         });
         return (compiled.fit, compiled.entries.Count);
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }
   }

   private static string schema_of(string key)
   {
      return list_schemas.TryGetValue(key, out string? schema)
         ? schema : throw new DocumentError($"{JsonText.repr(key)} is not one of {string.Join(", ", list_schemas.Keys)}");
   }

   private static int place_of(List<string> have, string key, string path)
   {
      int place = have.IndexOf(path);
      return place >= 0 ? place : throw new DocumentError($"{path} is not in {key}");
   }

   private static bool reaches(string path, string target, HashSet<string> seen)
   {
      return path == target || (seen.Add(path) &&
                                ((read(path) as JsonObject)?.array(INCLUDES) ?? []).Any(
                                   r => reaches(place(path, r), target, seen)));
   }

   private static void collect(JsonObject data, string owner, string folder, List<TableRef> found, HashSet<string> seen)
   {
      foreach (string path in (data.array(TABLES) ?? []).Select(r => place(owner, r)))
      {
         string language = read(path) is JsonObject table ? language_of(table) : "";
         found.Add(new TableRef(path, label_of(path, folder), language, owner));
      }

      foreach (string path in (data.array(INCLUDES) ?? []).Select(r => place(owner, r)).Where(seen.Add).ToList())
      {
         if (read(path) is JsonObject inner)
         {
            collect(inner, path, folder, found, seen);
         }
      }
   }

   private static string place(string owner, object? relative)
   {
      return PathText.real(Path.Combine(Path.GetDirectoryName(owner)!, PythonValues.text_of(relative)));
   }

   private static string label_of(string path, string folder)
   {
      try
      {
         return PathText.relative(path, folder);
      }
      catch (DocumentError)
      {
         return PathText.unified(path);
      }
   }

   private static string language_of(JsonObject table)
   {
      return table.ContainsKey(LANGUAGE) ? PythonValues.text_of(table.get(LANGUAGE)) : "";
   }

   private static JsonObject language_settings(JsonObject from)
   {
      JsonObject settings = [];

      foreach (string key in new[] { LANGUAGE, FALLBACK }.Where(from.ContainsKey))
      {
         settings[key] = from[key];
      }

      return settings;
   }

   private static List<TableText> table_texts(Document manifest, IReadOnlyDictionary<string, Document>? open)
   {
      List<TableText> found = [];

      foreach (TableRef table in tables(manifest))
      {
         object? data = open?.GetValueOrDefault(table.path)?.data ?? read(table.path);

         if (data is JsonObject given && given.child("texts") is JsonObject texts)
         {
            string? language = given.get(LANGUAGE) is object named ? PythonValues.text_of(named) : null;
            found.AddRange(texts.Keys.Select(
               key => new TableText(key, "", false, null, null, new Dictionary<string, string>(), "", language)));
         }
      }

      return found;
   }

   private static object? read(string path)
   {
      try
      {
         return JsonText.parse(File.ReadAllText(path));
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         return null;
      }
   }
}
