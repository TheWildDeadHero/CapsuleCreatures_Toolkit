using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Drawing;
using Jade.Core.Worlds;

namespace Jade.Core.Assets.Doors;

/// <summary>Draws a door's frames, alone or on a map.</summary>
public static class DoorPicture
{
   private const int MARGIN = 1;
   private const int GRAY_STEP = 2;

   private static readonly Color5[][] grays =
      Enumerable.Repeat(Enumerable.Range(1, Quantizer.MAX_COLORS)
                                  .Select(i => new Color5(GRAY_STEP * i, GRAY_STEP * i, GRAY_STEP * i)).ToArray(),
                        Quantizer.MAX_COLORS + 1).ToArray();

   /// <summary>A frame without a map, in shades of gray, or an empty picture for the closed door.</summary>
   /// <param name="door">The compiled door.</param>
   /// <param name="frame">The frame, or null for the closed door.</param>
   public static PixelImage alone(CompiledDoor door, int? frame)
   {
      PixelImage image = new(door.width * MetatileAtlas.METATILE, door.height * MetatileAtlas.METATILE);
      IReadOnlyList<Tile> tiles = with_frame([], door, frame);

      foreach ((int cell, _, int[] entries) in entries_of(door, frame))
      {
         MapPicture.draw_metatile(image, cell % door.width * MetatileAtlas.METATILE,
                                  cell / door.width * MetatileAtlas.METATILE, tiles, grays, entries);
      }

      return image;
   }

   /// <summary>A frame on a map with the cells around it, or null when the map does not compile.</summary>
   /// <param name="world">The world.</param>
   /// <param name="map_name">The map.</param>
   /// <param name="anchor">The door's bottom-left cell.</param>
   /// <param name="door">The compiled door.</param>
   /// <param name="frame">The frame, or null for the closed door.</param>
   public static PixelImage? on_map(World world, string map_name, Cell anchor, CompiledDoor door, int? frame)
   {
      if (world.compiled_map(map_name).value is not CompiledMap map)
      {
         return null;
      }

      Cell top = new(anchor.x, anchor.y - (door.height - 1));
      CellPictures shown = [];

      foreach ((int cell, int layer, int[] entries) in entries_of(door, frame).Where(e => e.layer < map.layers.Count))
      {
         shown[(new Cell(top.x + cell % door.width, top.y + cell / door.width), layer)] = entries;
      }

      CellArea area = new(top.x - MARGIN, top.y - MARGIN, door.width + 2 * MARGIN, door.height + 2 * MARGIN);
      return MapPicture.render(map, area, shown, with_frame(map.tiles, door, frame));
   }

   private static bool has(CompiledDoor door, int? frame) => frame >= 0 && frame < door.frames;

   /// <summary>The entries of a frame's cells and layers; none for the closed door.</summary>
   private static IEnumerable<(int cell, int layer, int[] entries)> entries_of(CompiledDoor door, int? frame)
   {
      if (!has(door, frame))
      {
         yield break;
      }

      int slots = DoorEdits.slots.Count;
      int cells = door.width * door.height;
      int first = door.entry_frames > 1 ? frame!.Value * cells * door.layers * slots : 0;

      for (int i = 0; i < cells * door.layers; i++)
      {
         yield return (i / door.layers, i % door.layers, door.entries.Skip(first + i * slots).Take(slots).ToArray());
      }
   }

   /// <summary>The tiles loaded while a frame shows.</summary>
   private static IReadOnlyList<Tile> with_frame(IReadOnlyList<Tile> tiles, CompiledDoor door, int? frame)
   {
      if (door.is_override || !has(door, frame))
      {
         return tiles;
      }

      List<Tile> loaded = [.. tiles];
      loaded.AddRange(Enumerable.Repeat(Tile.BLANK, Math.Max(0, door.load_at + door.frame_tiles - loaded.Count)));
      int words = door.frame_tiles * TilePacking.WORDS_4BPP;
      byte[] pixels = TilePacking.unpack(door.tiles.AsSpan(frame!.Value * words, words));

      for (int i = 0; i < door.frame_tiles; i++)
      {
         loaded[door.load_at + i] = new Tile(pixels[(i * Tile.PIXELS)..((i + 1) * Tile.PIXELS)]);
      }

      return loaded;
   }
}
