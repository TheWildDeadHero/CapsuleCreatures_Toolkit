import Foundation

/// How the game's saves hold its flags and variables, and the shapes of its releases (Content > Test save: Save
/// shapes).
public struct SaveHistory
{
   private static let NAME_WIDTH = 16

   private let shapes: SaveShapes

   /// Reads the shapes of the game's scripts; nil when the game has none.
   public init?(_ project: BattleProject) throws
   {
      guard let manifest = project.scripts_manifest() else
      {
         return nil
      }

      shapes = try SaveShapes(manifest, engine: EngineFolder.find(for: manifest))
   }

   /// The game's banks, then the older shapes the build moves saves from, in words.
   public var lines: [String]
   {
      return shapes.rows.map { row in
         let name = row.bank.padding(toLength: max(SaveHistory.NAME_WIDTH, row.bank.count), withPad: " ",
                                     startingAt: 0)
         return "\(name) \(SaveShapes.shown(row.hash)) \(row.bytes) B \(row.entries) entries" +
                (row.is_recorded ? "" : "  (not recorded)")
      } + shapes.older.map {
         "recorded \($0.bank) \(SaveShapes.shown($0.hash)): \($0.kept) kept, \($0.dropped) dropped"
      }
   }

   /// Adds the game's shapes to the history, and tells how many were new.
   public func record() throws -> Int { try shapes.record() }
}
