using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets;

/// <summary>The assets of an asset manifest and the edits of their list; every change runs inside the document's edit.
/// </summary>
public static class AssetList
{
   /// <summary>The assets, or those of one kind.</summary>
   public static IEnumerable<JsonObject> assets(this Document manifest, string? kind = null)
   {
      return (manifest.data.array("assets") ?? []).objects().Where(a => kind is null || a.text("kind") == kind);
   }

   /// <summary>The asset with a key, or null.</summary>
   public static JsonObject? find_asset(this Document manifest, string? key)
   {
      return key is null ? null : manifest.assets().FirstOrDefault(a => a.text("key") == key);
   }

   /// <summary>The asset with a key.</summary>
   /// <exception cref="DocumentError">There is none.</exception>
   public static JsonObject asset(this Document manifest, string key)
   {
      return manifest.find_asset(key) ?? throw new DocumentError($"no asset {JsonText.repr(key)}");
   }

   /// <summary>Refuses a key that is malformed or stands for the same asset as another one's.</summary>
   /// <param name="manifest">The manifest.</param>
   /// <param name="key">The new key.</param>
   /// <param name="ignored">An asset that may have it: the one being renamed.</param>
   public static void check_new_key(this Document manifest, object? key, JsonObject? ignored = null)
   {
      uint hash;

      try
      {
         hash = AssetInput.key_of(key, "asset");
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }

      foreach (JsonObject other in manifest.assets().Where(a => !ReferenceEquals(a, ignored)))
      {
         if (hash_of(other.get("key")) == hash)
         {
            throw new DocumentError(
               $"{JsonText.repr(key)} is the same key as existing {JsonText.repr(other.get("key"))}");
         }
      }
   }

   /// <summary>Adds an asset, at the end or before a place.</summary>
   public static JsonObject add_asset(this Document manifest, JsonObject added, int? index = null)
   {
      manifest.check_new_key(added.get("key"));
      JsonArray list = manifest.data.array_or_new("assets");
      list.Insert(index ?? list.Count, added);
      return added;
   }

   /// <summary>Removes an asset.</summary>
   public static void remove_asset(this Document manifest, string key)
   {
      JsonObject removed = manifest.asset(key);
      manifest.data.array("assets")!.RemoveAll(a => ReferenceEquals(a, removed));
   }

   /// <summary>Renames an asset; the lists that name it follow.</summary>
   public static void rename_asset(this Document manifest, string old, string key)
   {
      JsonObject renamed = manifest.asset(old);
      manifest.check_new_key(key, renamed);
      renamed["key"] = key;

      foreach (JsonObject list in manifest.assets("list").ToList())
      {
         list["items"] = new JsonArray((list.array("items") ?? []).Select(i => i is string name && name == old ? key
                                                                          : i));
      }
   }

   /// <summary>A key's hash, or null when the key is malformed.</summary>
   public static uint? hash_of(object? key)
   {
      try
      {
         return AssetInput.key_of(key, "");
      }
      catch (ManifestError)
      {
         return null;
      }
   }
}
