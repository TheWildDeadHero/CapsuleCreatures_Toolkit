// Drawing with colors of 8 bits per channel. What lies outside the image is left out.
extension PixelImage
{
   /// An image of one color.
   init(w: Int, h: Int, fill color: Color8)
   {
      let pixel = [color.r, color.g, color.b, PixelImage.OPAQUE]
      self.init(w: w, h: h, rgba: Array(repeatElement(pixel, count: max(0, w * h)).joined()))
   }

   /// Sets one pixel.
   mutating func put(_ x: Int, _ y: Int, _ color: Color8)
   {
      if (0..<w).contains(x), (0..<h).contains(y)
      {
         set(y * w + x, color)
      }
   }

   /// Fills a rectangle.
   mutating func fill(_ area: CellArea, _ color: Color8)
   {
      for y in max(0, area.y)..<max(0, area.y, min(h, area.y + area.h))
      {
         for x in max(0, area.x)..<max(0, area.x, min(w, area.x + area.w))
         {
            set(y * w + x, color)
         }
      }
   }

   /// Draws another image over a place; its transparent pixels are left out.
   mutating func draw(_ image: PixelImage, _ x: Int, _ y: Int)
   {
      for row in max(0, -y)..<max(0, -y, min(image.h, h - y))
      {
         for column in max(0, -x)..<max(0, -x, min(image.w, w - x))
         {
            let from = (row * image.w + column) * PixelImage.RGBA_BYTES
            let to = ((y + row) * w + x + column) * PixelImage.RGBA_BYTES

            if image.rgba[from + PixelImage.ALPHA] > 0
            {
               rgba.replaceSubrange(to..<to + PixelImage.RGBA_BYTES,
                                    with: image.rgba[from..<from + PixelImage.RGBA_BYTES])
            }
         }
      }
   }
}
