using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Core.Games;

/// <summary>A new game's world: a tileset of simple shapes and one map a little larger than the screen.</summary>
internal static class StarterWorld
{
   /// <summary>The tileset's name.</summary>
   private const string TILESET = "basic";

   /// <summary>The map's name.</summary>
   private const string START_MAP = "start";

   private const string SHEET = "shapes";
   private const string GROUND = "ground";
   private const string PATH = "path";
   private const string WALL = "wall";
   private const string FACING = "down";
   private const string VIDEO_HEADER = "capsule/hal/video.h";

   private const int SCREEN_WIDTH = 240;
   private const int SCREEN_HEIGHT = 160;
   private const int BLOCK = Tile.SIZE * TILES_ACROSS;
   private const int TILES_ACROSS = 2;
   private const int BACK_LAYER = 0;
   private const int BLOCKED = 1;

   /// <summary>The metatiles in the order they stand on the sheet.</summary>
   private static readonly IReadOnlyList<string> metatiles = [GROUND, PATH, WALL];

   // The sheet's palette. Shapes count its colors from 1; 0 is transparent.
   private static readonly IReadOnlyList<string> palette =
      ["#58a838", "#387828", "#d0b070", "#a08048", "#888888", "#505050"];

   private enum Paint
   {
      Ground = 1,
      GroundDot,
      Path,
      PathDot,
      Wall,
      WallLine,
   }

   /// <summary>Fills an empty world.</summary>
   /// <param name="world">The world; its tileset is written at once, the rest is left unsaved.</param>
   /// <returns>What was made, a line for each.</returns>
   public static List<string> fill(World world)
   {
      if (world.tileset_names.Contains(TILESET) || world.map_names.Contains(START_MAP))
      {
         throw new DocumentError($"the world has a tileset '{TILESET}' or a map '{START_MAP}' already");
      }

      int w = map_size("kScreenWidth", SCREEN_WIDTH);
      int h = map_size("kScreenHeight", SCREEN_HEIGHT);
      Cell start = new(w / 2, h / 2);
      add_tileset(world);
      add_map(world, w, h, start);
      return
      [
         $"tileset {TILESET}: {metatiles.Count} simple-shape metatiles ({string.Join(", ", metatiles)})",
         $"map {START_MAP}: {w} x {h}, start at {start.x},{start.y} facing {FACING}",
      ];
   }

   /// <summary>Metatiles that cover the screen, in whole chunks.</summary>
   private static int map_size(string constant, int missing)
   {
      int pixels = (int)EngineFolder.header_constant(VIDEO_HEADER, constant, missing);
      int blocks = (pixels + BLOCK - 1) / BLOCK;
      return (blocks + MapFormat.CHUNK_MASK) / MapFormat.CHUNK * MapFormat.CHUNK;
   }

   private static void add_tileset(World world)
   {
      int sheet_tiles = metatiles.Count * TILES_ACROSS;
      JsonObject made = EmptyDocuments.of(MapFormat.TILESET_SCHEMA);
      made["id"] = TILESET;
      made["editor"] = new JsonObject
      {
         ["notes"] = "New game's tileset: simple shapes drawn by the engine's compiler (no image). Add sheets and " +
                     "metatiles on the Tileset tab, or replace it.",
      };
      made["sheets"] = new JsonArray
      {
         new JsonObject
         {
            ["name"] = SHEET,
            ["palette"] = new JsonArray(palette),
            ["size"] = new JsonArray { (long)(sheet_tiles * Tile.SIZE), (long)BLOCK },
            ["shapes"] = shapes(),
         },
      };
      made["metatiles"] = new JsonArray(metatiles.Select((name, i) =>
      {
         int tile = i * TILES_ACROSS;
         int[] tiles = [tile, tile + 1, tile + sheet_tiles, tile + sheet_tiles + 1];
         return new JsonObject
         {
            ["name"] = name, ["tiles"] = new JsonArray(tiles.Select(number => $"{SHEET}:{number}")),
         };
      }));
      string relative = $"tilesets/{TILESET}.json";
      string path = PlainPath.below(world.file.folder, relative);

      if (Path.Exists(path))
      {
         throw new DocumentError($"{relative} already exists");
      }

      JsonText.save(path, made);
      world.file.edit("Add tileset", () => world.file.data.child_or_new("tilesets")[TILESET] = relative);
   }

