/// A tileset's metatiles in the palette.
public struct PaletteSection
{
   /// The tileset.
   public let tileset: String

   /// Its metatiles as "tileset/metatile", in order.
   public let names: [String]
}

/// A place in the palette.
public struct PalettePosition: Equatable
{
   /// Section index.
   public let section: Int

   /// Column inside it.
   public let column: Int

   /// Row inside it.
   public let row: Int
}

/// Where the palette's pictures go at a width: a grid one pixel apart, each tileset starting a new row.
public struct PaletteLayout
{
   /// Screen pixels per picture.
   public static let PICTURE = MetatileAtlas.METATILE + MetatileAtlas.METATILE

   /// Pixels between pictures.
   private static let GAP = 1

   /// Pixels between tilesets.
   private static let SECTION_GAP = 6

   private static let STEP = PICTURE + GAP

   /// Pictures per row.
   public let columns: Int

   /// Pixels the whole palette is high.
   public let height: Int

   private let sections: [PaletteSection]
   private let tops: [Int]

   /// Lays the palette out.
   public init(_ sections: [PaletteSection], width: Double)
   {
      let columns = max(1, (Int(width) - PaletteLayout.GAP) / PaletteLayout.STEP)
      var tops: [Int] = []
      var y = PaletteLayout.GAP

      for section in sections
      {
         let rows = (section.names.count + columns - 1) / columns
         tops.append(y)
         y += rows == 0 ? 0 : rows * PaletteLayout.STEP + PaletteLayout.SECTION_GAP
      }

      self.sections = sections
      self.columns = columns
      self.tops = tops
      height = max(PaletteLayout.STEP + PaletteLayout.GAP, y)
   }

   /// Every picture with its top-left pixel.
   public var pictures: [(name: String, x: Int, y: Int)]
   {
      return zip(sections, tops).flatMap { section, top in
         section.names.enumerated().map { i, name in
            (name, PaletteLayout.GAP + i % columns * PaletteLayout.STEP, top + i / columns * PaletteLayout.STEP)
         }
      }
   }

   /// The place under a pixel, or nil between and beside pictures.
   public func position(x: Double, y: Double) -> PalettePosition?
   {
      let left = x - Double(PaletteLayout.GAP)

      guard left >= 0, let section = tops.lastIndex(where: { y >= Double($0) }) else
      {
         return nil
      }

      let column = Int(left) / PaletteLayout.STEP
      let found = PalettePosition(section: section, column: column,
                                  row: Int(y - Double(tops[section])) / PaletteLayout.STEP)
      return column < columns && name(at: found) != nil ? found : nil
   }

   /// The metatile at a place, or nil past the tileset's end.
   public func name(at position: PalettePosition) -> String?
   {
      let index = position.row * columns + position.column
      let names = sections[position.section].names
      return index < names.count ? names[index] : nil
   }

   /// The metatiles between two places of one tileset as a stamp, or nil across tilesets.
   public func stamp(from a: PalettePosition, to b: PalettePosition) -> Stamp?
   {
      guard a.section == b.section else
      {
         return nil
      }

      let area = CellArea.between(Cell(a.column, a.row), Cell(b.column, b.row))

      return Stamp(rows: (area.y..<area.y + area.h).map { row in
         (area.x..<area.x + area.w).map { column in
            name(at: PalettePosition(section: a.section, column: column, row: row))
         }
      })
   }
}
