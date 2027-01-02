/// What is drawn over a cell of the map.
public struct MapMark: Equatable
{
   public let color: Color8

   /// How much of the map the color covers, 0 to 1.
   public let opacity: Double
   public let text: String

   public init(_ color: Color8, opacity: Double, _ text: String = "")
   {
      self.color = color
      self.opacity = opacity
      self.text = text
   }
}

/// A tool of the map editor for what lies on a map besides its tiles, with marks that show it.
public protocol MapExtra: AnyObject
{
   /// Its name in the program.
   var id: String { get }

   /// The name of its button and of its marks.
   var title: String { get }
   var tip: String { get }

   /// Whether it works along a drag, or in a rectangle with Shift held; else on the cell clicked.
   var takes_drags: Bool { get }

   /// Its settings, shown while it is in use.
   /// - Parameter changed: called after a change of one.
   func settings(_ changed: @escaping () -> Void) -> Node

   /// Works on the cells of a stroke, as one undo step.
   func apply(_ cells: [Cell], _ session: MapSession)

   /// What is drawn over the cells of the map shown.
   func marks(_ session: MapSession) -> [Cell: MapMark]

   /// What it knows of a cell, for the line under the map; nil: nothing.
   func describe(_ cell: Cell, _ session: MapSession) -> String?
}
