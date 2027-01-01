using Jade.Core.Compilers;

namespace Jade.Core.Tilesets;

/// <summary>Tile references as manifests write them: "sheet:12", mirrored with h, v or hv behind.</summary>
public static class TileText
{
   /// <summary>Tiles on a side of a metatile.</summary>
   public const int SIDE = 2;

   /// <summary>A reference's text.</summary>
   public static string of(string sheet, int index, bool h = false, bool v = false)
   {
      return $"{sheet}:{index}{(h ? "h" : "")}{(v ? "v" : "")}";
   }

   /// <summary>Reads a reference; null when there is none or it can't be read.</summary>
   public static TileRef? parse(string? text)
   {
      if (text?.Split(':', 2) is not [string sheet, string rest])
      {
         return null;
      }

      string number = rest.TrimEnd('h', 'v');
      string flips = rest[number.Length..];
      return int.TryParse(number, out int index)
         ? new TileRef(sheet, index, (flips.Contains('h') ? Tile.FLIP_H : 0) | (flips.Contains('v') ? Tile.FLIP_V : 0))
         : null;
   }

   /// <summary>The references of a 16x16 block of a sheet.</summary>
   /// <param name="sheet">The sheet.</param>
   /// <param name="width">Its width in tiles.</param>
   /// <param name="column">The block's column, in blocks.</param>
   /// <param name="row">The block's row.</param>
   public static string[] block_at(string sheet, int width, int column, int row)
   {
      int first = (row * width + column) * SIDE;
      return [of(sheet, first), of(sheet, first + 1), of(sheet, first + width), of(sheet, first + width + 1)];
   }

   /// <summary>Rows of references for some picked tiles, mirrored as a whole.</summary>
   /// <param name="sheet">The sheet.</param>
   /// <param name="width">Its width in tiles.</param>
   /// <param name="index">The top-left tile.</param>
   /// <param name="w">Tiles across, 1 or 2.</param>
   /// <param name="h">Tiles down, 1 or 2.</param>
   /// <param name="flip_h">Whether left and right are swapped.</param>
   /// <param name="flip_v">Whether top and bottom are swapped.</param>
   public static string?[][] block(string sheet, int width, int index, int w = 1, int h = 1, bool flip_h = false,
                                   bool flip_v = false)
   {
      if (w is < 1 or > SIDE || h is < 1 or > SIDE)
      {
         throw new Documents.DocumentError($"a block is 1-{SIDE} tiles wide and high");
      }

      return Enumerable.Range(0, h).Select(y => Enumerable.Range(0, w).Select(string? (x) => of(
         sheet, index + (flip_v ? h - 1 - y : y) * width + (flip_h ? w - 1 - x : x), flip_h, flip_v)).ToArray())
         .ToArray();
   }
}
