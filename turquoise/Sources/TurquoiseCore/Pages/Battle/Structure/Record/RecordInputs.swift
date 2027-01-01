/// A record typed in for a preview: its species, and the values of the roles that derived roles read.
final class RecordInputs
{
   /// The keys of its controls.
   enum Key
   {
      static let VALUES = "record_values"
   }

   private static let SPECIES = "species"
   private static let PAIR_MARK: Character = "="
   private static let ZERO = "0"
   private static let VALUE_COLUMN = 1

   private unowned let page: BattlePanel

   /// The chosen species, or `Node.NO_CHOICE`; nil before the first choice.
   private var chosen: String?

   /// The typed values by role. A role that isn't shown for a while keeps its value.
   private var typed: [String: String] = [:]

   /// Pairs like "role=5" for roles no expression reads.
   private var more = ""

   init(_ page: BattlePanel) { self.page = page }

   private var names: [String] { page.project.names_of(RecordInputs.SPECIES) }

   /// The record's species, or nil for none.
   var species: String?
   {
      let names = names
      return chosen == Node.NO_CHOICE ? nil : BattlePanel.kept(chosen, in: names)
   }

   private static func number(_ text: String) -> Json?
   {
      return PythonNumber.digits(text).map { digits in Int(digits).map(Json.int) ?? .big(digits) }
   }

   /// The typed values by role.
   /// - Throws: naming a value that is no number.
   func values() throws -> [(String, Json)]
   {
      var found: OrderedMap<String, Json> = OrderedMap()

      for role in RecordPreview.input_roles(page.project)
      {
         let text = typed[role] ?? RecordInputs.ZERO

         guard let value = RecordInputs.number(text.isEmpty ? RecordInputs.ZERO : text) else
         {
            throw DocumentError("\(role): a whole number (decimal or 0x...), got \(JsonText.repr(text))")
         }

         found[role] = value
      }

      for pair in more.split(whereSeparator: \.isWhitespace)
      {
         let parts = pair.split(separator: RecordInputs.PAIR_MARK, maxSplits: 1, omittingEmptySubsequences: false)

         guard parts.count == BattleChecks.PAIR, let value = RecordInputs.number(String(parts[1])) else
         {
            throw DocumentError("more roles look like seed=12345, got \(JsonText.repr(String(pair)))")
         }

         found[String(parts[0])] = value
      }

      return Array(found.entries)
   }

   func view() -> [Node]
   {
      let roles = RecordPreview.input_roles(page.project)
      let cells = roles.map { [DataTable.Cell($0), DataTable.Cell(typed[$0] ?? RecordInputs.ZERO)] }
      let table = DataTable([.init("Role"), .init("Value", .text)], cells, commit: { [weak self] row, column, text in
         if column == RecordInputs.VALUE_COLUMN
         {
            self?.typed[roles[row]] = text
            self?.page.refresh()
         }
      })

      return [.choice("Species", names, species, none: Node.NO_CHOICE) { [weak self] in
                 self?.chosen = $0 ?? Node.NO_CHOICE
                 self?.page.refresh()
              },
              Node(.table(table)).with(key: Key.VALUES, fills: true),
              .text("More roles", more, placeholder: "ROLE=V ... (roles no expression reads)") { [weak self] in
                 self?.more = $0
                 self?.page.refresh()
              }]
   }
}
