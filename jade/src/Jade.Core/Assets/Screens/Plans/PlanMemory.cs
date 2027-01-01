using System.Buffers.Binary;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;

namespace Jade.Core.Assets.Screens.Plans;

/// <summary>A part of the backgrounds' video memory and what a plan puts there.</summary>
/// <param name="owner">What it is, in words.</param>
/// <param name="is_map">Whether it is a map; otherwise it holds tiles.</param>
/// <param name="start">Its first byte.</param>
/// <param name="end">The byte after its last.</param>
/// <param name="bg">Its layer.</param>
/// <param name="source">What tells it from others.</param>
public sealed record MemoryRegion(string owner, bool is_map, int start, int end, int bg, string source)
{
   /// <summary>Its bytes, as "0x0000-0x07FF".</summary>
   public string span => $"0x{start:X4}-0x{end - 1:X4}";
}

/// <summary>Where a sheet of sprite tiles lies.</summary>
/// <param name="tag">Its tag.</param>
/// <param name="start">Its first tile, or -1 when it does not fit.</param>
/// <param name="count">Its tiles.</param>
/// <param name="tiles">What it loads, or null for tiles that are only reserved.</param>
public sealed record SheetPlace(int tag, int start, int count, CompiledTiles? tiles);

/// <summary>What a screen plan puts into video memory and into the palettes.</summary>
/// <param name="plan">The plan.</param>
/// <param name="assets">Its assets.</param>
/// <param name="is_later">Whether the layers the screen applies later are shown.</param>
public sealed class PlanMemory(ScreenPlan plan, PlanAssets assets, bool is_later)
{
   /// <summary>Background layers.</summary>
   public const int LAYERS = 4;

   /// <summary>Priorities.</summary>
   public const int PRIORITIES = 4;

   /// <summary>Blocks of tiles.</summary>
   public const int CHAR_BLOCKS = 4;

   /// <summary>Blocks of maps.</summary>
   public const int SCREEN_BLOCKS = 32;

   /// <summary>The highest size of a layer's map.</summary>
   public const int MAX_SCREEN_SIZE = 3;

   /// <summary>Bytes of a map entry.</summary>
   public const int ENTRY_BYTES = 2;

   /// <summary>The highest entry a map may start at.</summary>
   public const int MAX_MAP_OFFSET = 4096;

   /// <summary>Most cells a window has across or down.</summary>
   public const int MAX_CELLS = 64;

   /// <summary>Tiles of the sprites' memory.</summary>
   public const int SPRITE_TILES = 1024;

   /// <summary>Bytes of the backgrounds' memory.</summary>
   public const int BYTES = CHAR_BLOCKS * CHAR_BLOCK_BYTES;

   /// <summary>Bytes of a block of tiles.</summary>
   public const int CHAR_BLOCK_BYTES = 0x4000;

   private const int SCREEN_BLOCK_BYTES = 0x800;
   private const int NIBBLE_BITS = 4;
   private const int PALETTE_COLORS = MapEntry.BANKS * ScreenColors.BANK_SIZE;
   private const int SIZE_WIDTH = 6;
   private const int BLOCKS_WIDTH = -20;

   /// <summary>The layers shown.</summary>
   public SortedDictionary<int, PlanLayer> layers { get; } = plan.active_layers(is_later);

   /// <summary>What lies where, layer by layer.</summary>
   public List<MemoryRegion> regions()
   {
      List<MemoryRegion> found = [];

      foreach ((int bg, PlanLayer layer) in layers)
      {
         int block = layer.char_block * CHAR_BLOCK_BYTES;

         if (assets.tiles(layer.tiles) is CompiledTiles tiles)
         {
            int start = block + (layer.first_tile + layer.tiles_offset) * layer.tile_bytes;
            found.Add(new MemoryRegion($"BG{bg} tiles ({layer.tiles})", false, start,
                                       start + tiles.count * layer.tile_bytes, bg, layer.tiles));
         }

         foreach (PlanWindow window in plan.windows.Where(w => w.bg == bg))
         {
            int start = block + window.first_tile * layer.tile_bytes;
            found.Add(new MemoryRegion($"window {window.name} tiles (BG{bg})", false, start,
                                       start + window.w * window.h * layer.tile_bytes, bg, $"window:{window.name}"));
         }

         int map = layer.screen_block * SCREEN_BLOCK_BYTES;
         found.Add(new MemoryRegion($"BG{bg} map", true, map, map + layer.map_bytes, bg, $"map{bg}"));
      }

      return found;
   }

   /// <summary>Where each sheet of sprite tiles lies: the first gap it fits in, as the engine places them.</summary>
   public List<SheetPlace> sheets()
   {
      bool[] used = new bool[SPRITE_TILES];
      List<SheetPlace> places = [];

      foreach (PlanSheet sheet in plan.sheets)
      {
         CompiledTiles? tiles = assets.tiles(sheet.tiles);
         int count = tiles?.count ?? sheet.reserve;
         int start = count > 0 ? new string(used.Select(u => u ? '1' : '0').ToArray()).IndexOf(new string('0', count))
            : -1;

         if (start >= 0)
         {
            Array.Fill(used, true, start, count);
         }

         places.Add(new SheetPlace(sheet.tag, start, count, tiles));
      }

      return places;
   }

   /// <summary>The bank each palette tag of the sprites gets.</summary>
   public OrderedDictionary<int, int> sprite_banks()
   {
      OrderedDictionary<int, int> banks = [];

      foreach (PlanPalette palette in plan.palettes.Where(p => p.is_for_sprites))
      {
         if (banks.Count < MapEntry.BANKS)
         {
            banks.TryAdd(palette.tag, banks.Count);
         }
      }

      return banks;
   }

