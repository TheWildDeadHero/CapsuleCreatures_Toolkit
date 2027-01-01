using System.Text.Json;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>A cell of a map that has a door.</summary>
/// <param name="cell">The cell: the door's bottom-left one.</param>
/// <param name="door">The door asset.</param>
/// <param name="how">What gives it the door.</param>
public sealed record DoorCell(Cell cell, string door, string how);

/// <summary>Doors a world binds to metatiles, and the cells of its maps that have one.</summary>
public static class WorldDoors
{
   private const string KEY = "doors";
   private const string ASSETS_KEY = "assets";
   private const string ASSETS_FILE = "assets.json";
   private const string DOOR_KIND = "door";

   /// <summary>The bindings.</summary>
   public static List<JsonObject> bindings(JsonObject world) => world.array(KEY)?.objects().ToList() ?? [];

   /// <summary>Binds a door to every cell showing a metatile.</summary>
   /// <returns>The binding's number.</returns>
   public static int add(JsonObject world, string tileset, string metatile, string door)
   {
      JsonArray raw = copy(world);
      raw.Add(new JsonObject { ["tileset"] = tileset, ["metatile"] = metatile, ["door"] = door });
      store(world, raw);
      return raw.Count - 1;
   }

   /// <summary>Changes a binding.</summary>
   public static void set(JsonObject world, int index, string tileset, string metatile, string door)
   {
      JsonArray raw = copy(world);
      JsonObject binding = at(raw, index);
      (binding["tileset"], binding["metatile"], binding["door"]) = (tileset, metatile, door);
      store(world, raw);
   }

   /// <summary>Removes a binding.</summary>
   public static void remove(JsonObject world, int index)
   {
      JsonArray raw = copy(world);
      at(raw, index);
      raw.RemoveAt(index);

      if (raw.Count > 0)
      {
         world[KEY] = raw;
      }
      else
      {
         world.Remove(KEY);
      }
   }

   private static JsonArray copy(JsonObject world) => (JsonArray)JsonValues.copy(world.array(KEY) ?? [])!;

   private static JsonObject at(JsonArray raw, int index)
   {
      return index >= 0 && index < raw.Count && raw[index] is JsonObject binding
         ? binding
         : throw new DocumentError($"no door binding {index}");
   }

   private static void store(JsonObject world, JsonArray raw)
   {
      Edits.refuse(() => WorldLinks.doors(new JsonObject { [KEY] = raw }, [], new Dictionary<string, MapEvents>()));
      world[KEY] = raw;
   }

   // -- where doors are -------------------------------------------------------------------------------------------

   /// <summary>The cells of a map with a door: its warps' own, then those a bound metatile gives one.</summary>
   /// <param name="world">The world.</param>
   /// <param name="map_name">The map.</param>
   /// <param name="door">Only this door, or null.</param>
   public static List<DoorCell> cells(World world, string map_name, string? door = null)
   {
      List<DoorCell> found = [];
      IEnumerable<JsonObject> warps = world.map(map_name).data.child("events")?.array("warps")?.objects() ?? [];

      foreach ((int i, JsonObject warp) in warps.Index())
      {
         if (warp.text("door") is string own && (door is null || own == door) && Cells.of(warp.get("at")) is Cell cell)
         {
            found.Add(new DoorCell(cell, own, $"warp {i}"));
         }
      }

      List<JsonObject> rules = bindings(world.file.data).Where(b => door is null || b.text("door") == door).ToList();

      if (rules.Count == 0 || world.compiled_map(map_name).value is not CompiledMap map)
      {
         return found;
      }

      Dictionary<int, (string door, string metatile)> bound = [];

      foreach ((int id, string name) in map.dictionary.Index())
      {
         string[] parts = name.Split('/', 2);
         JsonObject? rule = rules.Find(b => b.text("metatile") == parts[1] &&
                                            (b.text("tileset") == WorldLinks.ANY_TILESET ||
                                             b.text("tileset") == parts[0]));

         if (rule is not null)
         {
            bound[id] = (rule.text("door") ?? "", name);
         }
      }

      if (bound.Count == 0)
      {
         return found;
      }

      HashSet<Cell> seen = found.Select(f => f.cell).ToHashSet();

      foreach (Cell cell in map.area.cells().Where(c => !seen.Contains(c) && map.cell_at(c) != CompiledMap.UNPAINTED))
      {
         for (int layer = 0; layer < map.layers.Count; layer++)
         {
            if (bound.TryGetValue(map.metatile_at(layer, cell), out (string door, string metatile) hit))
            {
               found.Add(new DoorCell(cell, hit.door, $"metatile {hit.metatile}"));
               break;
            }
         }
      }

      return found;
   }

   /// <summary>The first cell of the world with a door, or null.</summary>
   /// <param name="world">The world.</param>
   /// <param name="door">The door.</param>
   /// <param name="first">A map to look at first, or null.</param>
   public static (string map, DoorCell place)? find(World world, string door, string? first = null)
   {
      List<string?> tilesets = bindings(world.file.data).Where(b => b.text("door") == door)
                                                        .Select(b => b.text("tileset")).ToList();
      IEnumerable<string> maps = world.map_names.Where(m => m == first).Concat(world.map_names.Where(
         m => m != first && (tilesets.Contains(WorldLinks.ANY_TILESET) ||
                             world.map_head(m).tilesets.Any(t => tilesets.Contains(t)))));

      foreach (string map in maps)
      {
         if (cells(world, map, door) is [DoorCell place, ..])
         {
            return (map, place);
         }
      }

      return null;
   }

   /// <summary>Every door the world binds or its game's assets hold.</summary>
   public static List<string> doors(World world)
   {
      IEnumerable<string?> names = bindings(world.file.data).Select(b => b.text("door"));

      foreach (string path in NearbyFiles.find(world.file.path, ASSETS_KEY, ASSETS_FILE))
      {
         try
         {
            names = names.Concat(JsonText.load(path).array("assets")?.objects()
                                         .Where(a => a.text("kind") == DOOR_KIND).Select(a => a.text("key")) ?? []);
         }
         catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
         {
            // A broken asset manifest is the Assets page's to report.
         }
      }

      return names.OfType<string>().Distinct().Order(Text.PythonText.order).ToList();
   }
}
