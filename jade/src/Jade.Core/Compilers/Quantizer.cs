namespace Jade.Core.Compilers;

/// <summary>Chooses palettes for images and maps images onto them, as the engine's compiler does.</summary>
public static class Quantizer
{
   /// <summary>Colors of a 4bpp palette besides the transparent entry 0.</summary>
   public const int MAX_COLORS = 15;

   /// <summary>Color channels.</summary>
   private const int CHANNELS = 3;

   /// <summary>
   /// A palette for some images: their exact colors in order of first use when few enough, otherwise a median-cut
   /// reduction weighted by pixel count.
   /// </summary>
   public static List<Color5> make_palette(IEnumerable<PixelImage> images)
   {
      OrderedDictionary<Color5, long> counts = [];

      foreach (PixelImage image in images)
      {
         for (int pixel = 0; pixel < image.count; pixel++)
         {
            if (image.color_at(pixel) is Color5 color)
            {
               counts[color] = counts.TryGetValue(color, out long seen) ? seen + 1 : 1;
            }
         }
      }

      if (counts.Count == 0)
      {
         return [default];
      }

      return counts.Count <= MAX_COLORS ? [.. counts.Keys] : median_cut(counts);
   }

   /// <summary>Maps an image onto a palette: index 0 where it is transparent, else the closest entry.</summary>
   public static IndexedImage index_image(PixelImage image, IReadOnlyList<Color5> palette)
   {
      byte[] indices = new byte[image.count];
      Dictionary<Color5, byte> known = [];

      for (int pixel = 0; pixel < indices.Length; pixel++)
      {
         if (image.color_at(pixel) is not Color5 color)
         {
            continue;
         }

         if (!known.TryGetValue(color, out byte index))
         {
            known[color] = index = nearest(color, palette);
         }

         indices[pixel] = index;
      }

      return new IndexedImage(image.w, image.h, indices);
   }

   /// <summary>The palette entry (from 1) closest to a color; ties go to the lower entry.</summary>
   private static byte nearest(Color5 color, IReadOnlyList<Color5> palette)
   {
      int best = 0;

      for (int i = 1; i < palette.Count; i++)
      {
         if (color.distance(palette[i]) < color.distance(palette[best]))
         {
            best = i;
         }
      }

      return (byte)(best + 1);
   }

   private static int channel(Color5 color, int axis) => axis switch { 0 => color.r, 1 => color.g, _ => color.b };

   private static List<Color5> median_cut(IEnumerable<KeyValuePair<Color5, long>> colors)
   {
      List<List<KeyValuePair<Color5, long>>> boxes = [colors.ToList()];

      while (boxes.Count < MAX_COLORS)
      {
         // The box whose widest channel, weighted by pixel count, is largest is split.
         (int box, int axis) best = (-1, 0);
         long best_score = 0;

         for (int i = 0; i < boxes.Count; i++)
         {
            for (int axis = 0; axis < CHANNELS && boxes[i].Count > 1; axis++)
            {
               int width = boxes[i].Max(c => channel(c.Key, axis)) - boxes[i].Min(c => channel(c.Key, axis));
               long score = width * boxes[i].Sum(c => c.Value);

               if (score > best_score)
               {
                  (best, best_score) = ((i, axis), score);
               }
            }
         }

         if (best.box < 0)
         {
            break;
         }

         split(boxes, best.box, best.axis);
      }

      return boxes.Select(average).ToList();
   }

   /// <summary>Cuts a box along a channel where half its pixels have been passed.</summary>
   private static void split(List<List<KeyValuePair<Color5, long>>> boxes, int box, int axis)
   {
      List<KeyValuePair<Color5, long>> sorted =
         boxes[box].OrderBy(c => channel(c.Key, axis)).ThenBy(c => c.Key).ToList();
      long total = sorted.Sum(c => c.Value);
      long passed = 0;
      int cut = 1;

      for (int i = 0; i < sorted.Count - 1; i++)
      {
         passed += sorted[i].Value;
         cut = i + 1;

         if (passed + passed >= total)
         {
            break;
         }
      }

      boxes[box] = sorted[..cut];
      boxes.Insert(box + 1, sorted[cut..]);
   }

   /// <summary>The weighted average color of a box, rounded to the nearest.</summary>
   private static Color5 average(List<KeyValuePair<Color5, long>> box)
   {
      long total = box.Sum(c => c.Value);
      int mean(int axis) => (int)((box.Sum(c => channel(c.Key, axis) * c.Value) + (total >> 1)) / total);
      return new Color5(mean(0), mean(1), mean(2));
   }
}
