/// The battle screen of a format: a box for each battler's place and a cross for each side's stand.
enum FormatPicture
{
   /// Points per pixel the picture is shown with.
   static let ZOOM = 2

   private static let SCREEN = (w: 240, h: 160)

   /// A battler's box, and how far a stand's cross reaches from its middle.
   private static let BATTLER_BOX = 64
   private static let STAND_MARK = 4
   private static let HALF = 2

   /// The place of a battler's number in its box, and of the caption on the screen.
   private static let LABEL_MARGIN = 2
   private static let CAPTION_MARGIN = 4

   private static let BACKGROUND = DrawColor(0x30, 0x38, 0x4A)
   private static let BATTLER = DrawColor(0x80, 0x90, 0xB0)
   private static let STAND = DrawColor(0xF0, 0xD0, 0x60)
   private static let TEXT = DrawColor(0xE0, 0xE8, 0xF0)

   /// Draws a format's places with a line of text below them.
   static func draw(_ places: [FormatEdits.Place], stands: [FormatEdits.Place], caption: String) -> PixelImage
   {
      var drawing = PixelDrawing(w: SCREEN.w, h: SCREEN.h, BACKGROUND)

      for (index, place) in places.enumerated()
      {
         let (x, y) = (place[0] - BATTLER_BOX / HALF, place[1] - BATTLER_BOX / HALF)
         drawing.frame(CellArea(x, y, BATTLER_BOX, BATTLER_BOX), BATTLER)
         drawing.write(x + LABEL_MARGIN, y + LABEL_MARGIN, String(index), BATTLER)
      }

      let length = STAND_MARK * HALF + 1

      for stand in stands
      {
         drawing.fill(CellArea(stand[0] - STAND_MARK, stand[1], length, 1), STAND)
         drawing.fill(CellArea(stand[0], stand[1] - STAND_MARK, 1, length), STAND)
      }

      drawing.write(CAPTION_MARGIN, SCREEN.h - CAPTION_MARGIN - PixelDrawing.TEXT_HEIGHT, caption, TEXT)
      return drawing.image
   }
}
