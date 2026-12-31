using System.Collections.Frozen;
using System.Text.Json;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Assets;

/// <summary>A text of a text table.</summary>
/// <param name="key">Its key.</param>
/// <param name="text">The text.</param>
/// <param name="is_wrapped">Whether the compiler breaks its lines.</param>
/// <param name="font">The name of its font, or null.</param>
/// <param name="box">The table's box, or null.</param>
/// <param name="fonts">The table's fonts: names and files.</param>
/// <param name="table">The table's file name.</param>
/// <param name="language">The table's language, or null for every one.</param>
public sealed record TableText(string key, string text, bool is_wrapped, string? font, JsonObject? box,
                               IReadOnlyDictionary<string, string> fonts, string table, string? language);

/// <summary>Joins the manifests an asset manifest includes, and reads its text tables.</summary>
public static class AssetExpansion
{
   /// <summary>The schema of a text table.</summary>
   public const string TABLE_SCHEMA = "capsule.texts/1";

   /// <summary>A table text that keeps its line breaks.</summary>
   public const string WRAP_ORIGINAL = "original";

   /// <summary>A table text whose lines the compiler breaks.</summary>
   public const string WRAP_AUTO = "auto";

   private const string INCLUDES = "includes";
   private const string TEXT_TABLES = "text_tables";

   private static readonly FrozenSet<string> top_keys =
      ["schema", "id", "palettes", "assets", INCLUDES, TEXT_TABLES, "language", "fallback_language"];

   private static readonly FrozenSet<string> table_keys = ["schema", "language", "box", "fonts", "texts", "editor"];
   private static readonly FrozenSet<string> box_keys = ["font", "width", "lines"];

   /// <summary>A manifest with the palettes and assets of those it includes, and the texts of all their
   /// tables.</summary>
   /// <param name="manifest">The manifest; it stays as it is.</param>
   /// <param name="folder">Its folder.</param>
   /// <param name="files">Collects the files read, or null.</param>
   public static (JsonObject manifest, List<TableText> texts) expand(JsonObject manifest, string folder,
                                                                     ICollection<string>? files = null)
   {
      (JsonObject expanded, JsonArray included, List<TableText> texts) = expand(manifest, folder, files, []);
      JsonArray assets = expanded.array("assets")!;
      assets.AddRange(included.Select(asset => map_paths(asset, path => relative_again(path, folder))));
      return (expanded, texts);
   }

   /// <summary>The texts a build takes: those of its language, of every language, and what only the fallback has.
   /// </summary>
   /// <param name="texts">The texts of all tables.</param>
   /// <param name="manifest">The manifest, whose "language" and "fallback_language" count.</param>
   /// <param name="language">The build's language, or null for the manifest's.</param>
   public static List<TableText> select(IReadOnlyList<TableText> texts, JsonObject manifest, string? language)
   {
      List<string> languages = texts.Select(t =>
                                            t.language).OfType<string>().Distinct().Order(PythonText.order).ToList();
      string? chosen = language is { Length: > 0 } ? language : name_of(manifest.get("language"));
      string known = string.Join(", ", languages);

      if (chosen is null && languages.Count > 1)
      {
         throw new ManifestError($"text_tables of several languages ({known}): name the build's language (the " +
                                 "manifest's \"language\" or --language)");
      }

      chosen = chosen is { Length: > 0 } ? chosen : languages.FirstOrDefault();

      if (chosen is not null && languages.Count > 0 && !languages.Contains(chosen))
      {
         throw new ManifestError($"no text table is in language {JsonText.repr(chosen)} ({known})");
      }

      List<TableText> kept = texts.Where(t => t.language is null || t.language == chosen).ToList();

      if (name_of(manifest.get("fallback_language")) is not string fallback || fallback == chosen)
      {
         return kept;
      }

      if (!languages.Contains(fallback))
      {
         throw new ManifestError($"fallback_language {JsonText.repr(fallback)} names no text table's language");
      }

      HashSet<string> have = kept.Select(t => t.key).ToHashSet();
      return [.. kept, .. texts.Where(t => t.language == fallback && !have.Contains(t.key))];
   }

   /// <summary>A language's name, or null for none.</summary>
   private static string? name_of(object? value)
   {
      return value is null ? null : PythonValues.is_true(value) ? PythonValues.text_of(value) : "";
   }

   private static (JsonObject manifest, JsonArray included, List<TableText> texts) expand(
      object? given, string folder, ICollection<string>? files, HashSet<string> seen)
   {
      JsonObject manifest = Manifests.check_keys(Manifests.strip(given), top_keys, "manifest");
      JsonObject palettes = manifest.get("palettes", new JsonObject()) as JsonObject ??
                            throw new ManifestError("manifest: palettes is an object of name -> colors");
      JsonArray included = [];
      List<TableText> texts = [];