   /// <summary>The colors of the backgrounds and of the sprites.</summary>
   public (int[] backgrounds, int[] sprites) palettes()
   {
      (int[] backgrounds, int[] sprites) = (new int[PALETTE_COLORS], new int[PALETTE_COLORS]);
      OrderedDictionary<int, int> banks = sprite_banks();

      foreach (PlanPalette palette in plan.palettes)
      {
         int bank = !palette.is_for_sprites ? palette.bank : banks.TryGetValue(palette.tag, out int own) ? own : -1;

         if (bank < 0 || assets.palette(palette.palette) is not CompiledPalette source)
         {
            continue;
         }

         int first = bank * ScreenColors.BANK_SIZE;
         int skipped = palette.from_bank * ScreenColors.BANK_SIZE;
         int count = Math.Min(palette.banks * ScreenColors.BANK_SIZE, source.colors.Count - skipped);
         int[] target = palette.is_for_sprites ? sprites : backgrounds;

         for (int i = 0; i < count && first + i < target.Length; i++)
         {
            target[first + i] = source.colors[skipped + i];
         }
      }

      return (backgrounds, sprites);
   }

   /// <summary>The backgrounds' memory with tiles and maps loaded, the windows cleared.</summary>
   public byte[] backgrounds()
   {
      byte[] memory = new byte[BYTES];

      foreach (PlanLayer layer in layers.Values)
      {
         write_tiles(memory, layer);
      }

      // The maps come after all tiles, as a screen's setup loads them.
      foreach (PlanLayer layer in layers.Values)
      {
         write_map(memory, layer);
      }

      return memory;
   }

   /// <summary>The sprites' tiles as bytes.</summary>
   public byte[] sprite_tiles(IEnumerable<SheetPlace> places)
   {
      byte[] memory = new byte[SPRITE_TILES * ScreenAssetCompiler.TILE_BYTES_4BPP];

      foreach (SheetPlace place in places.Where(p => p.start >= 0 && p.tiles?.bpp == ScreenTiles.BPP_4))
      {
         write(memory, place.start * ScreenAssetCompiler.TILE_BYTES_4BPP, ScreenTiles.bytes_of(place.tiles!));
      }

      return memory;
   }

   /// <summary>What lies where, in words.</summary>
   public List<string> lines()
   {
      List<string> made = regions().OrderBy(r => (r.start, r.end)).Select(region =>
      {
         string blocks = !region.is_map ? $"char block {region.start / CHAR_BLOCK_BYTES}"
            : $"screen blocks {region.start / SCREEN_BLOCK_BYTES}-{(region.end - 1) / SCREEN_BLOCK_BYTES}";
         return $"{region.span}  {region.end - region.start,SIZE_WIDTH} B  {blocks,BLOCKS_WIDTH} {region.owner}";
      }).ToList();
      made.AddRange(sheets().Where(p => p.start >= 0).Select(
         p => $"OBJ tiles {p.start}-{p.start + p.count - 1}  sheet tag {p.tag} ({(p.tiles is null ? "reserved" : "loaded")})"));
      made.AddRange(sprite_banks().Select(b => $"OBJ bank {b.Value}  palette tag {b.Key}"));
      return made;
   }

   private void write_tiles(byte[] memory, PlanLayer layer)
   {
      int block = layer.char_block * CHAR_BLOCK_BYTES;

      if (assets.tiles(layer.tiles) is CompiledTiles tiles)
      {
         write(memory, block + (layer.first_tile + layer.tiles_offset) * layer.tile_bytes, ScreenTiles.bytes_of(tiles));
      }

      foreach (PlanWindow window in plan.windows.Where(w => w.bg == layer.bg))
      {
         byte[] filled = new byte[Math.Max(0, window.w * window.h) * layer.tile_bytes];
         Array.Fill(filled, (byte)(layer.is_8bpp ? window.fill : window.fill | window.fill << NIBBLE_BITS));
         write(memory, block + window.first_tile * layer.tile_bytes, filled);
      }
   }

   private void write_map(byte[] memory, PlanLayer layer)
   {
      int start = layer.screen_block * SCREEN_BLOCK_BYTES;
      int entry_bytes = layer.is_affine ? 1 : ENTRY_BYTES;

      void write_entry(int cell, int entry)
      {
         byte[] bytes = new byte[ENTRY_BYTES];
         BinaryPrimitives.WriteUInt16LittleEndian(bytes, (ushort)entry);
         write(memory, start + cell * entry_bytes, bytes.AsSpan(0, entry_bytes));
      }

      if (assets.tilemap(layer.tilemap) is CompiledTilemap map)
      {
         int room = Math.Max(0, layer.map_bytes / entry_bytes - layer.tilemap_offset);

         for (int i = 0; i < Math.Min(room, map.cells.Count); i++)
         {
            write_entry(layer.tilemap_offset + i, map.cells[i]);
         }
      }

      foreach (PlanWindow window in plan.windows.Where(w => w.bg == layer.bg))
      {
         for (int i = 0; i < window.w * window.h; i++)
         {
            MapEntry entry = new((window.first_tile + i) & MapEntry.MAX_TILE,
                                 Math.Clamp(window.palette, 0, MapEntry.MAX_BANK));
            write_entry(layer.cell_at(window.x + i % window.w, window.y + i / window.w), entry.number);
         }
      }
   }

   private static void write(byte[] memory, int at, ReadOnlySpan<byte> bytes)
   {
      if (at >= 0 && at < memory.Length)
      {
         bytes[..Math.Min(bytes.Length, memory.Length - at)].CopyTo(memory.AsSpan(at));
      }
   }
}
