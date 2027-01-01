using Jade.Core.Assets.Images;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Sprites;

/// <summary>
/// The sheet of a direction grid as rows of blocks (one frame's indices each). Edits write a new sheet beside the old
/// one, so undo finds the old file.
/// </summary>
internal static class GridSheet
{
   /// <summary>The blocks of a grid's sheet.</summary>
   public static List<List<byte[]>> read(Document manifest, JsonObject grid)
   {
      IndexedImage sheet = PalettePng.read(path_of(manifest, grid));
      (int w, int h) = SpriteEdits.size_of(grid);
      int columns = GridSprite.columns(grid);
      int rows = GridSprite.rows(grid).Count;

      if (sheet.w < w * columns || sheet.h < h * rows)
      {
         throw new DocumentError(
            $"the grid sheet is {sheet.w}x{sheet.h}, smaller than {columns} x {rows} frames of {w}x{h}");
      }

      return Enumerable.Range(0, rows)
                       .Select(r => Enumerable.Range(0, columns).Select(c => block(sheet, c * w, r * h, w, h)).ToList())
                       .ToList();
   }

   /// <summary>Writes blocks as a new sheet with the old one's palette, and names it in the grid.</summary>
   public static void write(Document manifest, JsonObject grid, List<List<byte[]>> blocks)
   {
      string old = path_of(manifest, grid);
      (int w, int h) = SpriteEdits.size_of(grid);
      int across = w * blocks[0].Count;
      byte[] indices = new byte[across * h * blocks.Count];

      for (int r = 0; r < blocks.Count; r++)
      {
         for (int c = 0; c < blocks[r].Count; c++)
         {
            for (int y = 0; y < h; y++)
            {
               blocks[r][c].AsSpan(y * w, w).CopyTo(indices.AsSpan((r * h + y) * across + c * w));
            }
         }
      }

      (byte[] colors, byte[]? alphas) = PalettePng.palette_of(old);
      JsonObject sheet = grid.child("grid")!;
      string folder = Path.GetDirectoryName(sheet.text("image")!)!.Replace('\\', '/');
      string relative = DocumentImages.unique_path(manifest, folder.Length > 0 ? folder : ".",
                                                   Path.GetFileNameWithoutExtension(old) + "_grid");
      PalettePng.write(Path.Combine(manifest.folder, relative), new IndexedImage(across, h * blocks.Count, indices),
                       colors, alphas);
      JsonObject changed = JsonValues.copy_object(sheet);
      changed["image"] = relative;
      grid["grid"] = changed;
   }

   /// <summary>A block mirrored left to right.</summary>
   public static byte[] mirror(byte[] block, int w)
   {
      byte[] mirrored = (byte[])block.Clone();

      for (int at = 0; at < mirrored.Length; at += w)
      {
         mirrored.AsSpan(at, w).Reverse();
      }

      return mirrored;
   }

   private static byte[] block(IndexedImage sheet, int left, int top, int w, int h)
   {
      byte[] cut = new byte[w * h];

      for (int y = 0; y < h; y++)
      {
         sheet.indices.AsSpan((top + y) * sheet.w + left, w).CopyTo(cut.AsSpan(y * w));
      }

      return cut;
   }

   private static string path_of(Document manifest, JsonObject grid)
   {
      return PathText.real(Path.Combine(manifest.folder, grid.child("grid")!.text("image") ?? ""));
   }
}
