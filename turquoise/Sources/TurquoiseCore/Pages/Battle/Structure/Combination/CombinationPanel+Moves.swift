// The moves the result takes over.
extension CombinationPanel
{
   /// The words of the moves' controls, and the key of the table of the sources.
   enum MoveLabel
   {
      static let CHOOSER = "Chooser"
      static let LIMIT = "Limit"
      static let FILL = "The result's own moves fill the slots left"
      static let PUSH = "Learn the chosen moves after the result's own (push the first out when full)"
      static let SOURCES = "sources"
   }

   /// The columns of the sources.
   enum SourceColumn: Int
   {
      case kind, used, limit, all, from
   }

   /// Most a limit says; 0 is as many as the record has move slots.
   private static let MAX_MOVE_LIMIT = 16
   private static let MOVES = "Set combination method"

   /// The choice for what reads every input.
   static let ANY_INPUT = "every input"

   func moves(_ method: JsonObject) -> Node
   {
      let given = method.child("moves") ?? JsonObject()
      let limit = given.integer("limit") ?? 0

      return .column(
         .choice(MoveLabel.CHOOSER, CombineMoveEdits.CHOOSERS, given.text("chooser") ?? CombineMoveEdits.CHOOSERS[0])
         { [weak self] chooser in
            self?.edit(CombinationPanel.MOVES) { try CombineMoveEdits.set_chooser($0, $1, chooser) }
         },
         .row(.number(MoveLabel.LIMIT, limit, 0...max(CombinationPanel.MAX_MOVE_LIMIT, limit))
              { [weak self] most in
                 self?.edit(CombinationPanel.MOVES) { try CombineMoveEdits.set_limit($0, $1, most) }
              },
              .label(limit == 0 ? "move slots" : "", .muted)),
         .check(MoveLabel.FILL, given["fill"].flag ?? true)
         { [weak self] is_on in
            self?.edit(CombinationPanel.MOVES) { try CombineMoveEdits.set_fill($0, $1, is_on) }
         },
         .check(MoveLabel.PUSH, given["push"].flag ?? false)
         { [weak self] is_on in
            self?.edit(CombinationPanel.MOVES) { try CombineMoveEdits.set_push($0, $1, is_on) }
         },
         .label("Sources, in order (candidates gathered for the chooser)"),
         sources(method))
   }

   private func sources(_ method: JsonObject) -> Node
   {
      let given = CombineMoveEdits.sources(of: method)
      let inputs = [CombinationPanel.ANY_INPUT] + CombineEdits.record_roles(of: method)

      let rows = CombineMoveEdits.SOURCES.map { kind -> [DataTable.Cell] in
         let source = given.last { $0.text("kind") == kind }
         let from = source?.text("from") ?? CombinationPanel.ANY_INPUT

         return [
            DataTable.Cell(kind), DataTable.Cell(ticked: source.map { $0["on"].flag ?? true } ?? false),
            DataTable.Cell(String(source?.integer("limit") ?? 0)),
            DataTable.Cell(ticked: source?["all"].is_truthy ?? false, enabled: source != nil),
            DataTable.Cell(from, input: source == nil ? .fixed : .choice(inputs))]
      }
      let columns = [DataTable.Column("Source", width: 130), DataTable.Column("Used", .check, width: 50),
                     DataTable.Column("Limit (0: none)", .text, width: 100), DataTable.Column("All", .check, width: 50),
                     DataTable.Column("From")]
      let table = DataTable(columns, rows, commit: { [weak self] row, column, text in
         var cells = rows[row].map(\.text)
         cells[column] = text
         let is_given = rows[row][SourceColumn.all.rawValue].is_enabled
         self?.set_source(CombineMoveEdits.SOURCES[row], cells, is_given: is_given)
      })
      return Node(.table(table)).with(key: MoveLabel.SOURCES, fills: true, height: CombinationPanel.GRID_HEIGHT)
   }

   /// Takes a source's row as it is now.
   private func set_source(_ kind: String, _ cells: [String], is_given: Bool)
   {
      let text = { (column: SourceColumn) in cells[column.rawValue] }

      guard text(.used) == DataTable.TICKED else
      {
         if is_given
         {
            edit("Combination source") { try CombineMoveEdits.remove_source($0, $1, kind) }
         }
         else
         {
            refresh()
         }

         return
      }

      let limit = max(0, Int(text(.limit).trimmed) ?? 0)
      let role = text(.from) == CombinationPanel.ANY_INPUT ? nil : text(.from)
      edit("Combination source")
      {
         try CombineMoveEdits.set_source($0, $1, kind, is_on: true, limit: limit,
                                         takes_all: text(.all) == DataTable.TICKED, role: role)
      }
   }
}