      foreach (string relative in paths_of(manifest, INCLUDES))
      {
         string path = Path.GetFullPath(Path.Combine(folder, relative));

         if (!seen.Add(path))
         {
            throw new ManifestError($"includes: {relative} is included twice (or includes itself)");
         }

         object? content = read(path, INCLUDES, relative);
         files?.Add(path);
         string inner = Path.GetDirectoryName(path)!;
         (JsonObject merged, JsonArray deeper, List<TableText> more) = expand(content, inner, files, seen);

         foreach ((string name, object? palette) in merged.child("palettes")!)
         {
            if (!palettes.TryAdd(name, palette))
            {
               throw new ManifestError($"includes: {relative}: palette {JsonText.repr(name)} is defined twice");
            }
         }

         // Its own paths count from its folder; the deeper ones are whole already.
         included.AddRange(merged.array("assets")!.Select(
            asset => map_paths(asset, text => Path.GetFullPath(Path.Combine(inner, text)))));
         included.AddRange(deeper);
         texts.AddRange(more);
      }

      foreach (string relative in paths_of(manifest, TEXT_TABLES))
      {
         texts.AddRange(load_table(Path.GetFullPath(Path.Combine(folder, relative)), files));
      }

      JsonArray assets = AssetInput.entries(manifest.get("assets", new JsonArray()),
                                            "manifest: assets must be a list");
      manifest.Remove(INCLUDES);
      manifest.Remove(TEXT_TABLES);
      manifest["palettes"] = palettes;
      manifest["assets"] = assets;
      return (manifest, included, texts);
   }

   private static IEnumerable<string> paths_of(JsonObject manifest, string key)
   {
      object? value = manifest.get(key);
      return !PythonValues.is_true(value) ? []
         : value is JsonArray list ? list.Select(PythonValues.text_of).ToList()
         : throw new ManifestError($"manifest: {key} must be a list");
   }

   private static object? read(string path, string key, string shown)
   {
      try
      {
         return JsonText.parse(File.ReadAllText(path));
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         throw new ManifestError($"{key}: cannot read {shown} ({FileProblems.reason(e, path)})");
      }
   }

   private static string relative_again(string path, string folder)
   {
      if (!Manifests.is_absolute(path))
      {
         return path;
      }

      try
      {
         return PathText.relative(path, folder);
      }
      catch (DocumentError e)
      {
         throw new ManifestError($"includes: {e.Message}");
      }
   }

   /// <summary>A copy of an asset (or a part of one) with its files' paths changed.</summary>
   private static object? map_paths(object? value, Func<string, string> change)
   {
      switch (value)
      {
         case JsonArray list:
            return new JsonArray(list.Select(entry => map_paths(entry, change)));

         case JsonObject node:
            // A text box's font is another asset's key.
            string? other = node.get("kind") switch
            {
               "tiles" or "tilemap" => "data",
               "text_box" => null,
               _ => "font",
            };
            JsonObject changed = [];

            foreach ((string key, object? entry) in node)
            {
               changed[key] = entry is string path && (key == "image" || key == other) ? change(path)
                                                                                       : map_paths(entry, change);
            }

            return changed;

         default:
            return value;
      }
   }

   /// <summary>Reads a text table.</summary>
   public static List<TableText> load_table(string path, ICollection<string>? files = null)
   {
      string where = Path.GetFileName(path);
      object? content = read(path, TEXT_TABLES, where);
      files?.Add(path);
      return table_texts(content, path);
   }

   /// <summary>The texts of a text table's content.</summary>
   public static List<TableText> table_texts(object? content, string path)
   {
      string where = Path.GetFileName(path);

      if (content is not JsonObject given || given.text("schema") != TABLE_SCHEMA)
      {
         throw new ManifestError($"{where}: schema must be '{TABLE_SCHEMA}'");
      }

      JsonObject table = Manifests.check_keys(given, table_keys, where);
      JsonObject? box = table.child("box");

      if (table.get("box") is not null)
      {
         Manifests.check_keys(box ?? throw new ManifestError($"{where}: box is {{\"font\", \"width\", \"lines\"}}"),
                              box_keys, $"{where}: box");
      }

      string folder = Path.GetDirectoryName(path)!;
      Dictionary<string, string> fonts = (table.child("fonts") ?? []).ToDictionary(
         entry => entry.Key, entry => Path.GetFullPath(Path.Combine(folder, PythonValues.text_of(entry.Value))));

      if (table.child("texts") is not JsonObject texts)
      {
         throw new ManifestError($"{where}: texts is an object of key -> text");
      }

      string? language = name_of(table.get("language"));
      return texts.Select(entry =>
      {
         string at = $"{where}: {entry.Key}";
         JsonObject? settings = entry.Value as JsonObject;
         string text = entry.Value as string ?? settings?.text("text") ??
                       throw new ManifestError($"{at}: a text or {{\"text\": ...}}");
         object? wrap = settings?.get("wrap", WRAP_AUTO) ?? (settings is null ? WRAP_AUTO : null);

         if (wrap is not (WRAP_ORIGINAL or WRAP_AUTO))
         {
            throw new ManifestError($"{at}: wrap is one of {WRAP_ORIGINAL}, {WRAP_AUTO}");
         }

         object? font = settings?.ContainsKey("font") == true ? settings.get("font") : box?.get("font");

         if (font is not null && (font is not string name || !fonts.ContainsKey(name)))
         {
            throw new ManifestError($"{at}: font {JsonText.repr(font)} is not one of the table's fonts");
         }

         return new TableText(entry.Key, text, wrap is WRAP_AUTO, font as string, box, fonts, where, language);
      }).ToList();
   }
}
