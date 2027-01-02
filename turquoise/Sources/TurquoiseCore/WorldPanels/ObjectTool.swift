/// The object chosen in the Objects tab and on the map.
final class ObjectSelection
{
   private var map: String?
   private var index = 0

   /// Its name when it was chosen: after an undo or a removal its number may be another object's.
   private var name = ""

   func choose(_ map: String, _ row: ObjectEdits.Row)
   {
      (self.map, index, name) = (map, row.index, row.object["name"].words)
   }

   func clear() { map = nil }

   /// The object, if it is still the one chosen on this map.
   func find(_ name: String?, _ data: JsonObject?) -> ObjectEdits.Row?
   {
      guard let data, let name, name == map else
      {
         return nil
      }

      return ObjectEdits.rows(data).first { $0.index == index && $0.object["name"].words == self.name }
   }
}

/// Places, moves and removes objects by clicking on the map, and marks the cells they stand on.
final class ObjectTool: MapExtra
{
   /// What a click does.
   enum Action: String, CaseIterable
   {
      case place = "Place a new object"
      case move = "Move the chosen object here"
      case remove = "Remove the objects here"
   }

   private static let OPACITY = 0.55
   private static let SIGHT_OPACITY = 0.25
   private static let OBJECT_COLOR = Color8(170, 80, 220)
   private static let SPOTTER_COLOR = Color8(230, 40, 40)
   private static let ARROWS: [Direction: String] = [.down: "v", .up: "^", .left: "<", .right: ">"]

   let id = "objects"
   let title = "Objects"
   let tip = "Click a cell: place an object there (fill it in on the Objects tab), move the object chosen there or " +
             "placed last, or remove the objects on the cell. O: object, S: spotter, with the way it faces; a " +
             "spotter's sight is tinted"
   let takes_drags = false

   private(set) var action = Action.place
   private let selection: ObjectSelection

   init(_ selection: ObjectSelection)
   {
      self.selection = selection
   }

   func settings(_ changed: @escaping () -> Void) -> Node
   {
      return .choice("Click", Action.allCases.map(\.rawValue), action.rawValue) { [weak self] in
         self?.action = Action(rawValue: $0) ?? .place
         changed()
      }
   }

   /// What to tell after a removal: scripts name objects by number.
   static func shifted(_ names: [String]) -> String?
   {
      return names.isEmpty ? nil : "The numbers of \(names.joined(separator: ", ")) went down by one; scripts that " +
                                   "name them by number must follow"
   }

   func apply(_ cells: [Cell], _ session: MapSession)
   {
      guard let cell = cells.first, let name = session.map_name, let map = session.map else
      {
         return
      }

      switch action
      {
         case .place:
            var index = 0

            if session.edit_map("Add object", { index = try ObjectEdits.add($0, at: cell) }),
               let added = ObjectEdits.rows(map).first(where: { $0.index == index })
            {
               selection.choose(name, added)
               session.on_status("Object added at \(cell.x),\(cell.y): fill it in on the Objects tab")
            }

         case .move:
            guard let chosen = selection.find(name, map) else
            {
               session.on_status("Choose an object of this map first: on the Objects tab, or place one")
               return
            }

            session.edit_map("Move object") { try ObjectEdits.move($0, chosen.index, to: cell) }

         case .remove:
            let here = ObjectEdits.rows(map, at: cell)

            guard !here.isEmpty else
            {
               session.on_status("No objects at \(cell.x),\(cell.y)")
               return
            }

            var shifted: [String] = []

            // The highest first, so the numbers of the others stay.
            if session.edit_map("Remove objects", { map in
               for row in here.reversed()
               {
                  shifted = try ObjectEdits.remove(map, row.index)
               }
            })
            {
               ObjectTool.shifted(shifted).map(session.on_status)
            }
      }
   }

   func marks(_ session: MapSession) -> [Cell: MapMark]
   {
      let objects = session.map.map { ObjectEdits.rows($0).map(\.object) } ?? []
      var standing: [Cell: (letters: String, has_spotter: Bool)] = [:]
      var marks: [Cell: MapMark] = [:]

      for object in objects
      {
         let is_spotter = ObjectEdits.is_spotter(object)
         let letter = (is_spotter ? "S" : "O") + (ObjectTool.ARROWS[ObjectEdits.facing(object)] ?? "")

         for cell in ObjectEdits.sight_cells(object)
         {
            marks[cell] = MapMark(ObjectTool.SPOTTER_COLOR, opacity: ObjectTool.SIGHT_OPACITY, "")
         }

         if let cell = EventEdits.cell(of: object)
         {
            let here = standing[cell]
            standing[cell] = ((here?.letters ?? "") + letter, here?.has_spotter == true || is_spotter)
         }
      }

      for (cell, here) in standing
      {
         let color = here.has_spotter ? ObjectTool.SPOTTER_COLOR : ObjectTool.OBJECT_COLOR
         marks[cell] = MapMark(color, opacity: ObjectTool.OPACITY, here.letters)
      }

      return marks
   }

   func describe(_ cell: Cell, _ session: MapSession) -> String?
   {
      let here = session.map.map { ObjectEdits.rows($0, at: cell) } ?? []
      return here.isEmpty ? nil : here.map {
         "object \($0.index) \($0.object["name"].words): \(ObjectWords.describe($0.object))"
      }.joined(separator: "; ")
   }
}
