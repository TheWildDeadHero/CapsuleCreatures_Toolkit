/// The points an entry changes, as a table in its page: a point and its code per row.
final class PointHandlerTable
{
   /// The keys of the table's controls.
   enum Key
   {
      static let TABLE = "point_handlers"
      static let ADD = "add_point_handler"
      static let REMOVE = "remove_point_handler"
      static let UP = "point_handler_up"
      static let DOWN = "point_handler_down"
   }

   private static let MANIFEST_TITLE = "Manifest point handlers"
   private static let LOGIC_TITLE = "Point handlers (effect logic)"
   private static let MANIFEST_NOTE = "Each runs at a ruleset point (the text after `point NAME` of a .ceffect point " +
                                      "member); the entry's other logic is on Logic > Effects."
   private static let LOGIC_NOTE = "Each is a `point NAME` member of the entry's .ceffect logic (written into its " +
                                   "logic block; a new block when it has none) and runs at a ruleset point whose " +
                                   "sources take this kind. The entry's other logic is on Logic > Effects."

   private static let COMMENT_MARK = "#"
   private static let POINT_COLUMN = 0
   private static let POINT_WIDTH = 160.0
   private static let HEIGHT = 130.0

   private unowned let panel: BattlePanel

   /// Which list of the battle data the shown entry is in, one of `HolderEdits.HANDLER_LISTS`, and its name there.
   private var list = ""
   private var name: String?
   private var picked: Int?

   init(_ panel: BattlePanel)
   {
      self.panel = panel
   }

   /// Code as one line of the table, since line ends mean nothing in it; code with a comment stays as written.
   static func one_line(_ code: String) -> String
   {
      return code.contains(COMMENT_MARK) ? code : code.split(separator: "\n").map { String($0).trimmed }
                                                      .filter { !$0.isEmpty }.joined(separator: " ")
   }

   /// The table of an entry. It is empty while the effect code can't be read, which the Effects page explains.
   func view(_ list: String, _ name: String) -> Node
   {
      if list != self.list || name != self.name
      {
         self.list = list
         self.name = name
         picked = nil
      }

      let handlers = try? HolderEdits.handlers(panel.project, list, name)
      let choices = (try? HolderEdits.point_choices(panel.project, list)) ?? []
      let rows = handlers ?? []
      picked = picked.flatMap { rows.indices.contains($0) ? $0 : nil }

      let is_in_logic = HolderEdits.CODE_LISTS.contains(list)
      let points = choices + rows.map(\.point.words).filter { !choices.contains($0) }
      let columns = [DataTable.Column("Point", .choice(points), width: PointHandlerTable.POINT_WIDTH),
                     DataTable.Column("Code (after point NAME)", .text)]
      let cells = rows.map { handler in
         var code = DataTable.Cell(PointHandlerTable.one_line(handler.code.words))
         code.tip = handler.code.words
         return [DataTable.Cell(handler.point.words), code]
      }
      let table = DataTable(columns, cells, selected: picked, select: { [weak self] in self?.pick($0) },
                            commit: { [weak self] row, column, text in
         let is_same = cells[row][column].text == text
         let is_point = column == PointHandlerTable.POINT_COLUMN

         if !is_same
         {
            self?.set(row, point: is_point ? text : nil, code: is_point ? nil : text, choices)
         }
      })

      return .group(is_in_logic ? PointHandlerTable.LOGIC_TITLE : PointHandlerTable.MANIFEST_TITLE, .column(
         .label(is_in_logic ? PointHandlerTable.LOGIC_NOTE : PointHandlerTable.MANIFEST_NOTE, .muted),
         Node(.table(table)).with(key: Key.TABLE, enabled: handlers != nil, height: PointHandlerTable.HEIGHT),
         .row(.button("Add") { [weak self] in self?.add(choices) }
                 .with(key: Key.ADD, tip: "A handler of the first point it may handle, x1",
                       enabled: handlers != nil && !choices.isEmpty),
              .button("Remove") { [weak self] in self?.remove() }
                 .with(key: Key.REMOVE, tip: "Remove the selected handler", enabled: picked != nil),
              .button("Up") { [weak self] in self?.move(by: -1) }
                 .with(key: Key.UP, tip: "Earlier (handlers of one point run in order)", enabled: picked != nil),
              .button("Down") { [weak self] in self?.move(by: 1) }
                 .with(key: Key.DOWN, tip: "Later", enabled: picked != nil))))
   }

   private func pick(_ row: Int)
   {
      picked = row
      panel.refresh()
   }

   // -- changes -------------------------------------------------------------------------------------------------------

   private func add(_ choices: [String])
   {
      guard let name, let first = choices.first else
      {
         return
      }

      panel.change("Add point handler")
      {
         picked = try HolderEdits.add_handler(panel.project, list, name, first, choices: choices)
      }
   }

   private func remove()
   {
      if let name, let picked
      {
         panel.change("Remove point handler") { try HolderEdits.remove_handler(panel.project, list, name, picked) }
      }
   }

   private func move(by delta: Int)
   {
      guard let name, let row = picked else
      {
         return
      }

      panel.change("Move point handler")
      {
         if try HolderEdits.move_handler(panel.project, list, name, row, by: delta)
         {
            picked = row + delta
         }
      }
   }

   private func set(_ row: Int, point: String?, code: String?, _ choices: [String])
   {
      if let name
      {
         panel.change(point == nil ? "Point handler code" : "Point handler point")
         {
            try HolderEdits.set_handler(panel.project, list, name, row, point: point, code: code, choices: choices)
         }
      }
   }
}
