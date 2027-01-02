/// A map as a small picture: one pixel per cell.
enum MiniMap
{
   /// The average color of a metatile's opaque pixels, and how much of it is opaque (0-255).
   private struct Average
   {
      var r = 0
      var g = 0
      var b = 0
      var share = 0
   }

   private static let FULL = Int(PixelImage.OPAQUE)

   /// Draws a map's chunks: each cell the average colors of its layers over the backdrop, back to front.
   static func draw(_ map: CompiledMap) -> PixelImage
   {
      let area = CellArea(map.grid.x * MapFormat.CHUNK, map.grid.y * MapFormat.CHUNK, map.grid.w * MapFormat.CHUNK,
                          map.grid.h * MapFormat.CHUNK)
      let order = MapLayers.draw_order(map.layers)
      let backdrop = map.backdrop.expanded
      var image = PixelImage(w: area.w, h: area.h)
      var averages: [Int: Average] = [:]

      for (pixel, cell) in area.cells.enumerated()
      {
         var (r, g, b) = (Int(backdrop.r), Int(backdrop.g), Int(backdrop.b))

         for layer in order
         {
            let id = map.metatile(layer: layer, at: cell)

            guard id < map.metatiles.count else
            {
               continue
            }

            let over = averages[id] ?? average(map, id)
            averages[id] = over

            // Each layer covers what is behind it by its opaque share.
            r = (r * (FULL - over.share) + over.r * over.share) / FULL
            g = (g * (FULL - over.share) + over.g * over.share) / FULL
            b = (b * (FULL - over.share) + over.b * over.share) / FULL
         }

         image.set(pixel, Color8(UInt8(r), UInt8(g), UInt8(b)))
      }

      return image
   }

   private static func average(_ map: CompiledMap, _ id: Int) -> Average
   {
      var picture = PixelImage(w: MetatileAtlas.METATILE, h: MetatileAtlas.METATILE)
      MapPicture.draw_metatile(&picture, 0, 0, map, map.metatiles[id])
      var sum = Average()
      var opaque = 0

      for at in stride(from: 0, to: picture.rgba.count, by: PixelImage.RGBA_BYTES)
         where picture.rgba[at + PixelImage.ALPHA] > 0
      {
         sum.r += Int(picture.rgba[at])
         sum.g += Int(picture.rgba[at + PixelImage.GREEN])
         sum.b += Int(picture.rgba[at + PixelImage.BLUE])
         opaque += 1
      }

      guard opaque > 0 else
      {
         return sum
      }

      return Average(r: sum.r / opaque, g: sum.g / opaque, b: sum.b / opaque,
                     share: opaque * FULL / picture.count)
   }
}
