using Jade.Core.Json;

namespace Jade.Core.Compilers;

/// <summary>A reference to a tile of a tileset's sheet.</summary>
/// <param name="sheet">Sheet name.</param>
/// <param name="index">Tile number, row by row.</param>
/// <param name="flips">Entry bits of its flips.</param>
public sealed record TileRef(string sheet, int index, int flips);

/// <summary>One of a tileset's metatiles.</summary>
/// <param name="tiles">Its four tile references (null: transparent), or null in a fixed tileset.</param>
/// <param name="entries">Its four map entries in a fixed tileset, or null.</param>
public sealed record Metatile(IReadOnlyList<TileRef?>? tiles, IReadOnlyList<int>? entries);

/// <summary>Tiles an animation replaces.</summary>
/// <param name="sheet">The sheet they are in (null: counted from a fixed tileset's place).</param>
/// <param name="first">The first of them.</param>
/// <param name="offset">Frames the target runs ahead of the animation.</param>
/// <param name="phase">Frames into the period at map entry (null: the compiler spreads the animations).</param>
public sealed record AnimationTarget(string? sheet, int first, int offset, int? phase);

/// <summary>A tile animation.</summary>
/// <param name="name">Its name.</param>
/// <param name="count">Tiles per frame.</param>
/// <param name="period">Screen frames per animation frame.</param>
/// <param name="flags">How it starts, and what a map shift does to it.</param>
/// <param name="frames">Its frames.</param>
/// <param name="targets">What it replaces; the first target's offset is 0.</param>
public sealed record TileAnimation(string name, int count, int period, int flags, IReadOnlyList<Tile[]> frames,
                                   IReadOnlyList<AnimationTarget> targets);

/// <summary>Where a fixed tileset's tiles and palettes load.</summary>
/// <param name="sheet">The sheet loaded there.</param>
/// <param name="tile">First VRAM tile.</param>
/// <param name="tiles">VRAM tiles owned.</param>
/// <param name="palette">First palette bank.</param>
/// <param name="palettes">Banks owned.</param>
public sealed record FixedPlace(string sheet, int tile, int tiles, int palette, int palettes);

/// <summary>A tile sheet as indices, with the palette it uses.</summary>
public sealed class Sheet
{
   private readonly IndexedImage image;
   private readonly Dictionary<int, Tile> cut = [];

   /// <summary>Wraps a drawn sheet.</summary>
   /// <param name="name">Name inside the tileset.</param>
   /// <param name="group">"tileset/sheet" of the sheet owning the palette.</param>
   /// <param name="image">The pixels.</param>
   public Sheet(string name, string group, IndexedImage image)
   {
      this.name = name;
      this.group = group;
      this.image = image;
   }

   /// <summary>Name inside the tileset.</summary>
   public string name { get; }

   /// <summary>The palette group: "tileset/sheet" of the sheet owning the palette.</summary>
   public string group { get; }

   /// <summary>Width, tiles.</summary>
   public int w => image.w / Tile.SIZE;

   /// <summary>Tiles in the sheet.</summary>
   public int tile_count => w * (image.h / Tile.SIZE);

   /// <summary>One tile.</summary>
   public Tile tile(int index, string where)
   {
      if (index < 0 || index >= tile_count)
      {
         throw new ManifestError(
            $"{where}: sheet {JsonText.repr(name)} has tiles 0-{tile_count - 1}, not {index}");
      }

      if (cut.TryGetValue(index, out Tile? found))
      {
         return found;
      }

      byte[] pixels = new byte[Tile.PIXELS];
      int start = index / w * Tile.SIZE * image.w + index % w * Tile.SIZE;

      for (int row = 0; row < Tile.SIZE; row++)
      {
         Array.Copy(image.indices, start + row * image.w, pixels, row * Tile.SIZE, Tile.SIZE);
      }

      return cut[index] = new Tile(pixels);
   }
}

/// <summary>A compiled tileset.</summary>
public sealed class Tileset(string name)
{
   /// <summary>Name in the world.</summary>
   public string name { get; } = name;

   /// <summary>Sheets by name.</summary>
   public Dictionary<string, Sheet> sheets { get; } = [];

   /// <summary>Palettes by group: 15 colors each (entry 0 is transparent and not stored).</summary>
   public Dictionary<string, Color5[]> palettes { get; } = [];

   /// <summary>Metatiles by name, in order.</summary>
   public OrderedDictionary<string, Metatile> metatiles { get; } = [];

   /// <summary>Tile animations.</summary>
   public List<TileAnimation> animations { get; } = [];

   /// <summary>Bytes of ROM that animations with several targets save against one animation each.</summary>
   public long saved_bytes
   {
      get
      {
         const int TILE_BYTES = 32;
         const int ANIMATION_BYTES = 12;
         const int TARGET_BYTES = 4;
         return animations.Sum(a => (a.targets.Count - 1L) *
                                    (a.frames.Count * a.count * TILE_BYTES + ANIMATION_BYTES - TARGET_BYTES));
      }
   }

   /// <summary>Where a fixed tileset loads, or null for a tileset packed per map.</summary>
   public FixedPlace? place { get; set; }

   /// <summary>A fixed tileset's palette banks: 15 colors each.</summary>
   public List<Color5[]> bank_colors { get; } = [];

   /// <summary>Image files the compile read.</summary>
   public List<string> files { get; } = [];
}
