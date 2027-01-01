/// The event chosen in the Events tab and on the map.
final class EventSelection
{
   private(set) var kind: MapEventKind?
   private var map: String?
   private var index = 0

   /// Its cell when it was chosen: after an undo or a removal its number may be another event's.
   private var cell: Cell?

   func choose(_ map: String, _ kind: MapEventKind, _ index: Int, _ cell: Cell?)
   {
      (self.map, self.kind, self.index, self.cell) = (map, kind, index, cell)
   }

   func clear() { kind = nil }

   /// The event, if it is still the one chosen on this map.
   func find(_ name: String?, _ data: JsonObject?) -> EventEdits.Row?
   {
      guard let kind, let data, let name, name == map else
      {
         return nil
      }

      let events = EventEdits.events(data, kind)

      guard events.indices.contains(index), EventEdits.cell(of: events[index]) == cell else
      {
         return nil
      }

      return (kind, index, events[index])
   }
}

/// Places, moves and removes events by clicking on the map, and marks the cells with events.
final class EventTool: MapExtra
{
   /// What a click does.
   enum Action: String, CaseIterable
   {
      case place = "Place a new"
      case move = "Move the chosen event here"
      case remove = "Remove the events here"
   }

   private static let OPACITY = 0.5
   private static let COLORS: [MapEventKind: Color8] = [.warps: Color8(60, 120, 255), .triggers: Color8(255, 150, 30),
                                                        .signs: Color8(40, 200, 90)]
   private static let LETTERS: [MapEventKind: String] = [.warps: "W", .triggers: "T", .signs: "S"]

   /// The letters of warps that are not fired by a step or a press.
   private static let WARP_LETTERS = [EventEdits.DOOR_TRIGGER: "D", "arrow": "A", EventEdits.LANDING: "L"]

   /// Follows the letter of a warp whose destination the game decides.
   private static let DYNAMIC_MARK = "?"

   let id = "events"
   let title = "Events"
   let tip = "Click a cell: place a warp, trigger or sign there (fill it in on the Events tab), move the event " +
             "chosen there or placed last, or remove the events on the cell. W: warp (D: door, A: arrow, L: a " +
             "landing only, ?: the game decides where to), T: trigger, S: sign"
   let takes_drags = false

   private(set) var action = Action.place
   private(set) var kind = MapEventKind.signs
   private let selection: EventSelection

   init(_ selection: EventSelection)
   {
      self.selection = selection
   }

   func settings(_ changed: @escaping () -> Void) -> Node
   {
      return .row(
         .choice("Click", Action.allCases.map(\.rawValue), action.rawValue) { [weak self] in
            self?.action = Action(rawValue: $0) ?? .place
            changed()
         },
         .choice("Event", MapEventKind.allCases.map(\.word), kind.word) { [weak self] name in
            self?.kind = MapEventKind.allCases.first { $0.word == name } ?? .signs
            changed()
         }.with(enabled: action == .place))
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

            if session.edit_map("Add \(kind.word)", { index = try EventEdits.add($0, kind, at: cell) })
            {
               selection.choose(name, kind, index, cell)
               session.on_status("\(kind.word) added at \(cell.x),\(cell.y): fill it in on the Events tab")
            }

         case .move:
            guard let chosen = selection.find(name, map) else
            {
               session.on_status("Choose an event of this map first: on the Events tab, or place one")
               return
            }

            if session.edit_map("Move \(chosen.kind.word)", {
               try EventEdits.move($0, chosen.kind, chosen.index, to: cell)
            })
            {
               selection.choose(name, chosen.kind, chosen.index, cell)
            }

         case .remove:
            let here = EventEdits.rows(map, at: cell)

            guard !here.isEmpty else
            {
               session.on_status("No events at \(cell.x),\(cell.y)")
               return
            }

            // The highest first, so the numbers of the others stay.
            session.edit_map("Remove events") { _ in
               for row in here.reversed()
               {
                  try EventEdits.remove(session.world, name, row.kind, row.index)
               }
            }
      }
   }

   func marks(_ session: MapSession) -> [Cell: MapMark]
   {
      var marks: [Cell: MapMark] = [:]

      let rows = session.map.map { EventEdits.rows($0) } ?? []

      for (kind, _, event) in rows
      {
         guard let cell = EventEdits.cell(of: event) else
         {
            continue
         }

         var letter = EventTool.LETTERS[kind] ?? ""

         if kind == .warps
         {
            letter = EventTool.WARP_LETTERS[EventEdits.trigger(event)] ?? letter
            letter += event.text("to") == EventCompiler.DYNAMIC_TO ? EventTool.DYNAMIC_MARK : ""
         }

         // Events that share a cell show all their letters in the first one's color.
         let first = marks[cell]
         marks[cell] = MapMark(first?.color ?? EventTool.COLORS[kind] ?? Color8(0, 0, 0), opacity: EventTool.OPACITY,
                               (first?.text ?? "") + letter)
      }

      return marks
   }

   func describe(_ cell: Cell, _ session: MapSession) -> String?
   {
      let here = session.map.map { EventEdits.rows($0, at: cell) } ?? []
      return here.isEmpty ? nil : here.map {
         "\($0.kind.word) \($0.index): \(EventEdits.describe($0.kind, $0.event))"
      }.joined(separator: "; ")
   }
}