   /// <summary>The sheet's shapes: green ground and a sand path, both with darker dots, and a brick wall.</summary>
   private static JsonArray shapes()
   {
      const int GROUND_DOTS = 8;
      const int PATH_DOTS = 6;
      const int PATH_X = BLOCK;
      const int WALL_X = PATH_X + BLOCK;
      const int LINE = 1;
      const int HALF = BLOCK / 2;
      const int SEAM_Y = HALF - LINE;

      return
      [
         shape("rect", 0, 0, BLOCK, BLOCK, Paint.Ground),
         shape("dots", 0, 0, BLOCK, BLOCK, Paint.GroundDot, ("count", GROUND_DOTS), ("seed", 1), ("size", 1)),
         shape("rect", PATH_X, 0, BLOCK, BLOCK, Paint.Path),
         shape("dots", PATH_X, 0, BLOCK, BLOCK, Paint.PathDot, ("count", PATH_DOTS), ("seed", 2), ("size", 1)),
         shape("rect", WALL_X, 0, BLOCK, BLOCK, Paint.Wall),
         shape("frame", WALL_X, 0, BLOCK, BLOCK, Paint.WallLine, ("width", LINE)),
         // One seam across, and one down in each half at different places.
         shape("rect", WALL_X, SEAM_Y, BLOCK, LINE, Paint.WallLine),
         shape("rect", WALL_X + HALF, 0, LINE, SEAM_Y, Paint.WallLine),
         shape("rect", WALL_X + HALF / 2, SEAM_Y, LINE, BLOCK - SEAM_Y, Paint.WallLine),
      ];
   }

   private static JsonObject shape(string kind, int x, int y, int w, int h, Paint color,
                                   params ReadOnlySpan<(string key, long value)> more)
   {
      JsonObject made = new()
      {
         ["shape"] = kind,
         ["x"] = (long)x,
         ["y"] = (long)y,
         ["w"] = (long)w,
         ["h"] = (long)h,
         ["color"] = (long)color,
      };

      foreach ((string key, long value) in more)
      {
         made[key] = value;
      }

      return made;
   }

   private static void add_map(World world, int w, int h, Cell start)
   {
      Document map = world.add_map(START_MAP, [TILESET], []);
      map.edit("Starter map", () =>
      {
         JsonObject data = map.data;
         data["editor"] = new JsonObject
         {
            ["notes"] = "New game's first map: ground in a ring of wall (blocked), a path across the middle where " +
                        "the world starts. Paint it on the Map tab.",
         };
         int[] tiles = metatiles.Select(
            name => MapDictionary.index_of(data, $"{TILESET}/{name}", world.metatile_names)).ToArray();
         int wall = tiles[metatiles.Count - 1];
         MapCells.paint_all(data, BACK_LAYER, new CellArea(0, 0, w, h).cells(), _ => tiles[0]);
         MapCells.paint_all(data, BACK_LAYER, new CellArea(0, start.y, w, 1).cells(), _ => tiles[1]);
         CellArea[] sides = [new(0, 0, w, 1), new(0, h - 1, w, 1), new(0, 0, 1, h), new(w - 1, 0, 1, h)];

         foreach (Cell cell in sides.SelectMany(side => side.cells()))
         {
            MapCells.paint(data, BACK_LAYER, cell, wall);
            MapCells.set_attribute(data, cell, AttributeField.Collision, BLOCKED);
         }

         // Outside the map: wall on the back layer, nothing on the others.
         data["border"] = new JsonObject
         {
            ["size"] = new JsonArray { 1L, 1L },
            ["layers"] = new JsonArray(MapLayers.of(data).Select(
               (_, layer) => new JsonArray { layer == BACK_LAYER ? (long)wall : null })),
         };
      });
      world.file.edit("Start position", () => world.file.data["start"] = new JsonObject
      {
         ["map"] = START_MAP, ["x"] = (long)start.x, ["y"] = (long)start.y, ["facing"] = FACING,
      });
   }
}
