using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Worlds.MapFormat;

namespace Jade.Core.Worlds;

/// <summary>A tileset's metatile names in order (none for a tileset the world does not have).</summary>
public delegate IReadOnlyList<string> MetatileNames(string tileset);

/// <summary>
/// A map's metatile dictionary (the "tileset/metatile" names its cells index), the tilesets it draws from and its
/// behavior dictionary. A dictionary lists the metatiles painted, or is "all": every metatile of the map's tilesets.
/// </summary>
public static class MapDictionary
{
   /// <summary>Parts the tileset from the metatile in a name.</summary>
   private const char SEPARATOR = '/';

   /// <summary>The tileset of a "tileset/metatile" name.</summary>
   public static string tileset_of(string name) => name.Split(SEPARATOR, 2)[0];

   /// <summary>Whether a map's dictionary is every metatile of its tilesets.</summary>
   public static bool uses_all(JsonObject map) => map.text("metatiles") == ALL_METATILES;

   /// <summary>
   /// The tilesets a map draws from: its list, or without one the tilesets its dictionary uses, in the world's order.
   /// </summary>
   public static List<string> tilesets(JsonObject map, IReadOnlyList<string>? world_tilesets = null)
   {
      if (map.array("tilesets") is JsonArray listed)
      {
         return listed.OfType<string>().ToList();
      }

      List<string> used = listed_names(map).Select(tileset_of).Where(t => t.Length > 0).Distinct().ToList();

      if (world_tilesets is null)
      {
         return used;
      }

      List<string> order = world_tilesets.ToList();
      return used.OrderBy(t => order.Contains(t) ? order.IndexOf(t) : order.Count).ToList();
   }

   /// <summary>A map's dictionary, resolved.</summary>
   public static List<string> names(JsonObject map, MetatileNames metatiles)
   {
      return uses_all(map) ? every_metatile(tilesets(map), metatiles) : listed_names(map);
   }

   /// <summary>
   /// The dictionary index of a metatile, added when missing. A map that lists its tilesets takes only theirs.
   /// </summary>
   public static int index_of(JsonObject map, string name, MetatileNames metatiles)
   {
      if (map.array("tilesets") is JsonArray listed && !listed.Contains(tileset_of(name)))
      {
         string offered = listed.Count > 0 ? string.Join(", ", listed) : "none";
         throw new DocumentError($"{JsonText.repr(name)} is not from one of this map's tilesets ({offered})");
      }

      if (uses_all(map))
      {
         int found = names(map, metatiles).IndexOf(name);
         return found >= 0 ? found : throw new DocumentError(
            $"{JsonText.repr(name)} is not a metatile of this map's tilesets");
      }

      JsonArray dictionary = map.array_or_new("metatiles");
      int index = dictionary.IndexOf(name);

      if (index >= 0)
      {
         return index;
      }

      if (dictionary.Count >= MAX_METATILES)
      {
         throw new DocumentError($"the map's metatile dictionary is full ({MAX_METATILES} entries)");
      }

      dictionary.Add(name);
      return dictionary.Count - 1;
   }

   /// <summary>Drops dictionary entries no layer or border uses, renumbering the cells.</summary>
   public static void compact(JsonObject map)
   {
      if (uses_all(map) || map.array("metatiles") is not JsonArray dictionary)
      {
         return;
      }

      HashSet<long> used = [];
      each_entry_row(map, row => used.UnionWith(row.OfType<long>()));
      List<int> keep = Enumerable.Range(0, dictionary.Count).Where(i => used.Contains(i)).ToList();

      if (keep.Count == dictionary.Count)
      {
         return;
      }

      Dictionary<long, long> new_index = keep.Select((old, position) => (old, position))
                                             .ToDictionary(p => (long)p.old, p => (long)p.position);
      map["metatiles"] = new JsonArray(keep.Select(i => dictionary[i]));
      each_entry_row(map, row => replace(row, v => new_index.TryGetValue(v, out long index) ? index : throw new
         DocumentError($"the map is damaged: a cell shows metatile {v}, past its dictionary")));
   }

