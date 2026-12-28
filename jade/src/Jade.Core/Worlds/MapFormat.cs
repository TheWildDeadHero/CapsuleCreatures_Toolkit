using Jade.Core.Documents;

namespace Jade.Core.Worlds;

/// <summary>Numbers and words of the map and tileset formats, as the engine's map compiler defines them.</summary>
public static class MapFormat
{
   /// <summary>World manifest schema.</summary>
   public const string WORLD_SCHEMA = "capsule.world/1";

   /// <summary>Tileset manifest schema.</summary>
   public const string TILESET_SCHEMA = "capsule.tileset/2";

   /// <summary>Map manifest schema.</summary>
   public const string MAP_SCHEMA = "capsule.map/2";

   /// <summary>Metatiles per chunk side.</summary>
   public const int CHUNK = 8;

   /// <summary>Shift from a metatile coordinate to its chunk's.</summary>
   public const int CHUNK_SHIFT = 3;

   /// <summary>Mask of a metatile coordinate's position inside its chunk.</summary>
   public const int CHUNK_MASK = CHUNK - 1;

   /// <summary>Cells of a chunk.</summary>
   public const int CHUNK_CELLS = CHUNK * CHUNK;

   /// <summary>Tile layers a map may have, one per GBA background.</summary>
   public const int MAX_LAYERS = 4;

   /// <summary>The highest background number.</summary>
   public const int MAX_BG = MAX_LAYERS - 1;

   /// <summary>The backmost draw priority; 0 is the front.</summary>
   public const int MAX_PRIORITY = 3;

   /// <summary>Entries a map's metatile dictionary may hold.</summary>
   public const int MAX_METATILES = 0xFFF;

   /// <summary>4bpp tiles a map's VRAM holds.</summary>
   public const int MAX_TILES = 1024;

   /// <summary>Background palette banks a map may use.</summary>
   public const int MAX_PALETTES = 13;

   /// <summary>Tile animations a map may run.</summary>
   public const int MAX_ANIMATIONS = 32;

   /// <summary>Entries a map's behavior dictionary may hold.</summary>
   public const int MAX_BEHAVIORS = 256;

   /// <summary>Largest border side, in metatiles.</summary>
   public const int MAX_BORDER_SIZE = 8;

   /// <summary>Map tags a world may declare.</summary>
   public const int MAX_MAP_TAGS = 16;

   /// <summary>Darkness levels a world may declare.</summary>
   public const int MAX_DARKNESS = 15;

   /// <summary>Darkness levels of a world that states none.</summary>
   public const int DEFAULT_DARKNESS_LEVELS = 4;

   /// <summary>Tile references of a metatile (2 x 2 tiles).</summary>
   public const int METATILE_TILES = 4;

   /// <summary>The "metatiles" value of a map whose dictionary is every metatile of its tilesets.</summary>
   public const string ALL_METATILES = "all";

   /// <summary>The behavior of a world that names none.</summary>
   public const string DEFAULT_BEHAVIOR = "normal";

   /// <summary>The backdrop color of a map that names none.</summary>
   public const string DEFAULT_BACKDROP = "#000000";

   /// <summary>The purpose of a layer that names none.</summary>
   public const string DEFAULT_PURPOSE = "terrain";

   /// <summary>The content of every tile layer.</summary>
   public const string LAYER_CONTENT = "tilemap";

   /// <summary>Layer purposes, in the order editors offer them.</summary>
   public static readonly IReadOnlyList<string> PURPOSES =
      ["terrain", "geometry", "canopy", "infrastructure", "backdrop", "environment_effect", "unused"];

   /// <summary>Tile layers of a new map, back to front. BG0 stays free for text windows.</summary>
   public static readonly IReadOnlyList<LayerSpec> DEFAULT_LAYERS =
      [new(3, 3, "terrain"), new(2, 2, "terrain"), new(1, 1, "canopy")];
}

/// <summary>A tile layer of a new map.</summary>
/// <param name="bg">The background it is drawn on.</param>
/// <param name="priority">Its draw priority (0 is the front).</param>
/// <param name="purpose">One of <see cref="MapFormat.PURPOSES"/>.</param>
public sealed record LayerSpec(int bg, int priority, string purpose);

/// <summary>A cell of a map, in metatiles.</summary>
/// <param name="x">Column.</param>
/// <param name="y">Row.</param>
public readonly record struct Cell(int x, int y);

/// <summary>A rectangle of a map, in metatiles.</summary>
/// <param name="x">Left column.</param>
/// <param name="y">Top row.</param>
/// <param name="w">Columns.</param>
/// <param name="h">Rows.</param>
public readonly record struct CellArea(int x, int y, int w, int h)
{
   /// <summary>The smallest area holding two cells.</summary>
   public static CellArea between(Cell a, Cell b)
   {
      int left = Math.Min(a.x, b.x);
      int top = Math.Min(a.y, b.y);
      return new CellArea(left, top, Math.Abs(a.x - b.x) + 1, Math.Abs(a.y - b.y) + 1);
   }

   /// <summary>The cells, rows first.</summary>
   public IEnumerable<Cell> cells()
   {
      for (int row = y; row < y + h; row++)
      {
         for (int column = x; column < x + w; column++)
         {
            yield return new Cell(column, row);
         }
      }
   }

   /// <summary>Whether a cell is inside.</summary>
   public bool contains(Cell cell) => cell.x >= x && cell.x < x + w && cell.y >= y && cell.y < y + h;
}

/// <summary>A field of an attribute cell.</summary>
public enum AttributeField
{
   /// <summary>0 passable, 1-3 blocked.</summary>
   Collision,

   /// <summary>The level, 0-15.</summary>
   Elevation,

   /// <summary>Index into the map's behavior dictionary.</summary>
   Behavior,

   /// <summary>Whether wild encounters happen here.</summary>
   Encounter,

   /// <summary>Which of the map's encounter tables the cell uses.</summary>
   Slot,

   /// <summary>Environment tag, 0-255.</summary>
   Env,
}

/// <summary>Packs and unpacks attribute cells (one 32-bit number per painted cell).</summary>
public static class AttributeCell
{
   /// <summary>Every bit a field uses.</summary>
   public const long CELL_BITS = 0x07FFFFFF;

   /// <summary>The bits of the behavior index, the lowest of the cell.</summary>
   public const long BEHAVIOR_MASK = 0xFF;

   /// <summary>A newly painted cell: the first behavior, everything else 0.</summary>
   public const long DEFAULT = 0;

   /// <summary>Highest value and bit position per field, in <see cref="AttributeField"/> order.</summary>
   private static readonly (long highest, int shift)[] layout =
      [(0x3, 16), (0xF, 18), (BEHAVIOR_MASK, 0), (0x1, 22), (0xF, 23), (0xFF, 8)];

   /// <summary>The highest value of a field.</summary>
   public static long highest(AttributeField field) => layout[(int)field].highest;

   /// <summary>The name the manifests' tools give a field.</summary>
   public static string name(AttributeField field) => field.ToString().ToLowerInvariant();

   /// <summary>A field's value.</summary>
   public static long get(long cell, AttributeField field)
   {
      (long mask, int shift) = layout[(int)field];
      return (cell >> shift) & mask;
   }

   /// <summary>The cell with one field changed.</summary>
   public static long with(long cell, AttributeField field, long value)
   {
      (long mask, int shift) = layout[(int)field];

      if (value < 0 || value > mask)
      {
         throw new DocumentError($"{name(field)} is 0-{mask}");
      }

      return (cell & ~(mask << shift)) | (value << shift);
   }
}
