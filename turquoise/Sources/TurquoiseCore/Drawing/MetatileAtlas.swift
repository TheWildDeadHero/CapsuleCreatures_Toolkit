/// The pictures of metatiles on one sheet, which a canvas uploads once and draws every cell from. Slot 0 is a magenta
/// square: what a metatile without a picture shows.
public struct MetatileAtlas
{
   /// Pixels per side of a metatile.
   public static let METATILE = Tile.SIZE + Tile.SIZE

   /// Metatiles per row of the sheet.
   private static let COLUMNS = 64

   /// The sheet: transparent where a metatile shows nothing.
   public let image: PixelImage

   private let slots: [String: Int]

   /// Draws the sheet from metatile names, each with the compiled map to draw it from and its id there.
   public init(_ pictures: [(name: String, source: CompiledMap, id: Int)])
   {
      let size = MetatileAtlas.METATILE
      let rows = (pictures.count + MetatileAtlas.COLUMNS) / MetatileAtlas.COLUMNS
      var sheet = PixelImage(w: MetatileAtlas.COLUMNS * size, h: rows * size)
      var slots: [String: Int] = [:]

      for pixel in CellArea(0, 0, size, size).cells
      {
         sheet.set(pixel.y * sheet.w + pixel.x, Color8(.max, 0, .max))
      }

      for (name, source, id) in pictures where slots[name] == nil
      {
         let slot = slots.count + 1
         let (x, y) = MetatileAtlas.corner(slot)
         slots[name] = slot
         MapPicture.draw_metatile(&sheet, x, y, source, source.metatiles[id])
      }

      image = sheet
      self.slots = slots
   }

   /// Whether a metatile has a picture.
   public func contains(_ name: String) -> Bool { slots[name] != nil }

   /// The top-left pixel of a metatile's picture (without one: the magenta square's).
   public func corner(of name: String?) -> (x: Int, y: Int)
   {
      return MetatileAtlas.corner(name.flatMap { slots[$0] } ?? 0)
   }

   private static func corner(_ slot: Int) -> (x: Int, y: Int)
   {
      return (slot % COLUMNS * METATILE, slot / COLUMNS * METATILE)
   }
}
