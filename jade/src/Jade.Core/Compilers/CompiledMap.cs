using Jade.Core.Worlds;

namespace Jade.Core.Compilers;

/// <summary>A chunk of a compiled map.</summary>
/// <param name="at">Its position, in chunks.</param>
/// <param name="cells">Its attribute cells with the world's behavior numbers, rows first.</param>
/// <param name="layers">Per tile layer, its metatile ids, rows first.</param>
public sealed record CompiledChunk(Cell at, uint[] cells, IReadOnlyList<ushort[]> layers);

/// <summary>A tile animation as a map loads it.</summary>
/// <param name="name">"tileset/name".</param>
/// <param name="source">The tileset's animation.</param>
/// <param name="first">The first VRAM tile of each of its targets.</param>
public sealed record MapAnimation(string name, TileAnimation source, IReadOnlyList<int> first);

/// <summary>A cell change of an override set.</summary>
/// <param name="cell">The cell.</param>
/// <param name="layer">The tile layer.</param>
/// <param name="entries">Four map entries, or null when it shows a metatile.</param>
/// <param name="metatile">The metatile id shown (<see cref="CompiledMap.NO_METATILE"/>: nothing).</param>
public sealed record OverrideCell(Cell cell, int layer, IReadOnlyList<int>? entries, int metatile);

/// <summary>Cells a script can switch to another look.</summary>
/// <param name="name">Its name.</param>
/// <param name="persist">Where its state is kept: "map", "flag" or "var".</param>
/// <param name="persist_name">The flag's or variable's name, or null.</param>
/// <param name="value">The variable's value.</param>
/// <param name="cells">What it changes.</param>
public sealed record OverrideSet(string name, string persist, string? persist_name, int value,
                                 IReadOnlyList<OverrideCell> cells);

/// <summary>A map compiled against its tilesets: what the engine loads, before it is written as C++.</summary>
public sealed class CompiledMap
{
   /// <summary>Metatile id of a cell that shows nothing on a layer.</summary>
   public const ushort NO_METATILE = 0xFFFF;

   /// <summary>Attribute cell of an unpainted cell.</summary>
   public const uint UNPAINTED = 0xFFFFFFFF;

   /// <summary>Map entry bits of the tile number.</summary>
   public const int ENTRY_TILE_MASK = 0x3FF;

   /// <summary>Position of the palette bank in a map entry.</summary>
   public const int ENTRY_BANK_SHIFT = 12;

   private Dictionary<Cell, CompiledChunk>? index;

   /// <summary>The map's name.</summary>
   public required string name { get; init; }

   /// <summary>The map's asset key.</summary>
   public required uint key { get; init; }

   /// <summary>The tile layers as (background, priority).</summary>
   public required IReadOnlyList<(int bg, int priority)> layers { get; init; }

   /// <summary>The resolved metatile dictionary.</summary>
   public required IReadOnlyList<string> dictionary { get; init; }

   /// <summary>Four map entries per metatile: tile, flips and palette bank.</summary>
   public required IReadOnlyList<int[]> metatiles { get; init; }

   /// <summary>The tiles loaded into VRAM.</summary>
   public required IReadOnlyList<Tile> tiles { get; init; }

   /// <summary>The palette banks loaded: 15 colors each.</summary>
   public required IReadOnlyList<Color5[]> palettes { get; init; }

   /// <summary>The tile animations running.</summary>
   public required IReadOnlyList<MapAnimation> animations { get; init; }

   /// <summary>The chunks, by row, then column.</summary>
   public required IReadOnlyList<CompiledChunk> chunks { get; init; }

   /// <summary>The rectangle of chunk positions the map spans.</summary>
   public required CellArea grid { get; init; }

   /// <summary>The border's size and phase.</summary>
   public required CellArea border_area { get; init; }

   /// <summary>Per tile layer, the border's metatile ids, rows first.</summary>
   public required IReadOnlyList<ushort[]> border { get; init; }

   /// <summary>The color behind every layer.</summary>
   public required Color5 backdrop { get; init; }

   /// <summary>Whether running is off, and whether an escape rope leads here, as bits.</summary>
   public required int flags { get; init; }

   /// <summary>The darkness level (0: lit).</summary>
   public required int darkness { get; init; }

   /// <summary>A bit per map tag of the world.</summary>
   public required int tags { get; init; }

   /// <summary>Cells around the walker objects spawn in: left, right, up, down.</summary>
   public required IReadOnlyList<int> object_view { get; init; }

   /// <summary>The override sets.</summary>
   public required IReadOnlyList<OverrideSet> override_sets { get; init; }

   /// <summary>The cells of the map's chunks.</summary>
   public CellArea area => new(grid.x * MapFormat.CHUNK, grid.y * MapFormat.CHUNK, grid.w * MapFormat.CHUNK,
                               grid.h * MapFormat.CHUNK);

   /// <summary>A cell's attributes, or <see cref="UNPAINTED"/>.</summary>
   public uint cell_at(Cell cell)
   {
      index ??= chunks.ToDictionary(chunk => chunk.at);
      return index.TryGetValue(MapCells.chunk_of(cell), out CompiledChunk? chunk)
         ? chunk.cells[(cell.y & MapFormat.CHUNK_MASK) * MapFormat.CHUNK + (cell.x & MapFormat.CHUNK_MASK)]
         : UNPAINTED;
   }

   /// <summary>The metatile id a layer shows at a cell, the border included.</summary>
   public int metatile_at(int layer, Cell cell)
   {
      index ??= chunks.ToDictionary(chunk => chunk.at);
      int position = (cell.y & MapFormat.CHUNK_MASK) * MapFormat.CHUNK + (cell.x & MapFormat.CHUNK_MASK);

      if (index.TryGetValue(MapCells.chunk_of(cell), out CompiledChunk? chunk) &&
          chunk.cells[position] != UNPAINTED)
      {
         return chunk.layers[layer][position];
      }

      // Elsewhere the border pattern repeats, shifted by its phase.
      int column = Stamp.wrap(cell.x + border_area.x, border_area.w);
      int row = Stamp.wrap(cell.y + border_area.y, border_area.h);
      return border[layer][row * border_area.w + column];
   }
}
