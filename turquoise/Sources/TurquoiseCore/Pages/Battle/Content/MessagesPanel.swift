/// Content > Messages: what the battle says. The engine's required messages are always there, its optional ones are
/// said only where the data names them, and the battle's own come after both.
final class MessagesPanel: BattlePanel
{
   /// The keys of the page's controls.
   enum Control
   {
      static let MESSAGES = "messages"
      static let OPTIONAL = "optional_message"
   }

   private enum Column: Int
   {
      case id, key, kind, takes, text, problem
   }

   private static let NOTE = "The engine says its required messages; an optional one is said only where the data " +
                             "names it (add it to give its text). A message of the battle's own (a lower-case key) " +
                             "comes after the engine's: effect logic says it (say KEY), tiers and condition texts " +
                             "name it. Type a text to set it; type a key of the battle's own to rename it (its uses" +
                             " follow)."

   /// What stands for the number and the text of an optional message the data leaves out.
   private static let ABSENT = "-"

   private static let ID_WIDTH = 50.0
   private static let KIND_WIDTH = 80.0

   private var picked: String?
   private var optional: String?

   override var id: String { "messages" }
   override var title: String { "Messages" }

   override func pick(_ entry: String) -> Bool
   {
      guard MessageEdits.rows(project).contains(where: { $0.key == entry }) else
      {
         return false
      }

      picked = entry
      refresh()
      return true
   }

   override func view() -> Node
   {
      let rows = MessageEdits.rows(project)
      let keys = rows.map(\.key)
      picked = BattlePanel.kept(picked, in: keys)
      let absent = MessageEdits.absent_optional(project)
      optional = BattlePanel.kept(optional, in: absent)

      let own = MessageEdits.game_keys(project).count
      let row = rows.first { $0.key == picked }
      let is_own = row?.kind == .game

      return .column(
         .label(MessagesPanel.NOTE, .muted),
         .label("\(own) of at most \(MessageEdits.MAX_GAME_MESSAGES) messages of the battle's own",
                own <= MessageEdits.MAX_GAME_MESSAGES ? .muted : .error),
         Node(.table(table(rows))).with(key: Control.MESSAGES, fills: true),
         .row(.button("Add message…") { [weak self] in self?.add() }
                 .with(tip: "Declare a message of the battle's own (a lower-case key; the next number)"),
              .button("Remove") { [weak self] in self?.remove() }
                 .with(tip: "Remove the selected message (not a required one, nor one still named)",
                       enabled: row?.given == true && row?.kind != .required),
              .button("Rename…") { [weak self] in self?.rename() }
                 .with(tip: "Rename the selected message of the battle's own; its uses follow",
                       enabled: row?.given == true && is_own),
              .choice("Optional", absent, optional) { [weak self] in
                 self?.optional = $0
                 self?.refresh()
              }.with(key: Control.OPTIONAL),
              .button("Add optional") { [weak self] in self?.add_optional() }
                 .with(tip: "Give the chosen optional engine message its text", enabled: optional != nil)),
         row.map(use_line),
         compile_line)
   }

   private func table(_ rows: [MessageEdits.Row]) -> DataTable
   {
      let columns = [DataTable.Column("Id", width: MessagesPanel.ID_WIDTH), DataTable.Column("Key", .text),
                     DataTable.Column("Kind", width: MessagesPanel.KIND_WIDTH), DataTable.Column("Takes"),
                     DataTable.Column("Text", .text), DataTable.Column("Engine says")]

      let cells = rows.map { row -> [DataTable.Cell] in
         let style = row.text == nil ? TextStyle.muted : .normal
         let problem = row.text.flatMap { MessageEdits.text_problem(project, row.key, $0) } ?? ""
         return [DataTable.Cell(row.id.map { String($0) } ?? MessagesPanel.ABSENT, style),
                 DataTable.Cell(row.key, style),
                 DataTable.Cell(row.kind.rawValue, style),
                 DataTable.Cell(row.args.map { "{\($0)}" }.joined(separator: " "), style),
                 DataTable.Cell(row.text ?? MessagesPanel.ABSENT, style), DataTable.Cell(problem, .error)]
      }

      return DataTable(columns, cells, selected: rows.firstIndex { $0.key == picked }, select: { [weak self] in
         self?.picked = rows[$0].key
         self?.refresh()
      }, commit: { [weak self] row, column, text in
         switch Column(rawValue: column)
         {
            case .text: self?.set_text(rows[row], text)
            case .key: self?.rename(rows[row].key, to: text.trimmed)
            default: break
         }
      })
   }

   /// What names the message.
   private func use_line(_ row: MessageEdits.Row) -> Node
   {
      do
      {
         let users = try MessageEdits.uses(project, row.key)
         let who: String

         switch row.kind
         {
            case .required: who = "the engine says it"
            case .optional: who = "the engine says it where the data names it"
            case .game: who = "a message of the battle's own"
         }

         let named = users.isEmpty ? "nothing in the data or logic" : users.joined(separator: ", ")
         return .label("\(row.key) (\(who)) is named by: \(named)", .muted)
      }
      catch
      {
         return .label("\(row.key): \(words(for: error))", .error)
      }
   }

   // -- changes -------------------------------------------------------------------------------------------------------

   private func set_text(_ row: MessageEdits.Row, _ text: String)
   {
      // An optional message the data leaves out gets its text with Add optional.
      guard row.text != nil, row.text != text else
      {
         refresh()
         return
      }

      change("Set message") { try MessageEdits.set_text(project, row.key, text) }
   }

   private func add()
   {
      if let key = ask("Add message", "Key (a lower-case identifier):")
      {
         change("Add message") { picked = try MessageEdits.add(project, key) }
         refresh()
      }
   }

   private func add_optional()
   {
      if let optional
      {
         change("Add message") { picked = try MessageEdits.add(project, optional) }
         refresh()
      }
   }

   private func remove()
   {
      if let picked
      {
         change("Remove message") { try MessageEdits.remove(project, picked) }
      }
   }

   private func rename()
   {
      if let old = picked, let new = ask("Rename message", "New key:", start: old)
      {
         rename(old, to: new)
      }
   }

   private func rename(_ old: String, to new: String)
   {
      guard !new.isEmpty, new != old else
      {
         refresh()
         return
      }

      change("Rename message")
      {
         _ = try MessageEdits.rename(project, old, to: new)
         picked = new
      }
      refresh()
   }
}
