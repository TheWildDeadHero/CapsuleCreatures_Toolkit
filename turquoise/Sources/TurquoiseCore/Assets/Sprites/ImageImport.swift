/// Makes imported pictures fit a sprite: transparency first, then the size.
struct ImageImport
{
   /// How a picture of another size is made to fit.
   enum Fit: String, CaseIterable
   {
      case center, nearest, smooth

      /// What the import form calls it.
      var title: String
      {
         switch self
         {
            case .center: return "Keep pixels 1:1 (centre, crop or pad)"
            case .nearest: return "Scale to fit, sharp (pixel art)"
            case .smooth: return "Scale to fit, smooth (reduce artwork)"
         }
      }
   }

   /// How it is decided which pixels are transparent.
   enum Transparency: String, CaseIterable
   {
      case alpha, corner, color

      /// What the import form calls it.
      var title: String
      {
         switch self
         {
            case .alpha: return "Use the file's transparency"
            case .corner: return "Top-left pixel's color is transparent"
            case .color: return "This color is transparent:"
         }
      }
   }

   /// The color offered as the transparent one: magenta, as many old pictures use it.
   static let DEFAULT_KEY = Color8(255, 0, 255)

   var fit = Fit.center
   var transparency = Transparency.alpha
   var key = DEFAULT_KEY

   /// The whole import step.
   func prepare(_ image: PixelImage, _ w: Int, _ h: Int) -> PixelImage
   {
      switch transparency
      {
         case .alpha:
            return ImageImport.fitted(image, w, h, fit)

         case .corner:
            return ImageImport.fitted(image.corner_color.map(image.keyed_out) ?? image, w, h, fit)

         case .color:
            return ImageImport.fitted(image.keyed_out(key), w, h, fit)
      }
   }

   /// An image made exactly a size.
   static func fitted(_ image: PixelImage, _ w: Int, _ h: Int, _ fit: Fit) -> PixelImage
   {
      if (image.w, image.h) == (w, h)
      {
         return image
      }

      if fit == .center
      {
         return image.centered(w, h)
      }

      let (new_w, new_h) = fit_size(image.w, image.h, w, h)
      return (fit == .nearest ? image.scaled(new_w, new_h) : image.averaged(new_w, new_h)).centered(w, h)
   }

   /// The largest size of the same proportions inside another one.
   private static func fit_size(_ from_w: Int, _ from_h: Int, _ w: Int, _ h: Int) -> (w: Int, h: Int)
   {
      if from_w * h > from_h * w
      {
         return (w, max(1, (from_h * w + from_w / 2) / from_w))
      }

      return (max(1, (from_w * h + from_h / 2) / from_h), h)
   }
}

// Changes of size and side.
extension PixelImage
{
   /// The color of the top left pixel, a common choice for the transparent one; nil for an empty image.
   var corner_color: Color8?
   {
      return count > 0 ? Color8(rgba[0], rgba[PixelImage.GREEN], rgba[PixelImage.BLUE]) : nil
   }

   /// The image whose pixels come from places of this one; nil gives a transparent pixel.
   private func rearranged(_ w: Int, _ h: Int, _ from: (Int, Int) -> (x: Int, y: Int)?) -> PixelImage
   {
      var made = PixelImage(w: w, h: h)

      for y in 0..<h
      {
         for x in 0..<w
         {
            if let (from_x, from_y) = from(x, y)
            {
               let (at, to) = ((from_y * self.w + from_x) * PixelImage.RGBA_BYTES, (y * w + x) * PixelImage.RGBA_BYTES)
               made.rgba[to..<to + PixelImage.RGBA_BYTES] = rgba[at..<at + PixelImage.RGBA_BYTES]
            }
         }
      }

      return made
   }

   /// The image mirrored, left to right or top to bottom or both.
   func mirrored(across: Bool = true, down: Bool = false) -> PixelImage
   {
      return rearranged(w, h) { (across ? w - 1 - $0 : $0, down ? h - 1 - $1 : $1) }
   }

   /// The image in the middle of a canvas, cut off or with transparent edges.
   func centered(_ w: Int, _ h: Int) -> PixelImage
   {
      // Rounded down, also when the image is larger than the canvas.
      let (left, top) = ((w - self.w) >> 1, (h - self.h) >> 1)

      return rearranged(w, h) { x, y in
         let (from_x, from_y) = (x - left, y - top)
         return (0..<self.w).contains(from_x) && (0..<self.h).contains(from_y) ? (from_x, from_y) : nil
      }
   }

   /// The image in another size, with pixels repeated or left out.
   func scaled(_ w: Int, _ h: Int) -> PixelImage
   {
      return rearranged(w, h) { ($0 * self.w / w, $1 * self.h / h) }
   }

   /// The image made smaller, each pixel the average of those it stands for. Colors count by their alpha, so edges
   /// don't darken. An image made larger has its pixels repeated.
   func averaged(_ w: Int, _ h: Int) -> PixelImage
   {
      if w >= self.w, h >= self.h
      {
         return scaled(w, h)
      }

      var made = PixelImage(w: w, h: h)

      for y in 0..<h
      {
         let rows = y * self.h / h..<max(y * self.h / h + 1, (y + 1) * self.h / h)

         for x in 0..<w
         {
            let columns = x * self.w / w..<max(x * self.w / w + 1, (x + 1) * self.w / w)
            let to = (y * w + x) * PixelImage.RGBA_BYTES
            made.rgba.replaceSubrange(to..<to + PixelImage.RGBA_BYTES, with: average(columns, rows))
         }
      }

      return made
   }

   private func average(_ columns: Range<Int>, _ rows: Range<Int>) -> [UInt8]
   {
      var sums = [0, 0, 0]
      var alpha = 0

      for y in rows
      {
         for x in columns
         {
            let at = (y * w + x) * PixelImage.RGBA_BYTES
            let weight = Int(rgba[at + PixelImage.ALPHA])
            alpha += weight

            for channel in sums.indices
            {
               sums[channel] += Int(rgba[at + channel]) * weight
            }
         }
      }

      guard alpha > 0 else
      {
         return Array(repeating: 0, count: PixelImage.RGBA_BYTES)
      }

      let count = columns.count * rows.count
      return sums.map { UInt8(($0 + alpha / 2) / alpha) } + [UInt8((alpha + count / 2) / count)]
   }
}

// A palette picture in colors.
extension IndexedImage
{
   /// The image in colors, entry 0 transparent.
   /// - Parameter colors: The colors of entries 1 on; an entry past them is transparent.
   func painted(_ colors: [Color8]) -> PixelImage
   {
      var image = PixelImage(w: w, h: h)

      for (pixel, index) in indices.enumerated() where index > 0 && Int(index) <= colors.count
      {
         image.set(pixel, colors[Int(index) - 1])
      }

      return image
   }
}
