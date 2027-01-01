/// Tiles cut from pictures, and their words as video memory holds them.
extension Tile
{
   /// Bits of a pixel with a palette of 16, and with one of 256.
   static let BITS_4BPP = 4
   static let BITS_8BPP = 8

   /// Words of a tile with 4 bits per pixel: one for each row.
   static let WORDS_4BPP = SIZE

   private static let WORD_BITS = 32
   private static let BYTE_BITS = 8
   private static let BYTE_MASK = 0xFF

   /// The tile's words, the first pixel in the lowest bits.
   func words(bits: Int) -> [Int]
   {
      let pixels = Tile.WORD_BITS / bits

      return stride(from: 0, to: Tile.PIXELS, by: pixels).map { first in
         (0..<pixels).reduce(0) { word, i in
            word | pixel((first + i) % Tile.SIZE, (first + i) / Tile.SIZE, flips: 0) << (i * bits)
         }
      }
   }

   /// The tile's bytes as video memory holds them.
   func bytes(bits: Int) -> [UInt8]
   {
      return words(bits: bits).flatMap { word in
         stride(from: 0, to: Tile.WORD_BITS, by: Tile.BYTE_BITS).map { UInt8(word >> $0 & Tile.BYTE_MASK) }
      }
   }
}

extension IndexedImage
{
   /// A part of the picture.
   func part(_ x: Int, _ y: Int, _ width: Int, _ height: Int) -> IndexedImage
   {
      let rows = (y..<y + height).flatMap { indices[$0 * w + x..<$0 * w + x + width] }
      return IndexedImage(w: width, h: height, indices: Array(rows))
   }

   /// The tile at a tile column and row.
   func tile(_ column: Int, _ row: Int) -> Tile
   {
      return Tile(pixels: part(column * Tile.SIZE, row * Tile.SIZE, Tile.SIZE, Tile.SIZE).indices)
   }

   /// Every tile, rows first.
   var tiles: [Tile]
   {
      return (0..<h / Tile.SIZE).flatMap { row in (0..<w / Tile.SIZE).map { tile($0, row) } }
   }

   /// Whether every pixel is an entry of a palette of 16.
   var has_16_colors: Bool { indices.allSatisfy { $0 <= Quantizer.MAX_COLORS } }
}