   /// <summary>
   /// Sets the tilesets a map draws from. Refused while metatiles of a tileset left out are still painted. An "all"
   /// dictionary is renumbered, so the map shows the same metatiles.
   /// </summary>
   public static void set_tilesets(JsonObject map, IEnumerable<string> new_tilesets,
                                   IReadOnlyList<string> world_tilesets, MetatileNames metatiles)
   {
      List<string> chosen = new_tilesets.Distinct().ToList();

      if (chosen.Find(t => !world_tilesets.Contains(t)) is string unknown)
      {
         throw new DocumentError($"the world has no tileset {JsonText.repr(unknown)}");
      }

      if (uses_all(map))
      {
         renumber(map, names(map, metatiles), every_metatile(chosen, metatiles));
      }
      else
      {
         compact(map);
         List<string> painted = listed_names(map).Select(tileset_of).Except(chosen).Order(StringComparer.Ordinal)
                                                 .ToList();

         if (painted.Count > 0)
         {
            throw new DocumentError(
               $"metatiles of {string.Join(", ", painted)} are still painted on this map; erase them first");
         }
      }

      map["tilesets"] = new JsonArray(chosen);
   }

   /// <summary>Makes a map's dictionary "all", or the list of metatiles painted; the map looks the same.</summary>
   public static void set_uses_all(JsonObject map, bool all, MetatileNames metatiles)
   {
      if (all == uses_all(map))
      {
         return;
      }

      if (!all)
      {
         map["metatiles"] = new JsonArray(names(map, metatiles));
         compact(map);
         return;
      }

      if (map.array("tilesets") is null)
      {
         throw new DocumentError("an \"all\" dictionary needs the map's tilesets (choose them first)");
      }

      renumber(map, listed_names(map), every_metatile(tilesets(map), metatiles));
      map["metatiles"] = ALL_METATILES;
   }

   /// <summary>
   /// Renumbers a map with an "all" dictionary after the metatiles of one of its tilesets changed their order.
   /// </summary>
   /// <param name="map">The map.</param>
   /// <param name="tileset">The tileset that changed.</param>
   /// <param name="before">Its metatiles before the change.</param>
   /// <param name="metatiles">The metatiles of every tileset now.</param>
   public static void follow_order(JsonObject map, string tileset, IReadOnlyList<string> before,
                                   MetatileNames metatiles)
   {
      List<string> uses = tilesets(map);

      if (uses_all(map) && uses.Contains(tileset))
      {
         renumber(map, every_metatile(uses, t => t == tileset ? before : metatiles(t)),
                  every_metatile(uses, metatiles));
      }
   }

   /// <summary>Changes a metatile's name in a map's own dictionary.</summary>
   /// <returns>Whether the map names it.</returns>
   public static bool rename(JsonObject map, string old, string name)
   {
      if (map.array("metatiles") is not JsonArray dictionary || dictionary.IndexOf(old) is not (>= 0 and int index))
      {
         return false;
      }

      dictionary[index] = name;
      return true;
   }

   // -- behaviors -------------------------------------------------------------------------------------------------

   /// <summary>A map's behavior dictionary; without one it is the world's first behavior.</summary>
   public static List<string> behaviors(JsonObject map, IReadOnlyList<string> world_behaviors)
   {
      return map.array("behaviors") is { Count: > 0 } listed
         ? listed.OfType<string>().ToList()
         : [world_behaviors.Count > 0 ? world_behaviors[0] : DEFAULT_BEHAVIOR];
   }

   /// <summary>The behavior name of a painted cell ("?" past the dictionary).</summary>
   public static string behavior_name(JsonObject map, long cell, IReadOnlyList<string> world_behaviors)
   {
      List<string> listed = behaviors(map, world_behaviors);
      int index = (int)AttributeCell.get(cell, AttributeField.Behavior);
      return index < listed.Count ? listed[index] : "?";
   }

