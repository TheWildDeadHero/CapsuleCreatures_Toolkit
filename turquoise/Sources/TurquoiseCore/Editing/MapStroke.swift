/// The cells of one mouse drag. Rectangles grow from where the drag began; every other tool collects the cells the
/// pointer crossed, with none skipped on a fast drag.
public struct MapStroke
{
   private let start: Cell
   private let is_rectangle: Bool
   private var last: Cell
   private var path: [Cell]
   private var seen: Set<Cell>

   /// Begins a drag.
   public init(from start: Cell, is_rectangle: Bool)
   {
      self.start = start
      self.is_rectangle = is_rectangle
      last = start
      path = [start]
      seen = [start]
   }

   /// The rectangle between the drag's ends.
   public var area: CellArea { CellArea.between(start, last) }

   /// The cells, in the order a tool applies them.
   public var cells: [Cell] { is_rectangle ? area.cells : path }

   /// Continues the drag to a cell.
   public mutating func extend(to cell: Cell)
   {
      for crossed in MapStroke.line(from: last, to: cell) where seen.insert(crossed).inserted
      {
         path.append(crossed)
      }

      last = cell
   }

   /// The cells on a line between two cells, both ends included (Bresenham).
   static func line(from: Cell, to: Cell) -> [Cell]
   {
      let dx = abs(to.x - from.x)
      let dy = -abs(to.y - from.y)
      let (step_x, step_y) = ((to.x - from.x).signum(), (to.y - from.y).signum())
      var error = dx + dy
      var at = from
      var crossed = [at]

      while at != to
      {
         // Twice the error decides, so halves need no fractions.
         let doubled = error + error

         if doubled >= dy
         {
            error += dy
            at.x += step_x
         }

         if doubled <= dx
         {
            error += dx
            at.y += step_y
         }

         crossed.append(at)
      }

      return crossed
   }
}
