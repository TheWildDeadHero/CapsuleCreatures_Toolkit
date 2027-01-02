/// A step of a door: a frame (or `CLOSED`) and the display frames it shows.
struct DoorStep: Equatable
{
   /// The frame number of the closed door.
   static let CLOSED = 0xFF

   let frame: Int
   let ticks: Int
}

/// A door animation as the engine's compiler makes it.
struct CompiledDoor
{
   /// What a door's frames show.
   struct Look
   {
      /// The tiles of its frames; none for an override door.
      var tiles: [Tile] = []

      /// Its frames, and the tiles of each.
      let frames: Int
      var frame_tiles = 0

      /// The map tile its frames load at.
      var load_at = 0

      /// Map entries of its cells: once for tiles, for each frame of an override door.
      let entries: [Int]
   }

   /// The sound of opening or closing: its key and name, nil for none.
   struct Sound
   {
      let key: Int
      let name: String?
   }

   /// Metatiles across and down.
   let w: Int
   let h: Int

   /// Tile layers it draws.
   let layers: Int

   /// Whether its frames are map entries of their own instead of tiles.
   let is_override: Bool
   let look: Look
   let open: [DoorStep]
   let close: [DoorStep]
   let sounds: [Sound]

   /// The direction someone leaves it in, by number.
   let exit: Int

   /// Metatiles it covers.
   var cells: Int { w * h }
}