   /// <summary>The behavior dictionary index of a world behavior, added when missing.</summary>
   public static int behavior_index(JsonObject map, string name, IReadOnlyList<string> world_behaviors)
   {
      if (!world_behaviors.Contains(name))
      {
         throw new DocumentError($"the world has no behavior {JsonText.repr(name)}");
      }

      List<string> listed = behaviors(map, world_behaviors);

      if (!listed.Contains(name))
      {
         if (listed.Count >= MAX_BEHAVIORS)
         {
            throw new DocumentError($"the map's behavior dictionary is full ({MAX_BEHAVIORS} entries)");
         }

         listed.Add(name);
      }

      map["behaviors"] = new JsonArray(listed);
      return listed.IndexOf(name);
   }

   /// <summary>
   /// Drops behavior entries no cell uses, renumbering the cells. Entry 0 always stays: new cells have it.
   /// </summary>
   public static void compact_behaviors(JsonObject map)
   {
      if (map.array("behaviors") is not { Count: > 1 } listed)
      {
         return;
      }

      HashSet<long> used = [0];

      foreach (JsonArray row in attribute_rows(map))
      {
         used.UnionWith(row.OfType<long>().Select(v => AttributeCell.get(v, AttributeField.Behavior)));
      }

      List<int> keep = Enumerable.Range(0, listed.Count).Where(i => used.Contains(i)).ToList();

      if (keep.Count == listed.Count)
      {
         return;
      }

      map["behaviors"] = new JsonArray(keep.Select(i => listed[i]));

      foreach (JsonArray row in attribute_rows(map))
      {
         replace(row, v => AttributeCell.with(
            v, AttributeField.Behavior, keep.IndexOf((int)AttributeCell.get(v, AttributeField.Behavior))));
      }
   }

   // -- helpers ---------------------------------------------------------------------------------------------------

   private static List<string> listed_names(JsonObject map)
   {
      return map.array("metatiles")?.OfType<string>().ToList() ?? [];
   }

   private static List<string> every_metatile(IEnumerable<string> tilesets, MetatileNames metatiles)
   {
      return tilesets.SelectMany(t => metatiles(t).Select(m => $"{t}{SEPARATOR}{m}")).ToList();
   }

   /// <summary>Renumbers a map's cells from one dictionary to another, by name.</summary>
   private static void renumber(JsonObject map, List<string> old, List<string> next)
   {
      if (next.Count > MAX_METATILES)
      {
         throw new DocumentError(
            $"the map's tilesets offer {next.Count} metatiles; a dictionary holds {MAX_METATILES}");
      }

      if (old.SequenceEqual(next))
      {
         return;
      }

      Dictionary<string, long> position = [];

      for (int i = 0; i < next.Count; i++)
      {
         position[next[i]] = i;
      }

      each_entry_row(map, row => replace(row, v =>
      {
         string? name = v >= 0 && v < old.Count ? old[(int)v] : null;
         return name is not null && position.TryGetValue(name, out long index) ? index : throw new DocumentError(
            $"metatile {JsonText.repr(name is null ? v : name)} is painted on this map but leaves its dictionary; " +
            $"erase it first");
      }));
   }

   private static void replace(JsonArray row, Func<long, long> change)
   {
      for (int i = 0; i < row.Count; i++)
      {
         if (row[i] is long old)
         {
            row[i] = change(old);
         }
      }
   }

   private static IEnumerable<JsonArray> attribute_rows(JsonObject map)
   {
      return MapCells.chunks(map).SelectMany(chunk => chunk.array("cells")?.OfType<JsonArray>() ?? []);
   }

   /// <summary>Visits every row of dictionary indices: the border's patterns, then the chunks' grids.</summary>
   private static void each_entry_row(JsonObject map, Action<JsonArray> visit)
   {
      IEnumerable<JsonArray> border = map.child("border")?.array("layers")?.OfType<JsonArray>() ?? [];
      IEnumerable<JsonArray> grids = MapCells.chunks(map)
                                             .SelectMany(chunk => chunk.array("layers")?.OfType<JsonArray>() ?? [])
                                             .SelectMany(grid => grid.OfType<JsonArray>());

      foreach (JsonArray row in border.Concat(grids).ToList())
      {
         visit(row);
      }
   }
}
