/// The block of its own a game keeps in its saves, in a test save. Changes run inside `change`.
extension TestSave
{
   /// The block's version, its size and its bytes in hex, or nil without one.
   public struct Block
   {
      public let version: Int
      public let size: Int

      /// Rows of bytes, each with the place of its first.
      public let rows: [(offset: Int, bytes: String)]
   }

   public func game_block() throws -> Block?
   {
      let rows = try GameBlock.rows(data)
      return GameBlock.settings(data).map { Block(version: $0.integer(GameBlock.VERSION) ?? 0,
                                                  size: $0.integer(GameBlock.SIZE) ?? 1, rows: rows) }
   }

   /// The block in a line, or nil without one.
   public var game_block_summary: String? { GameBlock.summary(data) }

   /// Gives the save a block.
   /// - Parameter hex: its first bytes, two digits each; the rest is zeros.
   public func set_game_block(version: Int, size: Int, hex: String) throws
   {
      try GameBlock.set(data, version: version, size: size, GameBlock.bytes(from: hex))
   }

   public func clear_game_block() { GameBlock.clear(data) }

   /// Takes the block of a save the game wrote, and tells its size.
   @discardableResult
   public func read_game_block(from file: String) throws -> Int { try GameBlock.read(data, from: file) }
}
