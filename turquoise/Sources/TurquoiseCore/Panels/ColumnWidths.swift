/// Divides a table's width over its columns. Lengths are in points, without what the table adds to each column.
public enum ColumnWidths
{
   public struct Column
   {
      /// What its title and its cells need.
      public let needed: Double

      /// What the page gives it, or nil.
      public let wanted: Double?

      public init(needed: Double, wanted: Double? = nil)
      {
         self.needed = needed
         self.wanted = wanted
      }
   }

   /// A column is not made smaller than this, unless it needs less.
   public static let LEAST = 60.0

   /// The width of each column. With enough space each has what it needs and what the page gives it; otherwise what it
   /// needs; and when that is too much the widest give way, until the table has to scroll. Free space is left over.
   public static func widths(of columns: [Column], in space: Double) -> [Double]
   {
      let wanted = columns.map { max($0.needed, $0.wanted ?? 0) }
      let needed = columns.map(\.needed)

      if wanted.reduce(0, +) <= space
      {
         return wanted
      }

      if needed.reduce(0, +) <= space
      {
         // What is left after the needs goes to the columns that want more, in proportion.
         let spare = space - needed.reduce(0, +)
         let missing = zip(wanted, needed).map { $0 - $1 }.reduce(0, +)
         return zip(wanted, needed).map { $1 + ($0 - $1) * spare / missing }
      }

      let most = max(highest(needed, in: space), LEAST)
      return needed.map { min($0, most) }
   }

   /// The width that the widest columns are cut to so that all of them fill the space.
   private static func highest(_ needed: [Double], in space: Double) -> Double
   {
      var left = space
      var most = 0.0

      for (index, width) in needed.sorted().enumerated()
      {
         most = left / Double(needed.count - index)

         if width > most
         {
            return most
         }

         left -= width
      }

      return most
   }
}
