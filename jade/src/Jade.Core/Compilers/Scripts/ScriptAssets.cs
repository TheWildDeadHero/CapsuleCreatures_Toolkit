using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Scripts;

/// <summary>The assets a game's manifest declares, with those of the manifests and text tables it includes.</summary>
internal sealed class ScriptAssets
{
   private const string TABLE_SCHEMA = "capsule.texts/1";

   private static readonly HashSet<string> manifest_keys =
      ["schema", "id", "palettes", "assets", "includes", "text_tables", "language", "fallback_language"];

   private static readonly HashSet<string> table_keys = ["schema", "language", "box", "fonts", "texts", "editor"];
   private static readonly HashSet<string> box_keys = ["font", "width", "lines"];
   private static readonly string[] wraps = ["original", "auto"];

   private readonly Dictionary<uint, string?> kinds = [];
   private readonly HashSet<string> seen = [];
   private readonly List<string> read = [];

   /// <summary>The files read besides the manifest itself.</summary>
   public IReadOnlyList<string> files => read;

   /// <summary>Reads a manifest.</summary>
   /// <exception cref="IOException">A file cannot be read.</exception>
   /// <exception cref="ManifestError">A file breaks a rule.</exception>
   public static ScriptAssets load(string path)
   {
      ScriptAssets found = new();
      List<string> texts = [];
      found.add(ManifestFiles.json(path), Path.GetDirectoryName(path) ?? "", texts);

      foreach (string key in texts)
      {
         found.note(key, "text");
      }

      return found;
   }

   /// <summary>The number of an asset reference such as "text:hello".</summary>
   /// <exception cref="ManifestError">It is no reference.</exception>
   public static uint key(string reference, string where)
   {
      const uint ITEM_KEY = 0xFFFFFFFF;
      const string ITEM = "$item";
      int colon = reference.IndexOf(':');
      return reference == ITEM ? ITEM_KEY
         : colon >= 0 ? Manifests.asset_key(reference[..colon], reference[(colon + 1)..], where)
         : throw new ManifestError($"{where}: asset reference must be 'namespace:NAME', got " +
                                   JsonText.repr(reference));
   }

   /// <summary>The kind of an asset, or null when the game has none of that number.</summary>
   public string? kind_of(uint key) => kinds.GetValueOrDefault(key);

   private void note(string reference, string? kind)
   {
      try
      {
         kinds[key(reference, "asset")] = kind;
      }
      catch (ManifestError)
      {
         // The asset compiler refuses it; scripts can name none like it.
      }
   }

   /// <summary>Reads a manifest and what it includes; assets of the same key follow the engine's order.</summary>
   private void add(object? given, string folder, List<string> texts, HashSet<string>? outer_palettes = null)
   {
      JsonObject manifest = Manifests.check_keys(Manifests.strip(given), manifest_keys, "manifest");
      HashSet<string> palettes = (manifest.child("palettes") ?? []).Keys.ToHashSet();

      foreach (JsonObject asset in (manifest.array("assets") ?? []).objects())
      {
         if (asset.text("key") is string key)
         {
            note(key, asset.text("kind"));
         }
      }

      foreach (object? entry in manifest.array("includes") ?? [])
      {
         string name = entry as string ?? JsonText.repr(entry);
         string path = PathText.real(Path.Combine(folder, name));

         if (!seen.Add(path))
         {
            throw new ManifestError($"includes: {name} is included twice (or includes itself)");
         }

         object? included = read_file(path, reason => $"includes: cannot read {name} ({reason})");
         HashSet<string> inner = [];
         add(included, Path.GetDirectoryName(path)!, texts, inner);

         foreach (string palette in inner)
         {
            if (!palettes.Add(palette))
            {
               throw new ManifestError($"includes: {name}: palette {JsonText.repr(palette)} is defined twice");
            }
         }
      }

      foreach (object? entry in manifest.array("text_tables") ?? [])
      {
         add_table(PathText.real(Path.Combine(folder, entry as string ?? JsonText.repr(entry))), texts);
      }

      outer_palettes?.UnionWith(palettes);
   }

   private object? read_file(string path, Func<string, string> message)
   {
      try
      {
         object? found = ManifestFiles.json(path);
         read.Add(path);
         return found;
      }
      catch (UnreadableFile e)
      {
         throw new ManifestError(message(e.Message));
      }
   }

   private void add_table(string path, List<string> texts)
   {
      string where = Path.GetFileName(path);

      if (read_file(path, reason => $"text_tables: cannot read {where} ({reason})") is not JsonObject table ||
          table.text("schema") != TABLE_SCHEMA)
      {
         throw new ManifestError($"{where}: schema must be '{TABLE_SCHEMA}'");
      }

      Manifests.check_keys(table, table_keys, where);
      JsonObject? box = table.child("box");

      if (table.get("box") is not null)
      {
         Manifests.check_keys(box ?? throw new ManifestError(
                                 $"{where}: box is {{\"font\", \"width\", \"lines\"}}"), box_keys, $"{where}: box");
      }

      if (table.child("texts") is not JsonObject entries)
      {
         throw new ManifestError($"{where}: texts is an object of key -> text");
      }

      foreach ((string key, object? given) in entries)
      {
         JsonObject? entry = given is string text ? new JsonObject { ["text"] = text } : given as JsonObject;

         if (entry?.text("text") is null)
         {
            throw new ManifestError($"{where}: {key}: a text or {{\"text\": ...}}");
         }

         if (!wraps.Contains(entry.get("wrap", wraps[^1]) as string))
         {
            throw new ManifestError($"{where}: {key}: wrap is one of {string.Join(", ", wraps)}");
         }

         object? font = entry.get("font", box?.get("font"));

         if (font is not null && (font is not string name || table.child("fonts")?.ContainsKey(name) != true))
         {
            throw new ManifestError($"{where}: {key}: font {JsonText.repr(font)} is not one of the table's fonts");
         }

         texts.Add(key);
      }
   }
}
