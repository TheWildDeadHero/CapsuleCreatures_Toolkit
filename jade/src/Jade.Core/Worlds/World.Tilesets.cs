using System.Text.Json;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Tilesets;
using static Jade.Core.Worlds.MapFormat;

namespace Jade.Core.Worlds;

/// <summary>What a map says about itself without being opened.</summary>
/// <param name="tilesets">The tilesets it draws from.</param>
/// <param name="uses_all">Whether its dictionary is every metatile of them.</param>
/// <param name="location">Its location, or null.</param>
/// <param name="encounters">Its encounter tables' file, or null.</param>
/// <param name="override_sets">Its override sets' names.</param>
public sealed record MapHead(IReadOnlyList<string> tilesets, bool uses_all, string? location, string? encounters,
                             IReadOnlyList<string> override_sets)
{
   /// <summary>The head of a map's manifest.</summary>
   public static MapHead of(JsonObject map)
   {
      return new MapHead(MapDictionary.tilesets(map), MapDictionary.uses_all(map), map.text("location"),
                         map.text("encounters"),
                         map.array("override_sets")?.objects().Select(s => s.text("name") ?? "").ToList() ?? []);
   }
}

/// <content>Tilesets and the maps that follow their changes.</content>
public sealed partial class World
{
   private readonly Dictionary<string, (DateTime written, MapHead head)> heads = [];

   /// <summary>What a map says about itself; a map that isn't open is read without opening it.</summary>
   public MapHead map_head(string name)
   {
      string path = path_of("maps", name);

      if (documents.TryGetValue(path, out Document? open))
      {
         return MapHead.of(open.data);
      }

      DateTime written = File.GetLastWriteTimeUtc(path);

      if (!heads.TryGetValue(path, out (DateTime written, MapHead head) hit) || hit.written != written)
      {
         JsonObject data;

         try
         {
            data = JsonText.load(path);
         }
         catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
         {
            data = [];
         }

         heads[path] = hit = (written, MapHead.of(data));
      }

      return hit.head;
   }

   /// <summary>The tilesets most maps load together with a tileset: a fixed tileset's pictures may need them.</summary>
   public IReadOnlyList<string> companions(string name)
   {
      List<string> listed = tileset_names.ToList();
      return map_names.Select(m => map_head(m).tilesets).Where(uses => uses.Contains(name))
                      .Select(uses => uses.Where(listed.Contains).ToList()).GroupBy(uses => string.Join('\n', uses))
                      .OrderByDescending(same => same.Count()).ThenBy(same => same.Key, Text.PythonText.order)
                      .FirstOrDefault()?.First() ?? [name];
   }

   /// <summary>Adds an empty tileset (written with the next save).</summary>
   public Document add_tileset(string name) => add("tilesets", name, TILESET_SCHEMA, new_tileset(name));

   private static JsonObject new_tileset(string name)
   {
      return new JsonObject
      {
         ["schema"] = TILESET_SCHEMA, ["id"] = name, ["sheets"] = new JsonArray(), ["metatiles"] = new JsonArray(),
      };
   }

   /// <summary>
   /// Edits a tileset as one undo step. Maps whose dictionary is every metatile are renumbered, so they look the same.
   /// </summary>
   /// <param name="name">The tileset.</param>
   /// <param name="label">What Undo calls it.</param>
   /// <param name="change">The edit.</param>
   /// <returns>The maps that were renumbered.</returns>
   public List<string> edit_tileset(string name, string label, Action<Document> change)
   {
      Document document = tileset(name);
      List<string> before = metatile_names(name).ToList();
      List<string> followed = [];

      EditGroup.run(label, () => document.edit(label, () =>
      {
         change(document);

         if (before.SequenceEqual(metatile_names(name)))
         {
            return;
         }

         foreach (string map_name in map_names.Where(m => map_head(m) is { uses_all: true } head &&
                                                          head.tilesets.Contains(name)))
         {
            Document map_document = map(map_name);
            map_document.edit("Follow tileset",
                              () => MapDictionary.follow_order(map_document.data, name, before, metatile_names));
            followed.Add(map_name);
         }
      }));

      return followed;
   }

   /// <summary>Renames a metatile in its tileset and on every map, as one undo step.</summary>
   /// <returns>The maps that name it.</returns>
   public List<string> rename_metatile(string tileset_name, string old, string name)
   {
      const string LABEL = "Rename metatile";
      List<string> changed = [];

      EditGroup.run(LABEL, () =>
      {
         Document tiles = tileset(tileset_name);
         tiles.edit(LABEL, () => TilesetEdits.rename_metatile(tiles.data, old, name));

         foreach (string map_name in map_names)
         {
            Document document = map(map_name);

            if (document.data.array("metatiles")?.Contains($"{tileset_name}/{old}") == true)
            {
               document.edit(LABEL, () => MapDictionary.rename(document.data, $"{tileset_name}/{old}",
                                                               $"{tileset_name}/{name}"));
               changed.Add(map_name);
            }
         }
      });

      return changed;
   }

   private string path_of(string kind, string name)
   {
      return resolve(file.data.child(kind)?.text(name) ??
                     throw new DocumentError($"the world has no {kind[..^1]} {JsonText.repr(name)}"));
   }
}
