/// Draws a simple shape as a sprite turned and scaled by the display.
enum AffinePicture
{
   /// The shapes: a ball with a ring and a mark on top, so its turns show, and a box of two halves.
   enum Shape: String, CaseIterable
   {
      case ball, box

      var side: Int { self == .ball ? 32 : 16 }
   }

   private static let BALL_RADIUS = 15
   private static let RING_RADIUS = 9
   private static let MARK_ROWS = 0...6
   private static let MARK_COLUMNS = -3...3

   private static let BODY = Color8(224, 64, 48)
   private static let DARK = Color8(112, 32, 24)
   private static let MARK = Color8(255, 255, 255)
   private static let EDGE = Color8(248, 248, 0)

   /// Binary places of the matrix.
   private static let FRACTION_BITS = 8

   /// A pixel of a shape's picture; nil is see-through.
   private static func pixel(_ shape: Shape, _ x: Int, _ y: Int) -> Color8?
   {
      let (side, half) = (shape.side, shape.side / 2)

      if shape == .box
      {
         let is_edge = [0, side - 1].contains(x) || [0, side - 1].contains(y)
         return is_edge ? EDGE : x < half ? BODY : DARK
      }

      let (dx, dy) = (x - half, y - half)
      let distance = dx * dx + dy * dy

      if distance >= BALL_RADIUS * BALL_RADIUS
      {
         return nil
      }

      if MARK_ROWS.contains(y) && MARK_COLUMNS.contains(dx)
      {
         return MARK
      }

      return distance > RING_RADIUS * RING_RADIUS ? DARK : BODY
   }

   /// The sprite as the display draws it: each pixel of its area is looked up in the picture by the matrix.
   /// - Parameter is_double: whether its area is twice as large as its picture, so it isn't cut off when it grows.
   static func draw(_ matrix: AffineMatrix, _ shape: Shape, is_double: Bool) -> PixelImage
   {
      let (side, half) = (shape.side, shape.side / 2)
      let area = is_double ? side * 2 : side
      var image = PixelImage(w: area, h: area)

      for y in 0..<area
      {
         for x in 0..<area
         {
            let (dx, dy) = (x - area / 2, y - area / 2)
            let from_x = ((matrix.pa * dx + matrix.pb * dy) >> FRACTION_BITS) + half
            let from_y = ((matrix.pc * dx + matrix.pd * dy) >> FRACTION_BITS) + half

            if 0..<side ~= from_x, 0..<side ~= from_y, let color = pixel(shape, from_x, from_y)
            {
               image.put(x, y, color)
            }
         }
      }

      return image
   }
}
