/// A color of a `PixelDrawing`.
public struct DrawColor: Equatable
{
   public let color: Color8

   /// How much it covers; 255 hides what is behind it.
   public let alpha: UInt8

   public init(_ r: UInt8, _ g: UInt8, _ b: UInt8, alpha: UInt8 = PixelImage.OPAQUE)
   {
      color = Color8(r, g, b)
      self.alpha = alpha
   }

   /// The color, covering less.
   public func covering(_ alpha: UInt8) -> DrawColor { DrawColor(color.r, color.g, color.b, alpha: alpha) }

   /// A darker color: each part divided by a factor of at least 1.
   public func darker(_ factor: Double) -> DrawColor
   {
      func part(_ value: UInt8) -> UInt8 { UInt8(Double(value) / factor) }

      return DrawColor(part(color.r), part(color.g), part(color.b), alpha: alpha)
   }
}

/// Paints lines, boxes and small texts into a picture. What lies outside of the picture is left out.
public struct PixelDrawing
{
   /// Height of a text, pixels.
   public static let TEXT_HEIGHT = DrawingFont.HEIGHT

   private static let DASH = 4
   private static let GAP = 3
   private static let HALF = 2

   /// The picture.
   public private(set) var image: PixelImage

   /// Starts a picture of one color.
   public init(w: Int, h: Int, _ background: DrawColor)
   {
      image = PixelImage(w: w, h: h)
      fill(0, 0, Double(w), Double(h), background)
   }

   /// The width of a text, pixels.
   public static func width(of text: String) -> Int { max(text.count * DrawingFont.STEP - 1, 0) }

   /// Fills a box. Its sides are rounded to whole pixels.
   public mutating func fill(_ x: Double, _ y: Double, _ w: Double, _ h: Double, _ color: DrawColor)
   {
      let columns = PixelDrawing.span(x, w, image.w)
      let rows = PixelDrawing.span(y, h, image.h)

      for row in rows
      {
         for column in columns
         {
            put(row * image.w + column, color)
         }
      }
   }

   /// Fills a box of whole pixels.
   public mutating func fill(_ area: CellArea, _ color: DrawColor)
   {
      fill(Double(area.x), Double(area.y), Double(area.w), Double(area.h), color)
   }

   /// Draws the outline of a box.
   public mutating func frame(_ area: CellArea, _ color: DrawColor)
   {
      fill(CellArea(area.x, area.y, area.w, 1), color)
      fill(CellArea(area.x, area.y + area.h - 1, area.w, 1), color)
      fill(CellArea(area.x, area.y, 1, area.h), color)
      fill(CellArea(area.x + area.w - 1, area.y, 1, area.h), color)
   }

   /// Draws a line from the top of the picture to its bottom.
   /// - Parameters:
   ///   - x: Its left side.
   ///   - color: Its color.
   ///   - width: Its width.
   ///   - is_dashed: Whether it is broken.
   public mutating func upright(_ x: Int, _ color: DrawColor, width: Int = 1, is_dashed: Bool = false)
   {
      let length = is_dashed ? PixelDrawing.DASH : image.h

      for y in stride(from: 0, to: image.h, by: length + PixelDrawing.GAP)
      {
         fill(CellArea(x, y, width, length), color)
      }
   }

   /// Draws a line between two points.
   public mutating func line(from a: (x: Double, y: Double), to b: (x: Double, y: Double), _ color: DrawColor,
                             width: Int = 1)
   {
      let steps = Int(max(abs(b.x - a.x), abs(b.y - a.y)).rounded(.up))

      for step in 0...steps
      {
         let part = steps == 0 ? 0 : Double(step) / Double(steps)
         let (x, y) = (a.x + (b.x - a.x) * part, a.y + (b.y - a.y) * part)
         fill(x.rounded(), y.rounded(), Double(width), Double(width), color)
      }
   }

   /// Writes a text with its left upper corner at a place.
   public mutating func write(_ x: Int, _ y: Int, _ text: String, _ color: DrawColor)
   {
      for (index, character) in text.enumerated()
      {
         for ink in DrawingFont.ink(character)
         {
            let (column, row) = (x + index * DrawingFont.STEP + ink.x, y + ink.y)

            if (0..<image.w).contains(column) && (0..<image.h).contains(row)
            {
               put(row * image.w + column, color)
            }
         }
      }
   }

   /// Writes a text in the middle of the picture.
   public mutating func write_in_middle(_ text: String, _ color: DrawColor)
   {
      write((image.w - PixelDrawing.width(of: text)) / PixelDrawing.HALF,
            (image.h - PixelDrawing.TEXT_HEIGHT) / PixelDrawing.HALF, text, color)
   }

   private static func span(_ start: Double, _ length: Double, _ size: Int) -> Range<Int>
   {
      let first = min(max(Int(start.rounded()), 0), size)
      let end = min(max(Int((start + length).rounded()), first), size)
      return first..<end
   }

   private mutating func put(_ pixel: Int, _ color: DrawColor)
   {
      let at = pixel * PixelImage.RGBA_BYTES
      let (front, alpha) = (color.color, color.alpha)
      image.rgba[at] = PixelDrawing.mix(image.rgba[at], front.r, alpha)
      image.rgba[at + PixelImage.GREEN] = PixelDrawing.mix(image.rgba[at + PixelImage.GREEN], front.g, alpha)
      image.rgba[at + PixelImage.BLUE] = PixelDrawing.mix(image.rgba[at + PixelImage.BLUE], front.b, alpha)
      image.rgba[at + PixelImage.ALPHA] = PixelImage.OPAQUE
   }

   private static func mix(_ behind: UInt8, _ front: UInt8, _ alpha: UInt8) -> UInt8
   {
      if alpha == PixelImage.OPAQUE
      {
         return front
      }

      let opaque = Int(PixelImage.OPAQUE)
      return UInt8((Int(front) * Int(alpha) + Int(behind) * (opaque - Int(alpha))) / opaque)
   }
}
