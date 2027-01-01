/// A palette as a row of colored squares.
enum PaletteStrip
{
   static let KEY = "palette"

   /// Pixels across and down a square.
   private static let SIDE = 16

   /// - Parameter pick: called with a color's number when its square is clicked.
   static func node(_ colors: [Color8], picked: Int? = nil, pick: ((Int) -> Void)? = nil) -> Node
   {
      var image = PixelImage(w: max(1, colors.count) * SIDE, h: SIDE)

      for (index, color) in colors.enumerated()
      {
         image.fill(CellArea(index * SIDE, 0, SIDE, SIDE), color)
      }

      var picture = PixelPicture(image)
      picture.frames = picked.map { [CellArea($0 * SIDE, 0, SIDE, SIDE)] } ?? []
      picture.on_event = { event in
         if case .press(_, let x, _) = event, colors.indices.contains(x / SIDE)
         {
            pick?(x / SIDE)
         }
      }
      return Node(.picture(picture)).with(key: KEY)
   }
}
