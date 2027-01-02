/// Chooses palettes for images and maps images onto them, as the engine's compiler does.
public enum Quantizer
{
   /// Colors of a 4bpp palette besides the transparent entry 0.
   public static let MAX_COLORS = 15

   /// Color channels.
   private static let CHANNELS = 3

   /// A color and how many pixels have it.
   private typealias Count = (color: Color5, pixels: Int)

   /// A palette for some images: their exact colors in order of first use when few enough, otherwise a median-cut
   /// reduction weighted by pixel count.
   public static func make_palette(_ images: [PixelImage]) -> [Color5]
   {
      var counts = OrderedMap<Color5, Int>()

      for image in images
      {
         for pixel in 0..<image.count
         {
            if let color = image.color(at: pixel)
            {
               counts[color] = (counts[color] ?? 0) + 1
            }
         }
      }

      if counts.is_empty
      {
         return [.BLACK]
      }

      return counts.count <= MAX_COLORS ? counts.keys : median_cut(counts.entries.map { ($0, $1) })
   }

   /// Maps an image onto a palette: index 0 where it is transparent, else the closest entry.
   public static func index_image(_ image: PixelImage, _ palette: [Color5]) -> IndexedImage
   {
      var known: [Color5: UInt8] = [:]

      let indices = (0..<image.count).map { pixel -> UInt8 in
         guard let color = image.color(at: pixel) else
         {
            return 0
         }

         if let index = known[color]
         {
            return index
         }

         let index = nearest(color, palette)
         known[color] = index
         return index
      }

      return IndexedImage(w: image.w, h: image.h, indices: indices)
   }

   /// The palette entry (from 1) closest to a color; ties go to the lower entry.
   private static func nearest(_ color: Color5, _ palette: [Color5]) -> UInt8
   {
      let best = palette.indices.min { color.distance(to: palette[$0]) < color.distance(to: palette[$1]) }
      return UInt8((best ?? 0) + 1)
   }

   private static func median_cut(_ colors: [Count]) -> [Color5]
   {
      var boxes = [colors]

      while boxes.count < MAX_COLORS
      {
         // The box whose widest channel, weighted by pixel count, is largest is split.
         var best: (box: Int, axis: Int)?
         var best_score = 0

         for (i, box) in boxes.enumerated() where box.count > 1
         {
            let pixels = box.reduce(0) { $0 + $1.pixels }

            for axis in 0..<CHANNELS
            {
               let values = box.map { $0.color.channels[axis] }
               let score = (values.max()! - values.min()!) * pixels

               if score > best_score
               {
                  best = (i, axis)
                  best_score = score
               }
            }
         }

         guard let best else
         {
            break
         }

         let (low, high) = split(boxes[best.box], axis: best.axis)
         boxes.replaceSubrange(best.box...best.box, with: [low, high])
      }

      return boxes.map(average)
   }

   /// Cuts a box along a channel where half its pixels have been passed.
   private static func split(_ box: [Count], axis: Int) -> ([Count], [Count])
   {
      let sorted = box.sorted { ($0.color.channels[axis], $0.color) < ($1.color.channels[axis], $1.color) }
      let total = sorted.reduce(0) { $0 + $1.pixels }
      var passed = 0
      var cut = 1

      for i in 0..<sorted.count - 1
      {
         passed += sorted[i].pixels
         cut = i + 1

         if passed + passed >= total
         {
            break
         }
      }

      return (Array(sorted[..<cut]), Array(sorted[cut...]))
   }

   /// The weighted average color of a box, rounded to the nearest.
   private static func average(_ box: [Count]) -> Color5
   {
      let total = box.reduce(0) { $0 + $1.pixels }
      let means = (0..<CHANNELS).map { axis in
         (box.reduce(0) { $0 + $1.color.channels[axis] * $1.pixels } + total >> 1) / total
      }

      return Color5(means[0], means[1], means[PixelImage.BLUE])
   }
}
