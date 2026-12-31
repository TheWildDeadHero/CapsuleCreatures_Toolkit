/// Metatiles painted together: rows of "tileset/metatile" names, all rows the same length. A nil entry leaves its
/// cell alone.
public struct Stamp: Equatable
{
   private let rows: [[String?]]

   /// A stamp of several metatiles, or nil when the rows are empty or not all the same length.
   public init?(rows: [[String?]])
   {
      guard let first = rows.first, !first.isEmpty, rows.allSatisfy({ $0.count == first.count }) else
      {
         return nil
      }

      self.rows = rows
   }

   /// A stamp of one metatile.
   public init(_ name: String)
   {
      rows = [[name]]
   }

   /// Columns.
   public var w: Int { rows[0].count }

   /// Rows.
   public var h: Int { rows.count }

   /// Whether it is one cell large.
   public var is_single: Bool { w == 1 && h == 1 }

   /// The names in it, row by row.
   public var names: [String] { rows.joined().compactMap { $0 } }

   /// One entry.
   public subscript(column: Int, row: Int) -> String? { rows[row][column] }

   /// The entry that lands on a cell when the stamp repeats from an anchor, so repeats line up.
   public func at(anchor: Cell, _ cell: Cell) -> String?
   {
      return rows[Stamp.wrap(cell.y - anchor.y, h)][Stamp.wrap(cell.x - anchor.x, w)]
   }

   /// The cells one stamp covers with its top-left entry on a cell (empty entries left out).
   public func cells(at corner: Cell) -> [Cell]
   {
      return CellArea(corner.x, corner.y, w, h).cells.filter { at(anchor: corner, $0) != nil }
   }

   /// A position wrapped into 0 to size - 1, also when it is negative.
   public static func wrap(_ position: Int, _ size: Int) -> Int { (position % size + size) % size }
}
