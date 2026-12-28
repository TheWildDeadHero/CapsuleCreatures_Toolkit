using System.Text;
using Jade.Core.Json;

namespace Jade.Core.Compilers;

/// <summary>A manifest rule was broken; the message says where and how.</summary>
public sealed class ManifestError(string message) : Exception(message);

/// <summary>Checks every compiler shares, with the engine compilers' wording.</summary>
public static class Manifests
{
   /// <summary>Key of editor-only data, dropped before compiling.</summary>
   private const string EDITOR_KEY = "editor";

   /// <summary>First character of keys that are dropped too.</summary>
   private const char PRIVATE_MARK = '_';

   /// <summary>Key of a connector plugin's block.</summary>
   private const string EXTENSION_KEY = "ext";

   /// <summary>Key of a map's per-cell connector blocks.</summary>
   private const string CELL_EXTENSION_KEY = "cell_ext";

   /// <summary>Starting value of the asset key hash (FNV-1a, 32 bits).</summary>
   private const uint HASH_BASIS = 0x811C9DC5;

   /// <summary>Multiplier of the asset key hash.</summary>
   private const uint HASH_PRIME = 0x01000193;

   /// <summary>The key that means "the current list item", which no asset may hash to.</summary>
   private const uint ITEM_KEY = 0xFFFFFFFF;

   /// <summary>A copy without editor-only data.</summary>
   public static object? strip(object? value)
   {
      switch (value)
      {
         case JsonObject source:
            JsonObject kept = [];

            foreach ((string key, object? entry) in source)
            {
               if (key != EDITOR_KEY && !key.StartsWith(PRIVATE_MARK))
               {
                  kept[key] = strip(entry);
               }
            }

            return kept;

         case JsonArray source:
            return new JsonArray(source.Select(strip));

         default:
            return value;
      }
   }

   /// <summary>A map without its plugins' connector blocks, which are checked on their own.</summary>
   public static JsonObject map_without_extensions(JsonObject map)
   {
      JsonObject kept = [];

      foreach ((string key, object? value) in map)
      {
         if (key is not (EXTENSION_KEY or CELL_EXTENSION_KEY))
         {
            kept[key] = value;
         }
      }

      foreach (JsonObject layer in kept.array("layers")?.objects() ?? [])
      {
         layer.Remove(EXTENSION_KEY);
      }

      return kept;
   }

   /// <summary>Refuses anything but an object with known keys.</summary>
   public static JsonObject check_keys(object? value, IReadOnlySet<string> allowed, string where)
   {
      if (value is not JsonObject found)
      {
         throw new ManifestError($"{where}: expected an object");
      }

      List<string> unknown = found.Keys.Where(k => !allowed.Contains(k)).Order(StringComparer.Ordinal).ToList();
      return unknown.Count == 0
         ? found
         : throw new ManifestError($"{where}: unknown key(s) {string.Join(", ", unknown)}");
   }

   /// <summary>A whole number inside a range.</summary>
   public static int integer(object? value, int lowest, int highest, string where)
   {
      return value is long number && number >= lowest && number <= highest
         ? (int)number
         : throw new ManifestError(
            $"{where}: expected an integer {lowest}-{highest}, got {JsonText.repr(value)}");
   }

   /// <summary>A list, or an empty one when the key is missing.</summary>
   public static JsonArray list(JsonObject from, string key, string message)
   {
      return from.get(key, new JsonArray()) as JsonArray ?? throw new ManifestError(message);
   }

   /// <summary>Text, or a default when the key is missing.</summary>
   public static string text(JsonObject from, string key, string? missing, string where)
   {
      return from.get(key, missing) as string ?? throw new ManifestError($"{where}: {key} must be text");
   }

   /// <summary>
   /// The 32-bit key of an asset: a hash of its namespace and its name in capitals, runs of spaces counted as one.
   /// </summary>
   public static uint asset_key(string name_space, string name, string where)
   {
      // The engine's tools capitalize a sharp s as two letters; .NET leaves it alone.
      string capitals = name.Normalize(NormalizationForm.FormC).ToUpperInvariant().Replace("\u00DF", "SS");
      string canonical = string.Join(' ', capitals
                                              .Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries));
      uint hash = HASH_BASIS;

      foreach (byte b in Encoding.UTF8.GetBytes($"{name_space}:{canonical}"))
      {
         hash = unchecked((hash ^ b) * HASH_PRIME);
      }

      return hash != ITEM_KEY ? hash : throw new ManifestError(
         $"{where}: {JsonText.repr($"{name_space}:{name}")} hashes to the reserved $item key; rename the asset");
   }

   /// <summary>
   /// Whether a manifest's path is absolute on any system the tools run on: "/x", "C:..." or "//server/share",
   /// also written with backslashes.
   /// </summary>
   public static bool is_absolute(string path)
   {
      string unified = path.Replace('\\', '/');
      return unified.StartsWith('/') || (unified.Length > 1 && char.IsAsciiLetter(unified[0]) && unified[1] == ':');
   }
}
